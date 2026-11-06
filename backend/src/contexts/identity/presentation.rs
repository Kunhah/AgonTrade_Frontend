use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::Body,
    extract::{ConnectInfo, Json, Path},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Extension,
};
use uuid::Uuid;

const AUTH_HANDLER_TIMEOUT: Duration = Duration::from_secs(12);

use crate::affiliate::AffiliateRegisterRequest;
use crate::audit;
use crate::auth::{
    self, AuthService, ConfirmationResponse, CurrentUserResponse, CurrentUserUpdateRequest,
    LoginRequest as AuthLoginRequest, PasswordResetConfirmRequest, PasswordResetRequest,
    PasswordResetResponse, RegisterRequest, TotpSetupResponse, TotpVerifyRequest,
    TrialActivateRequest, TrialActivateResponse,
};
use crate::auth::signup::{
    SignInOutcome, SignupIntent, WalletChallenge, SIGNUP_COOKIE, SIGNUP_TTL_MINUTES,
};
use crate::business_metrics::MetricsDelta;
use crate::contexts::identity::application::IdentityApplication;
use crate::contexts::identity::domain::map_auth_error_public;
use crate::oauth::{
    discord_auth_handler, discord_callback_handler, google_auth_handler, google_callback_handler,
    x_auth_handler, x_callback_handler,
};

pub fn oauth_routes() -> axum::Router {
    axum::Router::new()
        .route("/google", axum::routing::get(google_auth_handler))
        .route(
            "/google/callback",
            axum::routing::get(google_callback_handler),
        )
        .route("/x", axum::routing::get(x_auth_handler))
        .route("/x/callback", axum::routing::get(x_callback_handler))
        .route("/discord", axum::routing::get(discord_auth_handler))
        .route(
            "/discord/callback",
            axum::routing::get(discord_callback_handler),
        )
}

pub async fn login_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(login_req): Json<AuthLoginRequest>,
) -> Result<Response, (StatusCode, String)> {
    let identifier = login_req.username.trim().to_string();
    let otp_present = login_req
        .otp_code
        .as_deref()
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let fingerprint_present = login_req
        .machine_fingerprint
        .as_deref()
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false);
    let client_ip = Some(resolve_client_ip(&headers, addr).to_string());
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("<unknown>")
        .to_string();
    println!(
        "[auth][login] attempt identifier={} ip={} ua={} otp_present={} machine_fingerprint_present={}",
        identifier,
        client_ip.clone().unwrap_or_else(|| "<none>".to_string()),
        user_agent,
        otp_present,
        fingerprint_present
    );

    // The login captcha is only shown by the frontend after repeated failures,
    // so a token is usually absent on a first attempt. Verify it when present
    // rather than requiring it unconditionally.
    if let Some(token) = login_req
        .cf_turnstile_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if let Err(message) = crate::turnstile::verify(Some(token), client_ip.as_deref()).await {
            IdentityApplication::auth_failure_delay().await;
            println!("[auth][login] failure identifier={identifier} cause=captcha_failed");
            return Err((StatusCode::BAD_REQUEST, message));
        }
    }

    match auth_service
        .authenticate(login_req, client_ip.clone())
        .await
    {
        Ok(resp) => {
            println!(
                "[auth][login] success identifier={} user_id={} tier={}",
                identifier, resp.user_id, resp.tier
            );
            let mut actor = audit::Actor::anonymous(&headers, Some(identifier.clone()));
            actor.user_id = Some(resp.user_id);
            actor.ip = client_ip.clone();
            audit::record(
                auth_service.pool(),
                audit::AuditEvent::new(actor, audit::category::AUTH, "login_success")
                    .target_user(resp.user_id)
                    .metadata(serde_json::json!({ "tier": resp.tier })),
            )
            .await;
            let headers = session_cookie_headers(&resp);
            println!(
                "[auth][login] set_cookies access_token=true refresh_token=true csrf_token=true access_token_public=true secure={} same_site=Strict path=/",
                is_secure_cookie()
            );
            Ok((headers, Json(resp)).into_response())
        }
        Err(err) => {
            IdentityApplication::auth_failure_delay().await;
            let cause = classify_auth_error(&err.to_string());
            println!(
                "[auth][login] failure identifier={} cause={} detail={}",
                identifier, cause, err
            );
            let mut actor = audit::Actor::anonymous(&headers, Some(identifier.clone()));
            actor.ip = client_ip.clone();
            audit::record(
                auth_service.pool(),
                audit::AuditEvent::new(actor, audit::category::AUTH, "login_failure")
                    .severity(audit::severity::WARNING)
                    .success(false)
                    .metadata(serde_json::json!({ "cause": cause })),
            )
            .await;
            Err(map_auth_error_public(err))
        }
    }
}

pub async fn refresh_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let has_refresh_cookie = cookie_value(&headers, "refresh_token").is_some();
    println!(
        "[auth][refresh] request refresh_cookie_present={}",
        has_refresh_cookie
    );
    let refresh_token = cookie_value(&headers, "refresh_token")
        .ok_or((StatusCode::UNAUTHORIZED, "Missing refresh token".into()))?;
    match tokio::time::timeout(
        AUTH_HANDLER_TIMEOUT,
        auth_service.refresh_session(&refresh_token),
    )
    .await
    {
        Ok(Ok(resp)) => {
            let mut headers = HeaderMap::new();
            let access_max_age = resp.expires_in;
            let refresh_max_age = 60 * 60 * 24 * 30;
            let csrf_token = Uuid::new_v4().to_string();
            headers.insert(
                header::SET_COOKIE,
                auth_cookie("access_token", &resp.access_token, access_max_age),
            );
            headers.append(
                header::SET_COOKIE,
                auth_cookie("refresh_token", &resp.refresh_token, refresh_max_age),
            );
            headers.append(header::SET_COOKIE, csrf_cookie(&csrf_token, access_max_age));
            if let Ok((public_token, public_max_age)) =
                auth::generate_public_token(resp.user_id, &resp.username, resp.tier)
            {
                headers.append(
                    header::SET_COOKIE,
                    public_cookie("access_token_public", &public_token, public_max_age),
                );
            }
            println!(
                "[auth][refresh] success user_id={} tier={} set_access=true set_refresh=true set_public=true secure={}",
                resp.user_id,
                resp.tier,
                is_secure_cookie()
            );
            Ok((headers, Json(resp)).into_response())
        }
        Ok(Err(err)) => {
            println!("[auth][refresh] failure detail={}", err);
            Err(map_auth_error_public(err))
        }
        Err(_) => Err((
            StatusCode::GATEWAY_TIMEOUT,
            "refresh session timed out".to_string(),
        )),
    }
}

pub async fn logout_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let refresh_token = cookie_value(&headers, "refresh_token");
    let access_token = extract_auth_token(&headers).ok();
    let actor = match access_token.as_deref() {
        Some(token) => match auth_service.get_user_identity(token).await {
            Ok(identity) => audit::Actor::from_identity(&identity, &headers),
            Err(_) => audit::Actor::anonymous(&headers, None),
        },
        None => audit::Actor::anonymous(&headers, None),
    };
    if let Err(err) = auth_service
        .logout_session(refresh_token.as_deref(), access_token.as_deref())
        .await
    {
        eprintln!("[auth][logout] failed to revoke refresh session: {err}");
    }
    audit::record(
        auth_service.pool(),
        audit::AuditEvent::new(actor, audit::category::AUTH, "logout"),
    )
    .await;

    let mut response = Response::builder()
        .status(StatusCode::NO_CONTENT)
        .body(Body::empty())
        .unwrap();
    let headers = response.headers_mut();
    headers.append(header::SET_COOKIE, clear_cookie("access_token", true));
    headers.append(header::SET_COOKIE, clear_cookie("refresh_token", true));
    headers.append(
        header::SET_COOKIE,
        clear_cookie("access_token_public", false),
    );
    headers.append(header::SET_COOKIE, clear_cookie("csrf_token", false));
    response
}

pub async fn register_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(affiliate_service): Extension<Arc<crate::affiliate::AffiliateService>>,
    Extension(wallet_service): Extension<Arc<crate::wallet_service::WalletService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(payload): Json<RegisterRequest>,
) -> Result<Response, (StatusCode, String)> {
    let signup_token = signup_token_from(&headers);
    let affiliate = payload.affiliate_address.clone();
    let username = payload.username.clone();
    let email = payload.email.clone();
    let legal_accepted =
        payload.terms_accepted && payload.privacy_accepted && payload.risk_acknowledged;
    let consent_ip = Some(resolve_client_ip(&headers, addr).to_string());
    let consent_user_agent = headers
        .get("user-agent")
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_string());
    if let Err(message) =
        crate::turnstile::verify(payload.cf_turnstile_token.as_deref(), consent_ip.as_deref()).await
    {
        println!(
            "[auth][register] failure username={} email={} cause=captcha_failed",
            username.trim(),
            email.trim()
        );
        IdentityApplication::auth_failure_delay().await;
        return Err((StatusCode::BAD_REQUEST, message));
    }
    println!(
        "[auth][register] attempt username={} email={} ip={} ua={} affiliate_present={} legal_accepted={}",
        username.trim(),
        email.trim(),
        consent_ip.clone().unwrap_or_else(|| "<none>".to_string()),
        consent_user_agent.clone().unwrap_or_else(|| "<unknown>".to_string()),
        affiliate.is_some(),
        legal_accepted
    );
    let outcome = match auth_service
        .register_user(payload, signup_token, consent_ip, consent_user_agent)
        .await
    {
        Ok(outcome) => {
            let resp = &outcome.response;
            println!(
                "[auth][register] success username={} user_id_present={} message={}",
                username.trim(),
                resp.user_id.is_some(),
                resp.message
            );
            let mut actor = audit::Actor::anonymous(&headers, Some(username.trim().to_string()));
            actor.user_id = resp.user_id;
            audit::record(
                auth_service.pool(),
                audit::AuditEvent::new(actor, audit::category::AUTH, "register")
                    .metadata(serde_json::json!({
                        "legal_accepted": legal_accepted,
                        "via_provider": signup_token.is_some(),
                    })),
            )
            .await;
            outcome
        }
        Err(auth::AuthError::AlreadyExists(message)) => {
            IdentityApplication::auth_failure_delay().await;
            println!(
                "[auth][register] failure username={} email={} cause=already_exists message={}",
                username.trim(),
                email.trim(),
                message
            );
            return Err((StatusCode::CONFLICT, message));
        }
        Err(err) => {
            println!(
                "[auth][register] failure username={} email={} cause={} error={}",
                username.trim(),
                email.trim(),
                classify_auth_error(&err.to_string()),
                err
            );
            IdentityApplication::auth_failure_delay().await;
            return Err(map_auth_error_public(err));
        }
    };

    // Attribute this signup to a marketing-link campaign if the visitor arrived
    // through a tracked link (eq_ref cookie). Best-effort; never fails signup.
    let response = outcome.response.clone();
    if let Some(user_id) = response.user_id {
        crate::marketing_links::attribute_signup(
            auth_service.pool(),
            &headers,
            user_id,
            email.trim(),
        )
        .await;
    }

    if let Some(address) = affiliate {
        let _ = affiliate_service
            .record_attribution(AffiliateRegisterRequest {
                affiliate_address: address,
                username,
                email,
                source: Some("onchain_register".to_string()),
                parent_affiliate_address: None,
            })
            .await;
    }

    // A wallet that signed up is also the wallet the user trades from, so
    // link it for on-chain trading now instead of asking again later.
    if let (Some(user_id), Some(address)) = (response.user_id, outcome.wallet_address.as_deref()) {
        if let Ok(chain) = crate::select_referral_chain(None) {
            if let Err(err) = wallet_service.link_wallet(user_id, &chain, address).await {
                eprintln!("[auth][register] trading wallet link failed: {err}");
            }
        }
    }

    let mut out_headers = match outcome.session.as_ref() {
        Some(session) => session_cookie_headers(session),
        None => HeaderMap::new(),
    };
    if signup_token.is_some() {
        out_headers.append(header::SET_COOKIE, clear_cookie(SIGNUP_COOKIE, true));
    }
    Ok((out_headers, Json(response)).into_response())
}

fn classify_auth_error(err: &str) -> &'static str {
    let lower = err.to_lowercase();
    if lower.contains("already exists") {
        "already_exists"
    } else if lower.contains("invalid credentials") || lower.contains("unauthorized") {
        "invalid_credentials"
    } else if lower.contains("two-factor authentication required")
        || lower.contains("two factor authentication required")
    {
        "verification_required"
    } else if lower.contains("invalid two-factor authentication code")
        || lower.contains("invalid two factor authentication code")
    {
        "verification_code_invalid"
    } else if lower.contains("approve this login") {
        "admin_approval_required"
    } else if lower.contains("validation") {
        "validation_error"
    } else {
        "other"
    }
}

/// The link in the confirmation email. Opened in a browser it verifies the
/// email, signs the user in and lands on the login page, which resumes the
/// plan checkout picked at sign-up or opens the dashboard. API callers still
/// get the JSON answer.
pub async fn confirm_handler(
    Path(token): Path<String>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, String)> {
    let client_ip = Some(resolve_client_ip(&headers, addr).to_string());
    let wants_html = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.contains("text/html"))
        .unwrap_or(false);
    if !wants_html {
        return match auth_service.confirm_user(&token, client_ip).await {
            Ok(resp) => Ok(Json(resp).into_response()),
            Err(err) => {
                IdentityApplication::auth_failure_delay().await;
                println!("[auth][confirm] failure: {}", err);
                Ok(Json(ConfirmationResponse {
                    success: true,
                    message: "If the token is valid, your account has been confirmed.".into(),
                })
                .into_response())
            }
        };
    }
    match auth_service.confirm_and_start_session(&token, client_ip).await {
        Ok((session, language, plan)) => {
            let mut target = format!("/{}/login?confirmed=1", language_path(&language));
            if let Some(plan) = plan {
                target.push('&');
                target.push_str(&plan);
            }
            let mut out = session_cookie_headers(&session);
            out.insert(header::LOCATION, header_value(&target));
            Ok((StatusCode::SEE_OTHER, out).into_response())
        }
        Err(err) => {
            IdentityApplication::auth_failure_delay().await;
            println!("[auth][confirm] browser confirm failure: {}", err);
            let mut out = HeaderMap::new();
            out.insert(header::LOCATION, header_value("/login?confirmed=1"));
            Ok((StatusCode::SEE_OTHER, out).into_response())
        }
    }
}

fn language_path(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "pt-br" | "pt" => "pt-br",
        "es" | "es-es" => "es",
        _ => "en-us",
    }
}

fn header_value(value: &str) -> HeaderValue {
    HeaderValue::from_str(value).unwrap_or_else(|_| HeaderValue::from_static("/"))
}

// ── Pending sign-up and wallet sign-in ───────────────────────────────────

fn signup_token_from(headers: &HeaderMap) -> Option<Uuid> {
    cookie_value(headers, SIGNUP_COOKIE).and_then(|v| Uuid::parse_str(v.trim()).ok())
}

/// What the register form should prefill for a sign-up that started at
/// Google, X, Discord or a wallet. 404 when there is none.
pub async fn signup_intent_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<SignupIntent>, (StatusCode, String)> {
    let token = signup_token_from(&headers).ok_or((StatusCode::NOT_FOUND, String::new()))?;
    match auth_service.signup_intent(token).await {
        Ok(Some(intent)) => Ok(Json(intent)),
        Ok(None) => Err((StatusCode::NOT_FOUND, String::new())),
        Err(err) => Err(map_auth_error_public(err)),
    }
}

/// "Use another method" on the register form.
pub async fn signup_intent_discard_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Response {
    if let Some(token) = signup_token_from(&headers) {
        auth_service.discard_signup_intent(token).await;
    }
    let mut out = HeaderMap::new();
    out.insert(header::SET_COOKIE, clear_cookie(SIGNUP_COOKIE, true));
    (StatusCode::NO_CONTENT, out).into_response()
}

#[derive(serde::Deserialize)]
pub struct WalletChallengeRequest {
    pub address: String,
}

pub async fn wallet_challenge_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Json(req): Json<WalletChallengeRequest>,
) -> Result<Json<WalletChallenge>, (StatusCode, String)> {
    auth_service
        .wallet_challenge(&req.address)
        .await
        .map(Json)
        .map_err(map_auth_error_public)
}

#[derive(serde::Deserialize)]
pub struct WalletVerifyRequest {
    pub address: String,
    pub signature: String,
    #[serde(default)]
    pub totp_code: Option<String>,
}

/// Wallet login. Answers `{"status":"logged_in", ...LoginResponse}` with
/// session cookies, or `{"status":"signup_required"}` with the pending
/// sign-up cookie so the register form can take over.
pub async fn wallet_verify_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(req): Json<WalletVerifyRequest>,
) -> Result<Response, (StatusCode, String)> {
    match auth_service
        .wallet_sign_in(&req.address, &req.signature, req.totp_code.as_deref())
        .await
    {
        Ok(SignInOutcome::LoggedIn(session)) => {
            let mut actor = audit::Actor::anonymous(&headers, Some(session.username.clone()));
            actor.user_id = Some(session.user_id);
            audit::record(
                auth_service.pool(),
                audit::AuditEvent::new(actor, audit::category::AUTH, "login_success")
                    .target_user(session.user_id)
                    .metadata(serde_json::json!({ "method": "wallet" })),
            )
            .await;
            let out = session_cookie_headers(&session);
            let mut body = serde_json::to_value(&session).unwrap_or_default();
            if let Some(obj) = body.as_object_mut() {
                obj.remove("access_token");
                obj.remove("refresh_token");
                obj.insert("status".into(), "logged_in".into());
            }
            Ok((out, Json(body)).into_response())
        }
        Ok(SignInOutcome::SignupRequired(token)) => {
            let mut out = HeaderMap::new();
            out.insert(
                header::SET_COOKIE,
                auth_cookie(SIGNUP_COOKIE, &token.to_string(), SIGNUP_TTL_MINUTES * 60),
            );
            Ok((out, Json(serde_json::json!({ "status": "signup_required" }))).into_response())
        }
        Err(err) => {
            IdentityApplication::auth_failure_delay().await;
            Err(map_auth_error_public(err))
        }
    }
}

/// A fresh wallet signature for an already-authenticated user's sensitive
/// action. This is separate from wallet login, so a login signature can never
/// be replayed to authorize an irreversible operation.
#[derive(serde::Deserialize)]
pub struct WalletActionChallengeRequest {
    pub address: String,
    pub action: String,
}

pub async fn wallet_action_challenge_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(req): Json<WalletActionChallengeRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;
    let challenge = auth_service
        .wallet_action_challenge(identity.user_id, &req.address, &req.action)
        .await
        .map_err(map_auth_error_public)?;
    Ok(Json(serde_json::json!(challenge)))
}

#[derive(serde::Deserialize)]
pub struct WalletActionVerifyRequest {
    pub address: String,
    pub action: String,
    pub signature: String,
}

pub async fn wallet_action_verify_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(req): Json<WalletActionVerifyRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;
    let proof = auth_service
        .verify_wallet_action(identity.user_id, &req.address, &req.action, &req.signature)
        .await
        .map_err(map_auth_error_public)?;
    Ok(Json(serde_json::json!({ "proof": proof })))
}

/// Sign-in methods on the profile page.
pub async fn identities_list_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;
    let identities = auth_service
        .list_identities(identity.user_id)
        .await
        .map_err(map_auth_error_public)?;
    Ok(Json(serde_json::json!({ "identities": identities })))
}

#[derive(serde::Deserialize)]
pub struct WalletLinkIdentityRequest {
    pub address: String,
    pub signature: String,
}

pub async fn identity_wallet_link_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(wallet_service): Extension<Arc<crate::wallet_service::WalletService>>,
    headers: HeaderMap,
    Json(req): Json<WalletLinkIdentityRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;
    let address = auth_service
        .link_wallet_identity(identity.user_id, &req.address, &req.signature)
        .await
        .map_err(map_auth_error_public)?;
    if let Ok(chain) = crate::select_referral_chain(None) {
        let _ = wallet_service
            .link_wallet(identity.user_id, &chain, &address)
            .await;
    }
    Ok(Json(serde_json::json!({ "linked": true, "address": address })))
}

#[derive(serde::Deserialize)]
pub struct IdentityUnlinkRequest {
    pub provider: String,
    pub subject: String,
}

pub async fn identity_unlink_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(req): Json<IdentityUnlinkRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;
    auth_service
        .unlink_identity(identity.user_id, &req.provider, &req.subject)
        .await
        .map_err(map_auth_error_public)?;
    Ok(StatusCode::NO_CONTENT)
}

/// The four cookies every successful sign-in sets.
fn session_cookie_headers(resp: &auth::LoginResponse) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let access_max_age = resp.expires_in;
    let refresh_max_age = 60 * 60 * 24 * 30;
    let csrf_token = Uuid::new_v4().to_string();
    headers.insert(
        header::SET_COOKIE,
        auth_cookie("access_token", &resp.access_token, access_max_age),
    );
    headers.append(
        header::SET_COOKIE,
        auth_cookie("refresh_token", &resp.refresh_token, refresh_max_age),
    );
    headers.append(header::SET_COOKIE, csrf_cookie(&csrf_token, access_max_age));
    if let Ok((public_token, public_max_age)) =
        auth::generate_public_token(resp.user_id, &resp.username, resp.tier)
    {
        headers.append(
            header::SET_COOKIE,
            public_cookie("access_token_public", &public_token, public_max_age),
        );
    }
    headers
}

pub async fn request_password_reset_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(payload): Json<PasswordResetRequest>,
) -> Result<Json<PasswordResetResponse>, (StatusCode, String)> {
    let client_ip = resolve_client_ip(&headers, addr).to_string();
    if let Err(message) =
        crate::turnstile::verify(payload.cf_turnstile_token.as_deref(), Some(&client_ip)).await
    {
        IdentityApplication::auth_failure_delay().await;
        return Err((StatusCode::BAD_REQUEST, message));
    }
    let result = auth_service.request_password_reset(payload).await;
    audit::record(
        auth_service.pool(),
        audit::AuditEvent::new(
            audit::Actor::anonymous(&headers, None),
            audit::category::AUTH,
            "password_reset_requested",
        )
        .severity(audit::severity::WARNING)
        .success(result.is_ok()),
    )
    .await;
    match result {
        Ok(resp) => Ok(Json(resp)),
        Err(err) => {
            IdentityApplication::auth_failure_delay().await;
            Err(map_auth_error_public(err))
        }
    }
}

pub async fn reset_password_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<PasswordResetConfirmRequest>,
) -> Result<Json<PasswordResetResponse>, (StatusCode, String)> {
    let result = auth_service.reset_password(payload).await;
    audit::record(
        auth_service.pool(),
        audit::AuditEvent::new(
            audit::Actor::anonymous(&headers, None),
            audit::category::AUTH,
            "password_reset_completed",
        )
        .severity(audit::severity::WARNING)
        .success(result.is_ok()),
    )
    .await;
    match result {
        Ok(resp) => Ok(Json(resp)),
        Err(err) => {
            IdentityApplication::auth_failure_delay().await;
            Err(map_auth_error_public(err))
        }
    }
}

pub async fn current_user_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<CurrentUserResponse>, (StatusCode, String)> {
    let has_auth_header = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.starts_with("Bearer "))
        .unwrap_or(false);
    let has_access_cookie = cookie_value(&headers, "access_token").is_some();
    let has_refresh_cookie = cookie_value(&headers, "refresh_token").is_some();
    println!(
        "[auth][me] request auth_header={} access_cookie={} refresh_cookie={}",
        has_auth_header, has_access_cookie, has_refresh_cookie
    );
    let token = extract_auth_token(&headers).map_err(|code| {
        println!("[auth][me] missing auth token status={}", code);
        (code, String::new())
    })?;
    match tokio::time::timeout(AUTH_HANDLER_TIMEOUT, auth_service.get_current_user(&token)).await {
        Ok(Ok(resp)) => {
            println!(
                "[auth][me] success username={} tier={} admin={}",
                resp.username, resp.tier, resp.is_admin
            );
            Ok(Json(resp))
        }
        Ok(Err(err)) => {
            println!("[auth][me] failure detail={}", err);
            IdentityApplication::auth_failure_delay().await;
            Err(map_auth_error_public(err))
        }
        Err(_) => Err((
            StatusCode::GATEWAY_TIMEOUT,
            "current user lookup timed out".to_string(),
        )),
    }
}

pub async fn current_user_update_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<CurrentUserUpdateRequest>,
) -> Result<Json<CurrentUserResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    match tokio::time::timeout(
        AUTH_HANDLER_TIMEOUT,
        auth_service.update_current_user(&token, payload),
    )
    .await
    {
        Ok(Ok(resp)) => Ok(Json(resp)),
        Ok(Err(err)) => Err(map_auth_error_public(err)),
        Err(_) => Err((
            StatusCode::GATEWAY_TIMEOUT,
            "current user update timed out".to_string(),
        )),
    }
}

pub async fn trial_activate_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(business_metrics): Extension<Arc<crate::business_metrics::BusinessMetricsService>>,
    Extension(notification_service): Extension<
        Arc<crate::notification_service::NotificationService>,
    >,
    Extension(email_service): Extension<Arc<crate::email_service::EmailService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(payload): Json<TrialActivateRequest>,
) -> Result<Json<TrialActivateResponse>, (StatusCode, String)> {
    let email = payload.email.clone();
    let client_ip = Some(resolve_client_ip(&headers, addr).to_string());
    match auth_service.activate_free_trial(payload, client_ip).await {
        Ok(resp) => {
            let now = chrono::Utc::now();
            let month = format!("{:04}-{:02}", now.year(), now.month());
            let mut delta = MetricsDelta::default();
            delta.trials_started = 1;
            let event_id = format!("trial_started:{}", email.trim().to_lowercase());
            let _ = business_metrics.apply_delta(&event_id, &month, delta).await;
            let _ = notification_service
                .notify_trial_started_by_email(
                    &email,
                    None,
                    resp.trial_ends_at,
                    email_service.as_ref(),
                )
                .await;
            Ok(Json(resp))
        }
        Err(err) => {
            IdentityApplication::auth_failure_delay().await;
            Err(map_auth_error_public(err))
        }
    }
}

pub async fn current_user_totp_setup_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<TotpSetupResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    match tokio::time::timeout(AUTH_HANDLER_TIMEOUT, auth_service.begin_totp_setup(&token)).await {
        Ok(Ok(resp)) => Ok(Json(resp)),
        Ok(Err(err)) => Err(map_auth_error_public(err)),
        Err(_) => Err((
            StatusCode::GATEWAY_TIMEOUT,
            "totp setup timed out".to_string(),
        )),
    }
}

pub async fn current_user_totp_verify_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<TotpVerifyRequest>,
) -> Result<Json<CurrentUserResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    match tokio::time::timeout(
        AUTH_HANDLER_TIMEOUT,
        auth_service.verify_totp_setup(&token, payload),
    )
    .await
    {
        Ok(Ok(resp)) => Ok(Json(resp)),
        Ok(Err(err)) => Err(map_auth_error_public(err)),
        Err(_) => Err((
            StatusCode::GATEWAY_TIMEOUT,
            "totp verification timed out".to_string(),
        )),
    }
}

pub async fn current_user_totp_disable_handler(
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    proof: Option<Json<WalletProofRequest>>,
) -> Result<Json<CurrentUserResponse>, (StatusCode, String)> {
    let token = extract_auth_token(&headers).map_err(|code| (code, String::new()))?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(map_auth_error_public)?;
    if auth_service
        .has_wallet_identity(identity.user_id)
        .await
        .map_err(map_auth_error_public)?
    {
        let proof = proof
            .ok_or((StatusCode::UNAUTHORIZED, "A fresh wallet confirmation is required.".to_string()))?
            .wallet_proof;
        auth_service
            .consume_wallet_action_proof(identity.user_id, "totp_disable", proof)
            .await
            .map_err(map_auth_error_public)?;
    }
    match tokio::time::timeout(AUTH_HANDLER_TIMEOUT, auth_service.disable_totp(&token)).await {
        Ok(Ok(resp)) => Ok(Json(resp)),
        Ok(Err(err)) => Err(map_auth_error_public(err)),
        Err(_) => Err((
            StatusCode::GATEWAY_TIMEOUT,
            "totp disable timed out".to_string(),
        )),
    }
}

#[derive(serde::Deserialize)]
pub struct WalletProofRequest {
    pub wallet_proof: Uuid,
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

fn auth_cookie(name: &str, value: &str, max_age_seconds: i64) -> HeaderValue {
    let secure = is_secure_cookie();
    let secure_attr = if secure { "; Secure" } else { "" };
    let cookie = format!(
        "{name}={value}; Path=/; Max-Age={max_age_seconds}; HttpOnly; SameSite=Lax{secure_attr}"
    );
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn public_cookie(name: &str, value: &str, max_age_seconds: i64) -> HeaderValue {
    let secure = is_secure_cookie();
    let secure_attr = if secure { "; Secure" } else { "" };
    let cookie =
        format!("{name}={value}; Path=/; Max-Age={max_age_seconds}; SameSite=Lax{secure_attr}");
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn csrf_cookie(value: &str, max_age_seconds: i64) -> HeaderValue {
    let secure = is_secure_cookie();
    let secure_attr = if secure { "; Secure" } else { "" };
    let cookie =
        format!("csrf_token={value}; Path=/; Max-Age={max_age_seconds}; SameSite=Lax{secure_attr}");
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn clear_cookie(name: &str, http_only: bool) -> HeaderValue {
    let secure = is_secure_cookie();
    let secure_attr = if secure { "; Secure" } else { "" };
    let http_only_attr = if http_only { "; HttpOnly" } else { "" };
    let cookie = format!("{name}=; Path=/; Max-Age=0; SameSite=Lax{http_only_attr}{secure_attr}");
    HeaderValue::from_str(&cookie).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn is_secure_cookie() -> bool {
    std::env::var("COOKIE_SECURE")
        .map(|value| {
            let normalized = value.trim().to_ascii_lowercase();
            matches!(normalized.as_str(), "1" | "true" | "yes" | "on")
        })
        .unwrap_or_else(|_| {
            std::env::var("RUST_ENV")
                .map(|env| env == "production")
                .unwrap_or(false)
        })
}

fn resolve_client_ip(headers: &HeaderMap, addr: SocketAddr) -> std::net::IpAddr {
    let trust_proxy = std::env::var("TRUST_PROXY_HEADERS")
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false);

    if trust_proxy {
        if let Some(real_ip) = headers
            .get("x-real-ip")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<std::net::IpAddr>().ok())
        {
            return real_ip;
        }

        if let Some(forwarded) = headers
            .get("x-forwarded-for")
            .and_then(|value| value.to_str().ok())
        {
            for part in forwarded.split(',') {
                let candidate = part.trim();
                if candidate.is_empty() {
                    continue;
                }
                if let Ok(ip) = candidate.parse::<std::net::IpAddr>() {
                    return ip;
                }
            }
        }
    }

    addr.ip()
}

use chrono::Datelike;

#[cfg(test)]
mod tests {
    use axum::http::{header, HeaderMap, HeaderValue, StatusCode};

    use super::extract_auth_token;

    #[test]
    fn extract_auth_token_parity_with_main_behavior() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer abc123"),
        );
        assert_eq!(extract_auth_token(&headers).expect("bearer"), "abc123");

        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("foo=bar; access_token=cookie-token"),
        );
        assert_eq!(
            extract_auth_token(&headers).expect("cookie fallback"),
            "cookie-token"
        );

        let headers = HeaderMap::new();
        assert_eq!(
            extract_auth_token(&headers).expect_err("missing token"),
            StatusCode::UNAUTHORIZED
        );
    }
}
