use axum::http::StatusCode;

pub fn map_auth_error_public(err: crate::auth::AuthError) -> (StatusCode, String) {
    match err {
        crate::auth::AuthError::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
        crate::auth::AuthError::AlreadyExists(msg) => (StatusCode::CONFLICT, msg),
        crate::auth::AuthError::InvalidCredentials => {
            (StatusCode::UNAUTHORIZED, "Invalid credentials.".into())
        }
        crate::auth::AuthError::Unconfirmed => (
            StatusCode::FORBIDDEN,
            "Please confirm your email before logging in.".into(),
        ),
        crate::auth::AuthError::TwoFactorRequired {
            email_required,
            totp_required,
        } => (
            StatusCode::UNAUTHORIZED,
            serde_json::json!({
                "error": "Two-factor authentication required.",
                "code": "two_factor_required",
                "email_otp_required": email_required,
                "totp_required": totp_required,
            })
            .to_string(),
        ),
        crate::auth::AuthError::TwoFactorInvalid {
            email_required,
            totp_required,
        } => (
            StatusCode::UNAUTHORIZED,
            serde_json::json!({
                "error": "Invalid two-factor authentication code.",
                "code": "two_factor_invalid",
                "email_otp_required": email_required,
                "totp_required": totp_required,
            })
            .to_string(),
        ),
        crate::auth::AuthError::AdminApprovalRequired => (
            StatusCode::FORBIDDEN,
            "Admin login blocked: both IP and machine fingerprint changed. Another admin must approve this login.".into(),
        ),
        crate::auth::AuthError::Email(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Could not send confirmation email. Please try again in a few minutes.".into(),
        ),
        crate::auth::AuthError::Configuration(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Authentication service is temporarily unavailable due to configuration.".into(),
        ),
        crate::auth::AuthError::Database(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Authentication service is temporarily unavailable due to database issues.".into(),
        ),
        crate::auth::AuthError::NotFound => (StatusCode::NOT_FOUND, "Not found.".into()),
        _ => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Authentication failed unexpectedly.".into(),
        ),
    }
}
