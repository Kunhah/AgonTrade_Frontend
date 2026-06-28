use axum::{
    routing::{delete, get, post, put},
    Router,
};

use crate::{billing_provider, crypto_payment, stripe_payment};

pub fn public_routes() -> Router {
    Router::new()
        .route("/api/payment/create", post(stripe_payment::create_payment))
        .route(
            "/api/payment/create-checkout",
            post(stripe_payment::create_checkout_session),
        )
        .route(
            "/api/payment/customer-portal",
            post(stripe_payment::create_billing_portal_session),
        )
        .route(
            "/api/payment/create-crypto",
            post(stripe_payment::create_crypto_invoice),
        )
        .route(
            "/api/payment/crypto/submit",
            post(crypto_payment::submit_crypto_tx),
        )
        .route(
            "/api/payment/crypto/status/{invoice_id}",
            get(crypto_payment::crypto_status),
        )
        // Legacy default-card webhook (existing Stripe/Paddle dashboard configs).
        .route(
            "/api/payment/webhook",
            post(billing_provider::handle_provider_webhook),
        )
        // Per-gateway webhook: `{provider}` = a gateway name (asaas, mercadopago,
        // or an explicit stripe/paddle). Resolved from the registry.
        .route(
            "/api/payment/webhook/{provider}",
            post(billing_provider::handle_named_webhook),
        )
        .route(
            "/api/payment/annual-installments/status",
            get(stripe_payment::annual_installment_status),
        )
        .route(
            "/api/payment/annual-installments/cancel",
            post(stripe_payment::cancel_annual_installments),
        )
        .route(
            "/api/payment/annual-installments/resume",
            post(stripe_payment::resume_annual_installments),
        )
        .route("/payment/success", get(stripe_payment::payment_success))
        .route("/payment/cancel", get(stripe_payment::payment_cancel))
}

pub fn admin_routes() -> Router {
    Router::new()
        .route("/coupons", get(stripe_payment::list_coupons))
        .route("/coupons", post(stripe_payment::create_coupon))
        .route("/coupons/{code}", put(stripe_payment::update_coupon))
        .route("/coupons/{code}", delete(stripe_payment::delete_coupon))
}
