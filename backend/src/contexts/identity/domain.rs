use axum::http::StatusCode;

pub fn map_auth_error_public(err: crate::auth::AuthError) -> (StatusCode, String) {
    match err {
        crate::auth::AuthError::Validation(msg) => (StatusCode::BAD_REQUEST, msg),
        crate::auth::AuthError::TwoFactorRequired => (
            StatusCode::UNAUTHORIZED,
            "Two-factor authentication required. Check your email for the verification code.".into(),
        ),
        crate::auth::AuthError::TwoFactorInvalid => (
            StatusCode::UNAUTHORIZED,
            "Invalid two-factor authentication code.".into(),
        ),
        crate::auth::AuthError::AdminApprovalRequired => (
            StatusCode::FORBIDDEN,
            "Admin login blocked: both IP and machine fingerprint changed. Another admin must approve this login.".into(),
        ),
        crate::auth::AuthError::Email(_)
        | crate::auth::AuthError::Configuration(_)
        | crate::auth::AuthError::Database(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "Authentication failed".into())
        }
        _ => (StatusCode::UNAUTHORIZED, "Authentication failed".into()),
    }
}
