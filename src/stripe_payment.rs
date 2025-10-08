use axum::{
    extract::{Json, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use stripe::{
    CheckoutSession, CheckoutSessionMode, Client, CreateCheckoutSession,
    CreateCheckoutSessionLineItems, CreatePrice, CreatePriceRecurring,
    CreatePriceRecurringInterval, Currency, EventObject, EventType, Webhook,
};
use std::sync::Arc;

#[derive(Clone)]
pub struct StripeService {
    client: Client,
    webhook_secret: String,
    success_url: String,
    cancel_url: String,
}

impl StripeService {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let secret_key = std::env::var("STRIPE_SECRET_KEY")
            .unwrap_or_else(|_| "sk_test_placeholder".to_string());
        let webhook_secret = std::env::var("STRIPE_WEBHOOK_SECRET")
            .unwrap_or_else(|_| "whsec_placeholder".to_string());
        
        let domain = std::env::var("REPLIT_DEV_DOMAIN")
            .unwrap_or_else(|_| "localhost:5000".to_string());
        
        let success_url = format!("https://{}/payment/success", domain);
        let cancel_url = format!("https://{}/payment/cancel", domain);

        Ok(Self {
            client: Client::new(secret_key),
            webhook_secret,
            success_url,
            cancel_url,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateCheckoutRequest {
    pub tier: String,
    pub billing_period: String, // "monthly" or "annual"
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CheckoutResponse {
    pub session_id: String,
    pub url: String,
}

// Tier pricing configuration
fn get_tier_price(tier: &str, billing_period: &str) -> (i64, &'static str, i32) {
    // Returns: (price in cents, tier_name, tier_number)
    match (tier, billing_period) {
        ("basic", "monthly") => (2900, "Basic", 1),
        ("basic", "annual") => (2465, "Basic", 1), // 15% discount
        ("pro", "monthly") => (7900, "Pro", 2),
        ("pro", "annual") => (6715, "Pro", 2), // 15% discount
        ("advanced", "monthly") => (14900, "Advanced", 3),
        ("advanced", "annual") => (12665, "Advanced", 3), // 15% discount
        ("vip", "monthly") => (29900, "VIP", 4),
        ("vip", "annual") => (25415, "VIP", 4), // 15% discount
        _ => (0, "Free", 0),
    }
}

pub async fn create_checkout_session(
    State(stripe_service): State<Arc<StripeService>>,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let (price_amount, tier_name, tier_number) = get_tier_price(&request.tier, &request.billing_period);
    
    if price_amount == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let interval = match request.billing_period.as_str() {
        "annual" => CreatePriceRecurringInterval::Year,
        _ => CreatePriceRecurringInterval::Month,
    };

    // Create price
    let price = CreatePrice {
        currency: Currency::USD,
        unit_amount: Some(price_amount),
        product_data: Some(stripe::CreatePriceProductData {
            name: format!("Kairos {} Plan", tier_name),
            ..Default::default()
        }),
        recurring: Some(CreatePriceRecurring {
            interval,
            ..Default::default()
        }),
        ..Default::default()
    };

    // Create checkout session
    let mut create_session = CreateCheckoutSession::new();
    create_session.mode = Some(CheckoutSessionMode::Subscription);
    create_session.success_url = Some(&stripe_service.success_url);
    create_session.cancel_url = Some(&stripe_service.cancel_url);
    create_session.line_items = Some(vec![CreateCheckoutSessionLineItems {
        price_data: Some(price),
        quantity: Some(1),
        ..Default::default()
    }]);
    
    // Add metadata to track tier
    create_session.metadata = Some(
        vec![
            ("tier".to_string(), tier_number.to_string()),
            ("tier_name".to_string(), tier_name.to_string()),
            ("billing_period".to_string(), request.billing_period.clone()),
        ]
        .into_iter()
        .collect(),
    );

    // Add automatic payment methods (credit card, etc.)
    create_session.payment_method_types = Some(vec!["card".to_string()]);

    let session = CheckoutSession::create(&stripe_service.client, create_session)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let response = CheckoutResponse {
        session_id: session.id.to_string(),
        url: session.url.unwrap_or_default(),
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
    State(stripe_service): State<Arc<StripeService>>,
    headers: axum::http::HeaderMap,
    body: String,
) -> Result<impl IntoResponse, StatusCode> {
    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;

    let event = Webhook::construct_event(
        &body,
        signature,
        &stripe_service.webhook_secret,
    )
    .map_err(|_| StatusCode::BAD_REQUEST)?;

    match event.type_ {
        EventType::CheckoutSessionCompleted => {
            if let EventObject::CheckoutSession(session) = event.data.object {
                // Extract metadata
                let tier = session
                    .metadata
                    .as_ref()
                    .and_then(|m| m.get("tier"))
                    .and_then(|t| t.parse::<i32>().ok())
                    .unwrap_or(0);

                let customer_id = session.customer.map(|c| c.to_string());
                let subscription_id = session.subscription.map(|s| s.to_string());

                // Here you would update the user's tier in the database
                // For now, we'll return the event details
                let webhook_event = WebhookEvent {
                    event_type: "checkout.session.completed".to_string(),
                    customer_id,
                    subscription_id,
                    tier: Some(tier),
                };

                tracing::info!("Payment successful for tier {}: {:?}", tier, webhook_event);
                
                // TODO: Update user tier in database
                // sqlx::query!("UPDATE users SET tier = $1 WHERE stripe_customer_id = $2", tier, customer_id)
                //     .execute(&pool)
                //     .await
                //     .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            }
        }
        EventType::CustomerSubscriptionDeleted => {
            if let EventObject::Subscription(subscription) = event.data.object {
                // Handle subscription cancellation
                tracing::info!("Subscription cancelled: {:?}", subscription.id);
                
                // TODO: Downgrade user to free tier
                // let customer_id = subscription.customer.to_string();
                // sqlx::query!("UPDATE users SET tier = 0 WHERE stripe_customer_id = $1", customer_id)
                //     .execute(&pool)
                //     .await
                //     .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            }
        }
        _ => {
            tracing::info!("Unhandled event type: {:?}", event.type_);
        }
    }

    Ok(StatusCode::OK)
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
