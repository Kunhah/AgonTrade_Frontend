use std::sync::Arc;

use axum::{
    extract::{Json, Query},
    http::{HeaderMap, StatusCode},
    routing::{get, post, put},
    Extension, Router,
};
use serde::{Deserialize, Serialize};

use crate::{
    auth::AuthService,
    email_service::EmailService,
    reseller::{
        ResellerPerformanceEntry, ResellerPricingConfig, ResellerPricingConfigUpdateRequest,
        ResellerPurchaseQuote, ResellerPurchaseRequest, ResellerRegisterRequest, ResellerSale,
        ResellerService, ResellerWhitelistDeleteRequest, ResellerWhitelistEntry,
        ResellerWhitelistUpsertRequest,
    },
    stripe_payment::StripeService,
};

use super::{
    application::{ResellerApplication, ResellerMeResponse, ResellerPurchaseCheckoutResponse},
    infrastructure::{BillingGateway, IdentityGateway, ResellerRepository},
};

pub fn public_routes() -> Router {
    Router::new()
        .route("/register", post(reseller_register_handler))
        .route("/me", get(reseller_me_handler))
        .route("/purchase/quote", post(reseller_purchase_quote_handler))
        .route(
            "/purchase/checkout",
            post(reseller_purchase_checkout_handler),
        )
        .route("/link", post(reseller_link_handler))
        .route("/sales", get(reseller_sales_handler))
        .route("/decode", get(reseller_decode_handler))
}

pub fn admin_routes() -> Router {
    Router::new()
        .route("/resellers/approve", post(reseller_admin_approve_handler))
        .route("/resellers/credits", post(reseller_admin_credits_handler))
        .route(
            "/resellers/performance",
            get(reseller_admin_performance_handler),
        )
        .route("/resellers/sales", get(reseller_admin_sales_handler))
        .route(
            "/resellers/pricing-config",
            get(reseller_admin_pricing_get_handler),
        )
        .route(
            "/resellers/pricing-config",
            put(reseller_admin_pricing_put_handler),
        )
        .route(
            "/resellers/whitelist",
            get(reseller_admin_whitelist_list_handler),
        )
        .route(
            "/resellers/whitelist",
            post(reseller_admin_whitelist_upsert_handler),
        )
        .route(
            "/resellers/whitelist/delete",
            post(reseller_admin_whitelist_delete_handler),
        )
}

#[derive(Deserialize)]
struct ResellerLeaderboardQuery {
    sort_by: Option<String>,
    sort_order: Option<String>,
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct ResellerSalesQuery {
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct ResellerDecodeQuery {
    token: String,
}

#[derive(Serialize)]
struct ResellerDecodeResponse {
    reseller_id: String,
    link_id: String,
    price_cents: i64,
    tier: String,
    billing_period: String,
    max_uses: i32,
}

#[derive(Deserialize)]
struct ResellerAdminApproveRequest {
    reseller_id: String,
    approved: bool,
    notes: Option<String>,
}

#[derive(Deserialize)]
struct ResellerAdminCreditsRequest {
    reseller_id: String,
    available_licenses: i32,
}

fn app(
    auth_service: Arc<AuthService>,
    reseller_service: Arc<ResellerService>,
    stripe_service: Option<Arc<StripeService>>,
) -> ResellerApplication {
    ResellerApplication::new(
        IdentityGateway::new(auth_service),
        ResellerRepository::new(reseller_service),
        BillingGateway::new(stripe_service),
    )
}

async fn reseller_register_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    headers: HeaderMap,
    Json(payload): Json<ResellerRegisterRequest>,
) -> Result<Json<crate::reseller::ResellerAccount>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let application = app(auth_service, reseller_service, stripe_service);
    let identity = application.get_identity(&token).await?;
    let record = application.register(&identity, payload).await?;
    Ok(Json(record))
}

async fn reseller_me_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    headers: HeaderMap,
) -> Result<Json<ResellerMeResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let application = app(auth_service, reseller_service, stripe_service);
    let identity = application.get_identity(&token).await?;
    Ok(Json(application.me(&identity).await))
}

async fn reseller_purchase_quote_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    headers: HeaderMap,
    Json(payload): Json<ResellerPurchaseRequest>,
) -> Result<Json<ResellerPurchaseQuote>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let application = app(auth_service, reseller_service, stripe_service);
    let identity = application.get_identity(&token).await?;
    let quote = application.purchase_quote(&identity, payload).await?;
    Ok(Json(quote))
}

async fn reseller_purchase_checkout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    headers: HeaderMap,
    Json(payload): Json<ResellerPurchaseRequest>,
) -> Result<Json<ResellerPurchaseCheckoutResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let application = app(auth_service, reseller_service, stripe_service);
    let identity = application.get_identity(&token).await?;
    let response = application.purchase_checkout(&identity, payload).await?;
    Ok(Json(response))
}

async fn reseller_link_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    headers: HeaderMap,
    Json(payload): Json<crate::reseller::ResellerLinkRequest>,
) -> Result<Json<crate::reseller::ResellerLinkResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let application = app(auth_service, reseller_service, stripe_service);
    let identity = application.get_identity(&token).await?;
    let response = application.create_link(&identity, payload).await?;
    Ok(Json(response))
}

async fn reseller_sales_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    headers: HeaderMap,
) -> Result<Json<Vec<ResellerSale>>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let application = app(auth_service, reseller_service, stripe_service);
    let identity = application.get_identity(&token).await?;
    let sales = application.list_sales(&identity).await?;
    Ok(Json(sales))
}

async fn reseller_admin_performance_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Query(query): Query<ResellerLeaderboardQuery>,
) -> Result<Json<Vec<ResellerPerformanceEntry>>, (StatusCode, String)> {
    let limit = query.limit.unwrap_or(10).clamp(1, 100);
    let application = app(auth_service, reseller_service, stripe_service);
    let performance = application
        .list_performance(query.sort_by.as_deref(), query.sort_order.as_deref(), limit)
        .await;
    Ok(Json(performance))
}

async fn reseller_admin_sales_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Query(query): Query<ResellerSalesQuery>,
) -> Result<Json<Vec<ResellerSale>>, (StatusCode, String)> {
    let limit = query.limit.unwrap_or(200).clamp(1, 1000);
    let application = app(auth_service, reseller_service, stripe_service);
    let sales = application.list_all_sales(limit).await;
    Ok(Json(sales))
}

async fn reseller_admin_pricing_get_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
) -> Result<Json<ResellerPricingConfig>, (StatusCode, String)> {
    let application = app(auth_service, reseller_service, stripe_service);
    let config = application.get_pricing_config().await;
    Ok(Json(config))
}

async fn reseller_admin_pricing_put_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Json(payload): Json<ResellerPricingConfigUpdateRequest>,
) -> Result<Json<ResellerPricingConfig>, (StatusCode, String)> {
    let application = app(auth_service, reseller_service, stripe_service);
    let updated = application.update_pricing_config(payload).await?;
    Ok(Json(updated))
}

async fn reseller_admin_whitelist_list_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
) -> Result<Json<Vec<ResellerWhitelistEntry>>, (StatusCode, String)> {
    let application = app(auth_service, reseller_service, stripe_service);
    Ok(Json(application.list_whitelist().await))
}

async fn reseller_admin_whitelist_upsert_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Json(payload): Json<ResellerWhitelistUpsertRequest>,
) -> Result<Json<ResellerWhitelistEntry>, (StatusCode, String)> {
    let application = app(auth_service, reseller_service, stripe_service);
    Ok(Json(application.upsert_whitelist(payload).await?))
}

async fn reseller_admin_whitelist_delete_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Json(payload): Json<ResellerWhitelistDeleteRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let application = app(auth_service, reseller_service, stripe_service);
    application.delete_whitelist(&payload.email).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn reseller_decode_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Query(query): Query<ResellerDecodeQuery>,
) -> Result<Json<ResellerDecodeResponse>, (StatusCode, String)> {
    let application = app(auth_service, reseller_service, stripe_service);
    let claims = application.decode_token(&query.token).await?;
    Ok(Json(ResellerDecodeResponse {
        reseller_id: claims.sub,
        link_id: claims.link_id,
        price_cents: claims.price_cents,
        tier: claims.tier,
        billing_period: claims.billing_period,
        max_uses: claims.max_uses,
    }))
}

async fn reseller_admin_approve_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    Json(payload): Json<ResellerAdminApproveRequest>,
) -> Result<StatusCode, StatusCode> {
    let application = app(auth_service, reseller_service.clone(), stripe_service);
    application
        .set_approved(
            &payload.reseller_id,
            payload.approved,
            payload.notes.clone(),
        )
        .await?;

    // Notify the reseller of the new state. Best-effort: a delivery failure
    // shouldn't undo the admin's decision.
    if let Some(account) = reseller_service
        .get_reseller_by_id(&payload.reseller_id)
        .await
    {
        let (subject, heading, body) = if payload.approved {
            (
                "Your reseller account is approved",
                "You're approved",
                "Your reseller account is now active. You can purchase licenses, generate signed links, and request payouts from your earnings page.".to_string(),
            )
        } else if let Some(reason) = payload
            .notes
            .as_deref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            (
                "Update on your reseller application",
                "Application not approved",
                format!(
                    "Your reseller application was not approved. Reason: {reason}\n\nIf you believe this was a mistake, reply to this email."
                ),
            )
        } else {
            (
                "Reseller application status updated",
                "Application paused",
                "Your reseller application is currently on hold. We'll reach out with next steps shortly.".to_string(),
            )
        };
        let action_url = std::env::var("PUBLIC_BASE_URL")
            .ok()
            .map(|base| format!("{}/reseller/earnings", base.trim_end_matches('/')));
        let action_label = if payload.approved {
            Some("Open earnings dashboard")
        } else {
            None
        };
        if let Err(err) = email_service
            .send_custom_email(
                &account.email,
                subject,
                heading,
                &body,
                action_url.as_deref(),
                action_label,
            )
            .await
        {
            tracing::warn!("Reseller status email to {} failed: {}", account.email, err);
        }
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn reseller_admin_credits_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Json(payload): Json<ResellerAdminCreditsRequest>,
) -> Result<StatusCode, StatusCode> {
    let application = app(auth_service, reseller_service, stripe_service);
    application
        .set_credits(&payload.reseller_id, payload.available_licenses)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

fn extract_auth_token(headers: &HeaderMap) -> Result<String, StatusCode> {
    if let Some(auth_header) = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())
    {
        if let Some(token) = auth_header.strip_prefix("Bearer ") {
            return Ok(token.to_string());
        }
    }

    if let Some(token) = cookie_value(headers, "access_token") {
        return Ok(token);
    }

    Err(StatusCode::UNAUTHORIZED)
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(axum::http::header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .split(';')
        .map(|part| part.trim())
        .find_map(|part| part.strip_prefix(&format!("{name}=")))
        .map(|value| value.to_string())
}

#[cfg(test)]
mod tests {
    use axum::http::{header, HeaderMap, HeaderValue, StatusCode};

    use super::extract_auth_token;

    #[test]
    fn extract_auth_token_from_bearer_header() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer token-123"),
        );

        let token = extract_auth_token(&headers).expect("token from bearer header");
        assert_eq!(token, "token-123");
    }

    #[test]
    fn extract_auth_token_from_cookie_fallback() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("foo=bar; access_token=cookie-token; x=y"),
        );

        let token = extract_auth_token(&headers).expect("token from cookie");
        assert_eq!(token, "cookie-token");
    }

    #[test]
    fn extract_auth_token_missing_returns_unauthorized() {
        let headers = HeaderMap::new();
        let err = extract_auth_token(&headers).expect_err("missing token");
        assert_eq!(err, StatusCode::UNAUTHORIZED);
    }
}
