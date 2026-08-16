use axum::http::StatusCode;

use crate::reseller::{
    ResellerLinkRequest, ResellerPricingConfigUpdateRequest, ResellerPurchaseRequest,
    ResellerRegisterRequest,
};

#[derive(Debug, Clone)]
pub struct DomainError {
    pub status: StatusCode,
    pub message: String,
}

impl DomainError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ValidatedRegistration {
    pub reseller_id: String,
    pub username: String,
    pub email: String,
}

impl TryFrom<ResellerRegisterRequest> for ValidatedRegistration {
    type Error = DomainError;

    fn try_from(payload: ResellerRegisterRequest) -> Result<Self, Self::Error> {
        let reseller_id = payload.reseller_id.trim().to_string();
        if reseller_id.is_empty() || reseller_id.len() > 64 {
            return Err(DomainError::bad_request("Invalid reseller id"));
        }

        let username = payload.username.trim().to_string();
        if username.is_empty() || username.len() > 64 {
            return Err(DomainError::bad_request("Invalid username"));
        }

        let email = payload.email.trim().to_lowercase();
        if email.is_empty() || email.len() > 256 || !is_valid_email(&email) {
            return Err(DomainError::bad_request("Invalid email format"));
        }

        Ok(Self {
            reseller_id,
            username,
            email,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ValidatedPurchaseQuantity {
    pub quantity: i32,
    pub tier: String,
}

impl TryFrom<ResellerPurchaseRequest> for ValidatedPurchaseQuantity {
    type Error = DomainError;

    fn try_from(payload: ResellerPurchaseRequest) -> Result<Self, Self::Error> {
        Ok(Self {
            quantity: payload.quantity,
            tier: payload.tier.trim().to_lowercase(),
        })
    }
}

pub fn validate_link_request(payload: &ResellerLinkRequest) -> Result<(), DomainError> {
    let _ = payload;
    Ok(())
}

pub fn validate_pricing_update(
    payload: &ResellerPricingConfigUpdateRequest,
) -> Result<(), DomainError> {
    let _ = payload;
    Ok(())
}

pub fn normalize_sort(sort_by: Option<&str>, sort_order: Option<&str>) -> (String, String) {
    let sort_by = sort_by.unwrap_or("score").to_string();
    let sort_order = sort_order.unwrap_or("desc").to_string();
    (sort_by, sort_order)
}

pub fn normalize_base_url() -> String {
    std::env::var("APP_BASE_URL")
        .or_else(|_| std::env::var("REPLIT_DEV_DOMAIN"))
        .map(|domain| {
            if domain.starts_with("http") {
                domain
            } else {
                format!("https://{domain}")
            }
        })
        .unwrap_or_else(|_| "http://localhost:5000".to_string())
}

pub fn is_valid_email(email: &str) -> bool {
    let email = email.trim();
    if email.len() > 254 {
        return false;
    }
    let mut parts = email.split('@');
    let local = match parts.next() {
        Some(part) if !part.is_empty() && part.len() <= 64 => part,
        _ => return false,
    };
    let domain = match parts.next() {
        Some(part) if !part.is_empty() => part,
        _ => return false,
    };
    if parts.next().is_some() {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    !email.chars().any(|c| c.is_whitespace())
}

#[cfg(test)]
mod tests {
    use super::is_valid_email;

    #[test]
    fn email_validation_matches_expected_cases() {
        assert!(is_valid_email("user@example.com"));
        assert!(is_valid_email("a.b+c@example.co.uk"));
        assert!(!is_valid_email("invalid"));
        assert!(!is_valid_email("@example.com"));
        assert!(!is_valid_email("user@"));
        assert!(!is_valid_email("user@localhost"));
        assert!(!is_valid_email("user..dots@example.com"));
        assert!(!is_valid_email("user@.example.com"));
        assert!(is_valid_email("user@example.com "));
        assert!(is_valid_email(" user@example.com"));
        assert!(!is_valid_email("user @example.com"));
    }
}
