use axum::{extract::{Json, Path}, http::StatusCode, response::IntoResponse, Extension};
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};
use stripe::{
    CheckoutSession, CheckoutSessionMode, Client, CreateCheckoutSession,
    CreateCheckoutSessionLineItems, CreateCheckoutSessionLineItemsPriceData,
    CreateCheckoutSessionLineItemsPriceDataRecurring, CreateCheckoutSessionLineItemsPriceDataRecurringInterval,
    CreateCheckoutSessionPaymentMethodTypes, CreateCheckoutSessionSubscriptionData, Currency, EventObject,
    EventType, Webhook,
};
use futures::future::BoxFuture;
use std::sync::Arc;
use crate::affiliate::AffiliateService;
use crate::affiliate_commissions::record_affiliate_commissions;
use crate::email_service::EmailService;
use crate::coupons::{Coupon, CouponService, CouponUpdateRequest, CouponUpsertRequest};
use crate::crypto_payment::{CryptoGatewayError, CryptoInvoiceResponse, CryptoPaymentService};
use crate::auth::{AuthService, UserIdentity};

#[derive(Clone)]
pub struct StripeService {
    client: Client,
    webhook_secret: String,
    success_url: String,
    cancel_url: String,
}

impl StripeService {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let secret_key = std::env::var("STRIPE_SECRET_KEY").ok();
        let webhook_secret = std::env::var("STRIPE_WEBHOOK_SECRET").ok();

        match (&secret_key, &webhook_secret) {
            (Some(sk), Some(ws)) if !sk.starts_with("sk_test_placeholder") && !ws.starts_with("whsec_placeholder") => {
                let domain = std::env::var("REPLIT_DEV_DOMAIN")
                    .or_else(|_| std::env::var("APP_BASE_URL"))
                    .unwrap_or_else(|_| "localhost:5000".to_string());
                
                let base_url = if domain.starts_with("http") {
                    domain
                } else {
                    format!("https://{}", domain)
                };
                
                let success_url = format!("{}/payment/success", base_url);
                let cancel_url = format!("{}/payment/cancel", base_url);

                Ok(Self {
                    client: Client::new(sk.clone()),
                    webhook_secret: ws.clone(),
                    success_url,
                    cancel_url,
                })
            }
            _ => {
                println!("⚠️  Stripe not configured: STRIPE_SECRET_KEY and STRIPE_WEBHOOK_SECRET required");
                println!("   Payment features will be disabled until secrets are provided");
                Err("Stripe secrets not configured. Set STRIPE_SECRET_KEY and STRIPE_WEBHOOK_SECRET environment variables.".into())
            }
        }
    }

    pub fn is_configured() -> bool {
        std::env::var("STRIPE_SECRET_KEY").is_ok() && std::env::var("STRIPE_WEBHOOK_SECRET").is_ok()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateCheckoutRequest {
    pub tier: String,
    pub billing_period: String,
    pub payment_method: Option<String>,
    pub affiliate_address: Option<String>,
    pub coupon_code: Option<String>,
    pub crypto_chain: Option<String>,
    pub crypto_token: Option<String>,
    pub crypto_amount_atomic: Option<String>,
    pub user_id: Option<String>,
    pub user_email: Option<String>,
    pub user_username: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CheckoutResponse {
    pub session_id: String,
    pub url: String,
}


#[derive(Debug, Serialize, Deserialize)]
pub struct PaymentResponse {
    pub id: String,
    pub url: String,
    pub gateway: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crypto_invoice: Option<CryptoInvoiceResponse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GatewayKind {
    Stripe,
    Crypto,
}

fn resolve_gateway(payment_method: Option<&str>) -> GatewayKind {
    match payment_method {
        Some("crypto") => GatewayKind::Crypto,
        _ => GatewayKind::Stripe,
    }
}

trait PaymentGateway {
    fn create_payment<'a>(
        &'a self,
        request: &'a CreateCheckoutRequest,
        coupon_service: &'a CouponService,
    ) -> BoxFuture<'a, Result<PaymentResponse, CryptoGatewayError>>;
}

struct StripeGateway {
    stripe_service: Arc<StripeService>,
}

impl StripeGateway {
    fn new(stripe_service: Arc<StripeService>) -> Self {
        Self { stripe_service }
    }
}

impl PaymentGateway for StripeGateway {
    fn create_payment<'a>(
        &'a self,
        request: &'a CreateCheckoutRequest,
        coupon_service: &'a CouponService,
    ) -> BoxFuture<'a, Result<PaymentResponse, CryptoGatewayError>> {
        Box::pin(async move {
            let (session_id, url) =
                stripe_create_checkout(&self.stripe_service, coupon_service, request)
                    .await
                    .map_err(|_| CryptoGatewayError::internal("Stripe checkout failed"))?;
            Ok(PaymentResponse {
                id: session_id,
                url,
                gateway: "stripe".to_string(),
                crypto_invoice: None,
            })
        })
    }
}

struct CryptoGatewayService {
    crypto_service: Arc<CryptoPaymentService>,
    base_url: String,
}

impl PaymentGateway for CryptoGatewayService {
    fn create_payment<'a>(
        &'a self,
        request: &'a CreateCheckoutRequest,
        coupon_service: &'a CouponService,
    ) -> BoxFuture<'a, Result<PaymentResponse, CryptoGatewayError>> {
        Box::pin(async move {
            let invoice = crypto_create_invoice(coupon_service, request, &self.crypto_service, &self.base_url, None).await?;
            Ok(PaymentResponse {
                id: invoice.invoice_id.clone(),
                url: invoice.payment_uri.clone(),
                gateway: "crypto".to_string(),
                crypto_invoice: Some(invoice),
            })
        })
    }
}

impl CryptoGatewayService {
    async fn create_payment_with_identity(
        &self,
        request: &CreateCheckoutRequest,
        coupon_service: &CouponService,
        identity: Option<&UserIdentity>,
    ) -> Result<PaymentResponse, CryptoGatewayError> {
        let invoice = crypto_create_invoice(coupon_service, request, &self.crypto_service, &self.base_url, identity).await?;
        Ok(PaymentResponse {
            id: invoice.invoice_id.clone(),
            url: invoice.payment_uri.clone(),
            gateway: "crypto".to_string(),
            crypto_invoice: Some(invoice),
        })
    }
}

async fn resolve_user_identity(
    auth_service: &AuthService,
    headers: &HeaderMap,
    _request: &CreateCheckoutRequest,
) -> Option<UserIdentity> {
    let token = extract_optional_bearer(headers)?;
    auth_service.get_user_identity(&token).await.ok()
}

fn extract_optional_bearer(headers: &HeaderMap) -> Option<String> {
    let auth_header = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())?;
    auth_header.strip_prefix("Bearer ").map(|t| t.to_string())
}

pub async fn list_coupons(
    Extension(coupon_service): Extension<Arc<CouponService>>,
) -> Result<Json<Vec<Coupon>>, StatusCode> {
    let coupons = coupon_service
        .list_coupons()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(coupons))
}

pub async fn create_coupon(
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Json(payload): Json<CouponUpsertRequest>,
) -> Result<Json<Coupon>, StatusCode> {
    let code = normalize_coupon_code(&payload.code).ok_or(StatusCode::BAD_REQUEST)?;
    let active = payload.active.unwrap_or(true);
    let coupon = coupon_service
        .upsert_coupon(&code, payload.discount_percent, active)
        .await
        .map_err(map_coupon_error)?;
    Ok(Json(coupon))
}

pub async fn update_coupon(
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Path(code): Path<String>,
    Json(payload): Json<CouponUpdateRequest>,
) -> Result<Json<Coupon>, StatusCode> {
    let code = normalize_coupon_code(&code).ok_or(StatusCode::BAD_REQUEST)?;
    let coupon = coupon_service
        .update_coupon(&code, payload.discount_percent, payload.active)
        .await
        .map_err(map_coupon_error)?;
    Ok(Json(coupon))
}

pub async fn delete_coupon(
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Path(code): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let code = normalize_coupon_code(&code).ok_or(StatusCode::BAD_REQUEST)?;
    coupon_service
        .delete_coupon(&code)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(StatusCode::NO_CONTENT)
}

fn get_tier_price(tier: &str, billing_period: &str) -> (i64, &'static str, i32) {
    match (tier, billing_period) {
        ("free", _) => (0, "Free", 0),
        ("basic", "monthly") => (2900, "Basic", 1),
        ("basic", "annual") => (29580, "Basic Annual", 1), // $29 * 12 * 0.85 = $295.80
        ("pro", "monthly") => (7900, "Pro", 2),
        ("pro", "annual") => (80580, "Pro Annual", 2), // $79 * 12 * 0.85 = $805.80
        ("advanced", "monthly") => (14900, "Advanced", 3),
        ("advanced", "annual") => (151980, "Advanced Annual", 3), // $149 * 12 * 0.85 = $1,519.80
        ("vip", "monthly") => (29900, "VIP", 4),
        ("vip", "annual") => (305220, "VIP Annual", 4), // $299 * 12 * 0.85 = $3,052.20
        ("enterprise", _) => (0, "Enterprise", 5), // Custom pricing, handled separately
        _ => (0, "Free", 0),
    }
}

fn allowed_payment_methods(payment_method: Option<&str>) -> Vec<CreateCheckoutSessionPaymentMethodTypes> {
    match payment_method {
        Some("bank") => vec![
            CreateCheckoutSessionPaymentMethodTypes::Card,
            CreateCheckoutSessionPaymentMethodTypes::Link,
        ],
        Some("paypal") => vec![
            CreateCheckoutSessionPaymentMethodTypes::Paypal,
        ],
        Some("wallet") => vec![
            CreateCheckoutSessionPaymentMethodTypes::Card,
            CreateCheckoutSessionPaymentMethodTypes::Link,
        ],
        Some("link") => vec![
            CreateCheckoutSessionPaymentMethodTypes::Link,
            CreateCheckoutSessionPaymentMethodTypes::Card,
        ],
        _ => vec![
            CreateCheckoutSessionPaymentMethodTypes::Card,
            CreateCheckoutSessionPaymentMethodTypes::Link,
            CreateCheckoutSessionPaymentMethodTypes::Paypal,
        ],
    }
}

pub async fn create_checkout_session(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Extension(_affiliate_service): Extension<Arc<AffiliateService>>,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let (session_id, url) =
        stripe_create_checkout(&stripe_service, &coupon_service, &request).await?;

    let response = CheckoutResponse {
        session_id,
        url,
    };

    Ok(Json(response))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WebhookEvent {
    pub event_type: String,
    pub customer_id: Option<String>,
    pub subscription_id: Option<String>,
    pub tier: Option<i32>,
}

pub async fn handle_webhook(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    headers: axum::http::HeaderMap,
    body: String,
) -> Result<impl IntoResponse, StatusCode> {
    let stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;

    let event = Webhook::construct_event(
        &body,
        signature,
        &stripe_service.webhook_secret,
    )
    .map_err(|e| {
        tracing::error!("Webhook validation error: {:?}", e);
        StatusCode::BAD_REQUEST
    })?;

    match event.type_ {
        EventType::CheckoutSessionCompleted => {
            if let EventObject::CheckoutSession(session) = event.data.object {
                let tier = session
                    .metadata
                    .as_ref()
                    .and_then(|m| m.get("tier"))
                    .and_then(|t| t.parse::<i32>().ok())
                    .unwrap_or(0);

                let customer_id = session.customer.as_ref().map(|c| format!("{:?}", c));
                let subscription_id = session.subscription.as_ref().map(|s| format!("{:?}", s));
                let customer_email = session
                    .customer_details
                    .as_ref()
                    .and_then(|d| d.email.clone());

                if let Some(email) = customer_email.clone() {
                    let tier_name = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("tier_name"))
                        .map(|s| s.as_str())
                        .unwrap_or("EpochalQuant Plan");
                    let billing_period = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("billing_period"))
                        .map(|s| s.as_str())
                        .unwrap_or("monthly");
                    let coupon_code = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("coupon_code"))
                        .map(|s| s.as_str());
                    let coupon_percent = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("coupon_discount_percent"))
                        .and_then(|s| s.parse::<i32>().ok());

                    if let Err(err) = email_service
                        .send_subscription_confirmation_email(
                            &email,
                            tier_name,
                            billing_period,
                            session.amount_total,
                            coupon_code,
                            coupon_percent,
                        )
                        .await
                    {
                        tracing::warn!("subscription email failed: {}", err);
                    }
                }

                let webhook_event = WebhookEvent {
                    event_type: "checkout.session.completed".to_string(),
                    customer_id,
                    subscription_id,
                    tier: Some(tier),
                };

                tracing::info!("Payment successful for tier {}: {:?}", tier, webhook_event);
            }
        }
        EventType::InvoicePaid | EventType::InvoicePaymentSucceeded => {
            if let EventObject::Invoice(invoice) = event.data.object {
                let amount = invoice.amount_paid.or(invoice.total).unwrap_or(0);
                let customer_email = invoice.customer_email.clone();
                let subscription_id = invoice.subscription.as_ref().map(|s| format!("{:?}", s));
                let affiliate_from_metadata = invoice
                    .subscription_details
                    .as_ref()
                    .and_then(|details| details.metadata.as_ref())
                    .and_then(|metadata| metadata.get("affiliate_address").cloned())
                    .filter(|value| !value.is_empty())
                    .or_else(|| {
                        invoice
                            .metadata
                            .as_ref()
                            .and_then(|metadata| metadata.get("affiliate_address").cloned())
                            .filter(|value| !value.is_empty())
                    });

                let primary_affiliate = if let Some(address) = affiliate_from_metadata {
                    Some(address)
                } else if let Some(email) = customer_email.clone() {
                    affiliate_service
                        .find_affiliate_for_email(&email)
                        .await
                        .map(|attr| attr.affiliate_address)
                } else {
                    None
                };

                let _ = record_affiliate_commissions(
                    affiliate_service.as_ref(),
                    primary_affiliate,
                    amount,
                    "subscription_recurring",
                    customer_email,
                    subscription_id,
                )
                .await;
            }
        }
        EventType::CustomerSubscriptionDeleted => {
            if let EventObject::Subscription(subscription) = event.data.object {
                tracing::info!("Subscription cancelled: {:?}", subscription.id);
            }
        }
        _ => {
            tracing::info!("Unhandled event type: {:?}", event.type_);
        }
    }

    Ok(StatusCode::OK)
}

pub async fn create_crypto_invoice(
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Extension(crypto_service): Extension<Arc<CryptoPaymentService>>,
    Extension(base_url): Extension<String>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, CryptoGatewayError> {
    let identity = resolve_user_identity(&auth_service, &headers, &request).await;
    let invoice = crypto_create_invoice(&coupon_service, &request, &crypto_service, &base_url, identity.as_ref()).await?;

    Ok(Json(invoice))
}

pub async fn create_payment(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Extension(crypto_service): Extension<Arc<CryptoPaymentService>>,
    Extension(base_url): Extension<String>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, CryptoGatewayError> {
    let identity = resolve_user_identity(&auth_service, &headers, &request).await;
    let gateway = resolve_gateway(request.payment_method.as_deref());
    let response = match gateway {
        GatewayKind::Stripe => {
            let stripe_service = stripe_service.ok_or_else(|| CryptoGatewayError::service_unavailable("Stripe not configured"))?;
            let gateway = StripeGateway::new(stripe_service);
            gateway.create_payment(&request, &coupon_service).await?
        }
        GatewayKind::Crypto => {
            let gateway = CryptoGatewayService {
                crypto_service,
                base_url,
            };
            gateway
                .create_payment_with_identity(&request, &coupon_service, identity.as_ref())
                .await?
        }
    };

    Ok(Json(response))
}

#[derive(Debug, Serialize)]
pub struct PaymentSuccessResponse {
    pub success: bool,
    pub message: String,
}

pub async fn payment_success() -> impl IntoResponse {
    Json(PaymentSuccessResponse {
        success: true,
        message: "Payment successful! Your account has been upgraded.".to_string(),
    })
}

pub async fn payment_cancel() -> impl IntoResponse {
    Json(PaymentSuccessResponse {
        success: false,
        message: "Payment cancelled. You can try again anytime.".to_string(),
    })
}

fn normalize_coupon_code(code: &str) -> Option<String> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_ascii_uppercase())
}

fn map_coupon_error(err: crate::coupons::CouponError) -> StatusCode {
    match err {
        crate::coupons::CouponError::Validation(_) => StatusCode::BAD_REQUEST,
        crate::coupons::CouponError::NotFound => StatusCode::NOT_FOUND,
        crate::coupons::CouponError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

async fn stripe_create_checkout(
    stripe_service: &StripeService,
    coupon_service: &CouponService,
    request: &CreateCheckoutRequest,
) -> Result<(String, String), StatusCode> {
    let (price_amount, tier_name, tier_number) = get_tier_price(&request.tier, &request.billing_period);

    if price_amount == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let (final_amount, applied_coupon) =
        apply_coupon_discount(coupon_service, request.coupon_code.as_deref(), price_amount)
            .await?;

    let interval = match request.billing_period.as_str() {
        "annual" => CreateCheckoutSessionLineItemsPriceDataRecurringInterval::Year,
        _ => CreateCheckoutSessionLineItemsPriceDataRecurringInterval::Month,
    };

    let price_data = CreateCheckoutSessionLineItemsPriceData {
        currency: Currency::USD,
        product_data: Some(stripe::CreateCheckoutSessionLineItemsPriceDataProductData {
            name: format!("EpochalQuant {} Plan", tier_name),
            ..Default::default()
        }),
        unit_amount: Some(final_amount),
        recurring: Some(CreateCheckoutSessionLineItemsPriceDataRecurring {
            interval,
            ..Default::default()
        }),
        ..Default::default()
    };

    let mut params = CreateCheckoutSession::new();
    params.mode = Some(CheckoutSessionMode::Subscription);
    params.success_url = Some(&stripe_service.success_url);
    params.cancel_url = Some(&stripe_service.cancel_url);
    params.payment_method_types = Some(allowed_payment_methods(request.payment_method.as_deref()));
    params.line_items = Some(vec![CreateCheckoutSessionLineItems {
        price_data: Some(price_data),
        quantity: Some(1),
        ..Default::default()
    }]);

    let mut metadata = vec![
        ("tier".to_string(), tier_number.to_string()),
        ("tier_name".to_string(), tier_name.to_string()),
        ("billing_period".to_string(), request.billing_period.clone()),
        (
            "payment_method".to_string(),
            request
                .payment_method
                .clone()
                .unwrap_or_else(|| "card".to_string()),
        ),
        (
            "affiliate_address".to_string(),
            request
                .affiliate_address
                .clone()
                .unwrap_or_default(),
        ),
    ];

    if let Some(coupon) = applied_coupon {
        metadata.push(("coupon_code".to_string(), coupon.code));
        metadata.push((
            "coupon_discount_percent".to_string(),
            coupon.discount_percent.to_string(),
        ));
    }

    let metadata_map: std::collections::HashMap<String, String> = metadata.into_iter().collect();
    params.metadata = Some(metadata_map.clone());
    params.subscription_data = Some(CreateCheckoutSessionSubscriptionData {
        metadata: Some(metadata_map),
        ..Default::default()
    });

    let session = CheckoutSession::create(&stripe_service.client, params)
        .await
        .map_err(|e| {
            tracing::error!("Stripe checkout error: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    Ok((session.id.to_string(), session.url.unwrap_or_default()))
}

async fn crypto_create_invoice(
    coupon_service: &CouponService,
    request: &CreateCheckoutRequest,
    crypto_service: &CryptoPaymentService,
    base_url: &str,
    identity: Option<&UserIdentity>,
) -> Result<CryptoInvoiceResponse, CryptoGatewayError> {
    let (price_amount, _, _) = get_tier_price(&request.tier, &request.billing_period);
    if price_amount == 0 {
        return Err(CryptoGatewayError::bad_request("Invalid amount"));
    }

    let (final_amount, _applied_coupon) =
        apply_coupon_discount(coupon_service, request.coupon_code.as_deref(), price_amount)
            .await
            .map_err(|_| CryptoGatewayError::bad_request("Invalid coupon"))?;

    crypto_service
        .create_intent(
            final_amount,
            request.crypto_chain.as_deref(),
            request.crypto_token.as_deref(),
            base_url,
            request.crypto_amount_atomic.as_deref(),
            identity,
            request.user_id.as_deref(),
            request.user_email.as_deref(),
            request.user_username.as_deref(),
        )
        .await
}

async fn apply_coupon_discount(
    coupon_service: &CouponService,
    coupon_code: Option<&str>,
    price_amount: i64,
) -> Result<(i64, Option<Coupon>), StatusCode> {
    let mut final_amount = price_amount;
    let mut applied_coupon: Option<Coupon> = None;

    if let Some(code) = coupon_code.and_then(normalize_coupon_code) {
        let coupon = coupon_service
            .get_coupon(&code)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        let coupon = match coupon {
            Some(coupon) if coupon.active => coupon,
            _ => return Err(StatusCode::BAD_REQUEST),
        };

        let discount = (price_amount * coupon.discount_percent as i64) / 100;
        final_amount = price_amount.saturating_sub(discount);
        if final_amount <= 0 {
            return Err(StatusCode::BAD_REQUEST);
        }
        applied_coupon = Some(coupon);
    }

    Ok((final_amount, applied_coupon))
}
