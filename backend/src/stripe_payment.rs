use crate::affiliate::AffiliateService;
use crate::affiliate_commissions::record_affiliate_commissions;
use crate::auth::{AuthService, UserIdentity};
use crate::bot_user_sync::BotUserSyncService;
use crate::business_metrics::{BusinessMetricsService, MetricsDelta};
use crate::coupons::{Coupon, CouponService, CouponUpdateRequest, CouponUpsertRequest};
use crate::crypto_payment::{CryptoGatewayError, CryptoInvoiceResponse, CryptoPaymentService};
use crate::email_service::EmailService;
use crate::reseller::{ResellerPurchaseQuote, ResellerService};
use axum::http::HeaderMap;
use axum::{
    extract::{Json, Path},
    http::StatusCode,
    response::IntoResponse,
    Extension,
};
use chrono::Datelike;
use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use stripe::{
    BillingPortalSession, CheckoutSession, CheckoutSessionMode, Client, CreateBillingPortalSession,
    Customer, ListCustomers, CreateCheckoutSession,
    CreateCheckoutSessionLineItems, CreateCheckoutSessionLineItemsPriceData,
    CreateCheckoutSessionLineItemsPriceDataRecurring,
    CreateCheckoutSessionLineItemsPriceDataRecurringInterval,
    CreateCheckoutSessionPaymentMethodTypes, CreateCheckoutSessionSubscriptionData, Currency,
    EventObject, EventType, Webhook,
};
use uuid::Uuid;

#[derive(Clone)]
pub struct StripeService {
    client: Client,
    webhook_secret: String,
    app_base_url: String,
    success_url: String,
    cancel_url: String,
}

impl StripeService {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let secret_key = std::env::var("STRIPE_SECRET_KEY").ok();
        let webhook_secret = std::env::var("STRIPE_WEBHOOK_SECRET").ok();

        match (&secret_key, &webhook_secret) {
            (Some(sk), Some(ws))
                if !sk.starts_with("sk_test_placeholder")
                    && !ws.starts_with("whsec_placeholder") =>
            {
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
                    app_base_url: base_url,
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
    pub reseller_token: Option<String>,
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
pub struct BillingPortalResponse {
    pub url: String,
}

pub async fn create_reseller_bulk_checkout_session(
    stripe_service: &StripeService,
    reseller_id: &str,
    quote: &ResellerPurchaseQuote,
) -> Result<(String, String), StatusCode> {
    let mut params = CreateCheckoutSession::new();
    params.mode = Some(CheckoutSessionMode::Payment);
    params.success_url = Some(&stripe_service.success_url);
    params.cancel_url = Some(&stripe_service.cancel_url);
    params.payment_method_types = Some(allowed_payment_methods(None));

    let price_data = CreateCheckoutSessionLineItemsPriceData {
        currency: Currency::USD,
        product_data: Some(stripe::CreateCheckoutSessionLineItemsPriceDataProductData {
            name: format!(
                "EpochalQuant {} Reseller License Pack ({} licenses)",
                quote.tier.to_uppercase(),
                quote.quantity
            ),
            ..Default::default()
        }),
        unit_amount: Some(quote.total_cents),
        recurring: None,
        ..Default::default()
    };

    params.line_items = Some(vec![CreateCheckoutSessionLineItems {
        price_data: Some(price_data),
        quantity: Some(1),
        ..Default::default()
    }]);

    let metadata = HashMap::from([
        (
            "checkout_kind".to_string(),
            "reseller_bulk_purchase".to_string(),
        ),
        ("reseller_id".to_string(), reseller_id.to_string()),
        ("tier".to_string(), quote.tier.clone()),
        ("quantity".to_string(), quote.quantity.to_string()),
        (
            "unit_price_cents".to_string(),
            quote.unit_price_cents.to_string(),
        ),
        (
            "discount_percent".to_string(),
            quote.discount_percent.to_string(),
        ),
        (
            "subtotal_cents".to_string(),
            quote.subtotal_cents.to_string(),
        ),
        (
            "discount_cents".to_string(),
            quote.discount_cents.to_string(),
        ),
        ("total_cents".to_string(), quote.total_cents.to_string()),
    ]);
    params.metadata = Some(metadata);

    let session = CheckoutSession::create(&stripe_service.client, params)
        .await
        .map_err(|e| {
            tracing::error!("Stripe reseller checkout error: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    Ok((session.id.to_string(), session.url.unwrap_or_default()))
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

#[derive(Debug, Clone)]
struct ResellerCheckout {
    reseller_id: String,
    link_id: String,
    price_cents: i64,
    tier: String,
    billing_period: String,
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
            let (session_id, url) = stripe_create_checkout(
                &self.stripe_service,
                coupon_service,
                request,
                None,
                None,
            )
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
            let invoice = crypto_create_invoice(
                coupon_service,
                request,
                &self.crypto_service,
                &self.base_url,
                None,
                None,
            )
            .await?;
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
        reseller_checkout: Option<&ResellerCheckout>,
    ) -> Result<PaymentResponse, CryptoGatewayError> {
        let invoice = crypto_create_invoice(
            coupon_service,
            request,
            &self.crypto_service,
            &self.base_url,
            identity,
            reseller_checkout,
        )
        .await?;
        Ok(PaymentResponse {
            id: invoice.invoice_id.clone(),
            url: invoice.payment_uri.clone(),
            gateway: "crypto".to_string(),
            crypto_invoice: Some(invoice),
        })
    }
}

async fn require_user_identity(
    auth_service: &AuthService,
    headers: &HeaderMap,
    _request: &CreateCheckoutRequest,
) -> Result<UserIdentity, StatusCode> {
    let token = extract_auth_token_from_headers(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)
}

fn extract_optional_bearer(headers: &HeaderMap) -> Option<String> {
    let auth_header = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())?;
    auth_header.strip_prefix("Bearer ").map(|t| t.to_string())
}

fn extract_auth_token_from_headers(headers: &HeaderMap) -> Option<String> {
    extract_optional_bearer(headers).or_else(|| cookie_value(headers, "access_token"))
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let cookie_header = headers.get("cookie")?.to_str().ok()?;
    cookie_header.split(';').find_map(|part| {
        let trimmed = part.trim();
        trimmed
            .strip_prefix(&format!("{name}=")) 
            .map(|value| value.to_string())
    })
}

async fn resolve_reseller_checkout(
    reseller_service: Option<&ResellerService>,
    auth_service: Option<&AuthService>,
    identity: Option<&UserIdentity>,
    request: Option<&CreateCheckoutRequest>,
    token: Option<&str>,
) -> Result<Option<ResellerCheckout>, StatusCode> {
    let Some(token) = token else {
        return Ok(None);
    };
    if let (Some(auth_service), Some(request)) = (auth_service, request) {
        ensure_reseller_target_eligible(auth_service, identity, request).await?;
    }
    let reseller_service = reseller_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let claims = reseller_service
        .validate_link_token(token)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(Some(ResellerCheckout {
        reseller_id: claims.sub,
        link_id: claims.link_id,
        price_cents: claims.price_cents,
        tier: claims.tier,
        billing_period: claims.billing_period,
    }))
}

async fn ensure_reseller_target_eligible(
    auth_service: &AuthService,
    identity: Option<&UserIdentity>,
    request: &CreateCheckoutRequest,
) -> Result<(), StatusCode> {
    let identity = identity.ok_or(StatusCode::UNAUTHORIZED)?;
    if identity.tier > 0 {
        return Err(StatusCode::CONFLICT);
    }

    if let Some(email) = request.user_email.as_deref() {
        if auth_service
            .user_has_active_subscription_by_email(email)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        {
            return Err(StatusCode::CONFLICT);
        }
    }

    Ok(())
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
        ("free", _) | ("starter", _) => (0, "Starter", 0),
        ("basic", "monthly") => (2770, "Basic", 1),
        ("basic", "annual") => (28254, "Basic Annual", 1), // $27.70 * 12 * 0.85 = $282.54
        ("pro", "monthly") => (7770, "Pro", 2),
        ("pro", "annual") => (79254, "Pro Annual", 2), // $77.70 * 12 * 0.85 = $792.54
        ("advanced", "monthly") => (14770, "Advanced", 3),
        ("advanced", "annual") => (150654, "Advanced Annual", 3), // $147.70 * 12 * 0.85 = $1,506.54
        ("vip", "monthly") => (27770, "VIP", 4),
        ("vip", "annual") => (283254, "VIP Annual", 4), // $277.70 * 12 * 0.85 = $2,832.54
        ("fund", "monthly") => (47770, "Fund", 5),
        ("fund", "annual") => (487254, "Fund Annual", 5), // $477.70 * 12 * 0.85 = $4,872.54
        ("enterprise", _) => (0, "Enterprise", 6),      // Custom pricing, handled separately
        _ => (0, "Starter", 0),
    }
}

fn allowed_payment_methods(
    payment_method: Option<&str>,
) -> Vec<CreateCheckoutSessionPaymentMethodTypes> {
    match payment_method {
        Some("bank") => vec![
            CreateCheckoutSessionPaymentMethodTypes::Card,
            CreateCheckoutSessionPaymentMethodTypes::Link,
        ],
        Some("paypal") => vec![CreateCheckoutSessionPaymentMethodTypes::Paypal],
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
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let identity = require_user_identity(&auth_service, &headers, &request).await?;
    let reseller_checkout = resolve_reseller_checkout(
        Some(reseller_service.as_ref()),
        Some(auth_service.as_ref()),
        Some(&identity),
        Some(&request),
        request.reseller_token.as_deref(),
    )
    .await?;
    let (session_id, url) = stripe_create_checkout(
        &stripe_service,
        &coupon_service,
        &request,
        Some(&identity),
        reseller_checkout.as_ref(),
    )
    .await?;

    let response = CheckoutResponse { session_id, url };

    Ok(Json(response))
}

pub async fn create_billing_portal_session(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let token = extract_auth_token_from_headers(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    let mut customer_params = ListCustomers::new();
    customer_params.email = Some(&identity.email);
    customer_params.limit = Some(10);
    let customers = Customer::list(&stripe_service.client, &customer_params)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let customer = customers
        .data
        .into_iter()
        .find(|customer| customer.email.as_deref() == Some(identity.email.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;

    let mut params = CreateBillingPortalSession::new(customer.id);
    let return_url = format!("{}/en-us/profile", stripe_service.app_base_url.trim_end_matches('/'));
    params.return_url = Some(&return_url);
    let session = BillingPortalSession::create(&stripe_service.client, params)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;

    Ok(Json(BillingPortalResponse { url: session.url }))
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
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    Extension(notification_service): Extension<Arc<crate::notification_service::NotificationService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(bot_user_sync): Extension<Option<Arc<BotUserSyncService>>>,
    Extension(business_metrics): Extension<Arc<BusinessMetricsService>>,
    headers: axum::http::HeaderMap,
    body: String,
) -> Result<impl IntoResponse, StatusCode> {
    let stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;

    let event = Webhook::construct_event(&body, signature, &stripe_service.webhook_secret)
        .map_err(|e| {
            tracing::error!("Webhook validation error: {:?}", e);
            StatusCode::BAD_REQUEST
        })?;

    // Stripe retries webhooks on non-2xx responses; claim the event_id so side-effects
    // (tier provisioning, emails, affiliate payouts) run at most once per event.
    let event_id = event.id.to_string();
    let claimed = business_metrics
        .try_claim_webhook_event(&event_id)
        .await
        .map_err(|err| {
            tracing::error!("Failed to claim Stripe webhook event {}: {}", event_id, err);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    if !claimed {
        tracing::info!("Skipping duplicate Stripe webhook event: {}", event_id);
        return Ok(StatusCode::OK);
    }

    let event_month = month_from_unix(event.created);
    let outcome: Result<StatusCode, StatusCode> = async {
    match event.type_ {
        EventType::CheckoutSessionCompleted => {
            if let EventObject::CheckoutSession(session) = event.data.object {
                let checkout_kind = session
                    .metadata
                    .as_ref()
                    .and_then(|m| m.get("checkout_kind"))
                    .map(|v| v.as_str())
                    .unwrap_or_default();
                if checkout_kind == "reseller_bulk_purchase" {
                    let session_id = session.id.to_string();
                    let amount_cents = session.amount_total.unwrap_or(0);
                    let _ = reseller_service
                        .finalize_purchase_session(&session_id, amount_cents)
                        .await;
                    return Ok(StatusCode::OK);
                }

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
                    .and_then(|d| d.email.clone())
                    .or_else(|| {
                        session
                            .metadata
                            .as_ref()
                            .and_then(|m| m.get("user_email").cloned())
                            .filter(|value| !value.is_empty())
                    });

                if let Some(email) = customer_email.clone() {
                    if let Err(err) = auth_service.set_subscription_tier_by_email(&email, tier).await
                    {
                        tracing::error!("auth tier provisioning failed for {}: {}", email, err);
                        return Err(StatusCode::INTERNAL_SERVER_ERROR);
                    }
                    if let Some(sync) = bot_user_sync.as_ref() {
                        if let Err(err) = sync.set_subscription_tier_by_email(&email, tier).await {
                            tracing::error!("bot tier provisioning failed for {}: {}", email, err);
                            return Err(StatusCode::INTERNAL_SERVER_ERROR);
                        }
                    }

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
                    let _ = notification_service
                        .notify_plan_upgraded_by_email(
                            &email,
                            tier_name,
                            billing_period,
                            session.amount_total,
                            email_service.as_ref(),
                        )
                        .await;

                    if let Ok(converted) = auth_service.mark_trial_converted_by_email(&email).await
                    {
                        if converted {
                            let mut trial_delta = MetricsDelta::default();
                            trial_delta.trials_converted = 1;
                            let _ = business_metrics
                                .apply_delta(
                                    &format!("trial_converted:{}", event.id),
                                    &event_month,
                                    trial_delta,
                                )
                                .await;
                        }
                    }
                }

                let webhook_event = WebhookEvent {
                    event_type: "checkout.session.completed".to_string(),
                    customer_id,
                    subscription_id,
                    tier: Some(tier),
                };

                let tier_label = session
                    .metadata
                    .as_ref()
                    .and_then(|m| m.get("tier_name"))
                    .map(|s| s.as_str())
                    .unwrap_or("Unknown")
                    .to_string();
                let billing_period = session
                    .metadata
                    .as_ref()
                    .and_then(|m| m.get("billing_period"))
                    .map(|s| s.as_str())
                    .unwrap_or("monthly");
                let amount_cents = session.amount_total.unwrap_or(0);
                let monthly_amount = if billing_period == "annual" {
                    (amount_cents as f64 / 100.0) / 12.0
                } else {
                    amount_cents as f64 / 100.0
                };
                let mut delta = MetricsDelta::default();
                delta.new_subscriptions = 1;
                delta.active_subscriptions = 1;
                delta.mrr = monthly_amount;
                delta.arr = monthly_amount * 12.0;
                delta.tier_purchases.insert(tier_label, 1);

                let _ = business_metrics
                    .apply_delta(&event.id, &event_month, delta)
                    .await;

                tracing::info!("Payment successful for tier {}: {:?}", tier, webhook_event);
            }
        }
        EventType::InvoicePaid | EventType::InvoicePaymentSucceeded => {
            if let EventObject::Invoice(invoice) = event.data.object {
                let amount = invoice.amount_paid.or(invoice.total).unwrap_or(0);
                let customer_email = invoice.customer_email.clone();
                let subscription_id = invoice.subscription.as_ref().map(|s| format!("{:?}", s));
                let tier_label = invoice
                    .subscription_details
                    .as_ref()
                    .and_then(|details| details.metadata.as_ref())
                    .and_then(|metadata| metadata.get("tier_name").cloned())
                    .filter(|value| !value.is_empty())
                    .or_else(|| {
                        invoice
                            .metadata
                            .as_ref()
                            .and_then(|metadata| metadata.get("tier_name").cloned())
                            .filter(|value| !value.is_empty())
                    });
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
                    customer_email.clone(),
                    subscription_id.clone(),
                )
                .await;

                let reseller_from_metadata = invoice
                    .subscription_details
                    .as_ref()
                    .and_then(|details| details.metadata.as_ref())
                    .and_then(|metadata| metadata.get("reseller_id").cloned())
                    .filter(|value| !value.is_empty())
                    .or_else(|| {
                        invoice
                            .metadata
                            .as_ref()
                            .and_then(|metadata| metadata.get("reseller_id").cloned())
                            .filter(|value| !value.is_empty())
                    });

                if let Some(reseller_id) = reseller_from_metadata {
                    let link_id = invoice
                        .subscription_details
                        .as_ref()
                        .and_then(|details| details.metadata.as_ref())
                        .and_then(|metadata| metadata.get("reseller_link_id").cloned())
                        .or_else(|| {
                            invoice
                                .metadata
                                .as_ref()
                                .and_then(|metadata| metadata.get("reseller_link_id").cloned())
                        })
                        .and_then(|value| Uuid::parse_str(&value).ok());
                    let _ = reseller_service
                        .record_subscription_payment(
                            &reseller_id,
                            link_id,
                            amount,
                            customer_email.clone(),
                            subscription_id.clone(),
                        )
                        .await;
                }

                let mut delta = MetricsDelta::default();
                let amount_dollars = amount as f64 / 100.0;
                delta.revenue_gross = amount_dollars;
                delta.revenue_net = amount_dollars;
                if let Some(tier_name) = tier_label {
                    delta.tier_purchases.insert(tier_name, 1);
                }
                let _ = business_metrics
                    .apply_delta(&event.id, &event_month, delta)
                    .await;
            }
        }
        EventType::CustomerSubscriptionDeleted => {
            if let EventObject::Subscription(subscription) = event.data.object {
                tracing::info!("Subscription cancelled: {:?}", subscription.id);
                let mut delta = MetricsDelta::default();
                delta.active_subscriptions = -1;
                delta.canceled_subscriptions = 1;
                if let Some(monthly_amount) = monthly_amount_from_metadata(&subscription.metadata) {
                    delta.mrr = -monthly_amount;
                    delta.arr = -monthly_amount * 12.0;
                }
                let _ = business_metrics
                    .apply_delta(&event.id, &event_month, delta)
                    .await;
            }
        }
        EventType::CustomerSubscriptionUpdated => {
            if let EventObject::Subscription(subscription) = event.data.object {
                let current_status = format!("{:?}", subscription.status).to_lowercase();
                let previous_status = event
                    .data
                    .previous_attributes
                    .as_ref()
                    .and_then(|value| value.get("status"))
                    .and_then(|value| value.as_str())
                    .map(|value| value.to_lowercase());
                if current_status == "active" {
                    if matches!(
                        previous_status.as_deref(),
                        Some("canceled") | Some("unpaid") | Some("past_due") | Some("paused")
                    ) {
                        let mut delta = MetricsDelta::default();
                        delta.active_subscriptions = 1;
                        delta.reactivated_subscriptions = 1;
                        if let Some(monthly_amount) =
                            monthly_amount_from_metadata(&subscription.metadata)
                        {
                            delta.mrr = monthly_amount;
                            delta.arr = monthly_amount * 12.0;
                        }
                        let event_id = format!("subscription_reactivated:{}", event.id);
                        let _ = business_metrics
                            .apply_delta(&event_id, &event_month, delta)
                            .await;
                    }
                }
            }
        }
        EventType::ChargeRefunded => {
            if let EventObject::Charge(charge) = event.data.object {
                let refunded = charge.amount_refunded;
                if refunded > 0 {
                    let mut delta = MetricsDelta::default();
                    let amount_dollars = refunded as f64 / 100.0;
                    delta.refunds = amount_dollars;
                    delta.revenue_net = -amount_dollars;
                    let monthly_amount =
                        monthly_amount_from_metadata(&charge.metadata).unwrap_or(amount_dollars);
                    delta.mrr = -monthly_amount;
                    delta.arr = -monthly_amount * 12.0;
                    let _ = business_metrics
                        .apply_delta(&event.id, &event_month, delta)
                        .await;
                }
            }
        }
        EventType::ChargeDisputeCreated => {
            if let EventObject::Dispute(dispute) = event.data.object {
                let amount = dispute.amount;
                if amount > 0 {
                    let mut delta = MetricsDelta::default();
                    let amount_dollars = amount as f64 / 100.0;
                    delta.chargebacks = amount_dollars;
                    delta.revenue_net = -amount_dollars;
                    let monthly_amount =
                        monthly_amount_from_metadata(&dispute.metadata).unwrap_or(amount_dollars);
                    delta.mrr = -monthly_amount;
                    delta.arr = -monthly_amount * 12.0;
                    let _ = business_metrics
                        .apply_delta(&event.id, &event_month, delta)
                        .await;
                }
            }
        }
        _ => {
            tracing::info!("Unhandled event type: {:?}", event.type_);
        }
    }

    Ok(StatusCode::OK)
    }
    .await;

    if outcome.is_err() {
        // Release the claim so Stripe's retry can re-process the event.
        if let Err(err) = business_metrics.release_webhook_event(&event_id).await {
            tracing::error!(
                "Failed to release Stripe webhook event {} after processing error: {}",
                event_id,
                err
            );
        }
    }

    outcome
}

fn month_from_unix(timestamp: i64) -> String {
    let dt = chrono::DateTime::<chrono::Utc>::from_timestamp(timestamp, 0)
        .unwrap_or_else(chrono::Utc::now);
    format!("{:04}-{:02}", dt.year(), dt.month())
}

fn tier_key_from_number(tier: i32) -> Option<&'static str> {
    match tier {
        0 => Some("starter"),
        1 => Some("basic"),
        2 => Some("pro"),
        3 => Some("advanced"),
        4 => Some("vip"),
        5 => Some("enterprise"),
        _ => None,
    }
}

fn monthly_amount_from_metadata(metadata: &HashMap<String, String>) -> Option<f64> {
    let billing_period = metadata.get("billing_period")?.as_str();
    let tier_number = metadata.get("tier")?.parse::<i32>().ok()?;
    let tier_key = tier_key_from_number(tier_number)?;
    let (amount_cents, _, _) = get_tier_price(tier_key, billing_period);
    if amount_cents <= 0 {
        return None;
    }
    let amount_dollars = amount_cents as f64 / 100.0;
    let monthly = if billing_period == "annual" {
        amount_dollars / 12.0
    } else {
        amount_dollars
    };
    Some(monthly)
}

pub async fn create_crypto_invoice(
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Extension(crypto_service): Extension<Arc<CryptoPaymentService>>,
    Extension(base_url): Extension<String>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, CryptoGatewayError> {
    let identity = require_user_identity(&auth_service, &headers, &request)
        .await
        .map_err(|_| CryptoGatewayError::bad_request("Authentication required"))?;
    let reseller_checkout = resolve_reseller_checkout(
        Some(reseller_service.as_ref()),
        Some(auth_service.as_ref()),
        Some(&identity),
        Some(&request),
        request.reseller_token.as_deref(),
    )
    .await
    .map_err(|_| CryptoGatewayError::bad_request("Invalid reseller link"))?;
    let invoice = crypto_create_invoice(
        &coupon_service,
        &request,
        &crypto_service,
        &base_url,
        Some(&identity),
        reseller_checkout.as_ref(),
    )
    .await?;

    Ok(Json(invoice))
}

pub async fn create_payment(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Extension(crypto_service): Extension<Arc<CryptoPaymentService>>,
    Extension(base_url): Extension<String>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, CryptoGatewayError> {
    let identity = require_user_identity(&auth_service, &headers, &request)
        .await
        .map_err(|_| CryptoGatewayError::bad_request("Authentication required"))?;
    let reseller_checkout = resolve_reseller_checkout(
        Some(reseller_service.as_ref()),
        Some(auth_service.as_ref()),
        Some(&identity),
        Some(&request),
        request.reseller_token.as_deref(),
    )
    .await
    .map_err(|_| CryptoGatewayError::bad_request("Invalid reseller link"))?;
    let gateway = resolve_gateway(request.payment_method.as_deref());
    let response = match gateway {
        GatewayKind::Stripe => {
            let stripe_service = stripe_service
                .ok_or_else(|| CryptoGatewayError::service_unavailable("Stripe not configured"))?;
            let gateway = StripeGateway::new(stripe_service);
            let (session_id, url) = stripe_create_checkout(
                &gateway.stripe_service,
                &coupon_service,
                &request,
                Some(&identity),
                reseller_checkout.as_ref(),
            )
            .await
            .map_err(|_| CryptoGatewayError::internal("Stripe checkout failed"))?;
            PaymentResponse {
                id: session_id,
                url,
                gateway: "stripe".to_string(),
                crypto_invoice: None,
            }
        }
        GatewayKind::Crypto => {
            let gateway = CryptoGatewayService {
                crypto_service,
                base_url,
            };
            gateway
                .create_payment_with_identity(
                    &request,
                    &coupon_service,
                    Some(&identity),
                    reseller_checkout.as_ref(),
                )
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
    identity: Option<&UserIdentity>,
    reseller_checkout: Option<&ResellerCheckout>,
) -> Result<(String, String), StatusCode> {
    let (price_amount, tier_name, tier_number, billing_period) = if let Some(reseller) =
        reseller_checkout
    {
        (
            reseller.price_cents,
            reseller.tier.as_str(),
            get_tier_price(&reseller.tier, &reseller.billing_period).2,
            reseller.billing_period.as_str(),
        )
    } else {
        let (amount, name, tier_number) = get_tier_price(&request.tier, &request.billing_period);
        (amount, name, tier_number, request.billing_period.as_str())
    };

    if price_amount == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let (final_amount, applied_coupon) = if reseller_checkout.is_some() {
        (price_amount, None)
    } else {
        apply_coupon_discount(coupon_service, request.coupon_code.as_deref(), price_amount).await?
    };

    let interval = match billing_period {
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
        ("billing_period".to_string(), billing_period.to_string()),
        (
            "payment_method".to_string(),
            request
                .payment_method
                .clone()
                .unwrap_or_else(|| "card".to_string()),
        ),
        (
            "affiliate_address".to_string(),
            request.affiliate_address.clone().unwrap_or_default(),
        ),
    ];

    if let Some(identity) = identity {
        metadata.push(("user_id".to_string(), identity.user_id.to_string()));
        metadata.push(("user_email".to_string(), identity.email.clone()));
        metadata.push(("user_username".to_string(), identity.username.clone()));
    }

    if let Some(reseller) = reseller_checkout {
        metadata.push(("reseller_id".to_string(), reseller.reseller_id.clone()));
        metadata.push(("reseller_link_id".to_string(), reseller.link_id.clone()));
        metadata.push((
            "reseller_price_cents".to_string(),
            reseller.price_cents.to_string(),
        ));
    }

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
    reseller_checkout: Option<&ResellerCheckout>,
) -> Result<CryptoInvoiceResponse, CryptoGatewayError> {
    let price_amount = if let Some(reseller) = reseller_checkout {
        reseller.price_cents
    } else {
        let (amount, _, _) = get_tier_price(&request.tier, &request.billing_period);
        amount
    };
    if price_amount == 0 {
        return Err(CryptoGatewayError::bad_request("Invalid amount"));
    }

    let (final_amount, _applied_coupon) = if reseller_checkout.is_some() {
        (price_amount, None)
    } else {
        apply_coupon_discount(coupon_service, request.coupon_code.as_deref(), price_amount)
            .await
            .map_err(|_| CryptoGatewayError::bad_request("Invalid coupon"))?
    };

    let tier_name = if let Some(reseller) = reseller_checkout {
        reseller.tier.clone()
    } else {
        request.tier.clone()
    };
    let billing_period = if let Some(reseller) = reseller_checkout {
        reseller.billing_period.clone()
    } else {
        request.billing_period.clone()
    };

    crypto_service
        .create_intent(
            final_amount,
            request.crypto_chain.as_deref(),
            request.crypto_token.as_deref(),
            base_url,
            None,
            identity,
            request.user_id.as_deref(),
            request.user_email.as_deref(),
            request.user_username.as_deref(),
            reseller_checkout.map(|r| r.reseller_id.clone()),
            reseller_checkout.map(|r| r.link_id.clone()),
            reseller_checkout.map(|r| r.price_cents),
            Some(tier_name),
            Some(billing_period),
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
