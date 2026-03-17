use std::sync::Arc;

use axum::http::StatusCode;

use crate::auth::{AuthService, UserIdentity};
use crate::reseller::{
    ResellerAccount, ResellerCredits, ResellerLink, ResellerLinkClaims, ResellerLinkRequest,
    ResellerLinkResponse, ResellerPerformanceEntry, ResellerPricingConfig,
    ResellerPricingConfigUpdateRequest, ResellerPurchaseQuote, ResellerRegisterRequest,
    ResellerSale, ResellerService, ResellerWhitelistEntry, ResellerWhitelistUpsertRequest,
};
use crate::stripe_payment::{self, StripeService};

use super::domain::ValidatedPurchaseQuantity;

#[derive(Clone)]
pub struct IdentityGateway {
    auth_service: Arc<AuthService>,
}

impl IdentityGateway {
    pub fn new(auth_service: Arc<AuthService>) -> Self {
        Self { auth_service }
    }

    pub async fn authenticate(&self, token: &str) -> Result<UserIdentity, (StatusCode, String)> {
        self.auth_service
            .get_user_identity(token)
            .await
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Unauthorized".to_string()))
    }
}

#[derive(Clone)]
pub struct ResellerRepository {
    reseller_service: Arc<ResellerService>,
}

impl ResellerRepository {
    pub fn new(reseller_service: Arc<ResellerService>) -> Self {
        Self { reseller_service }
    }

    pub async fn register(
        &self,
        payload: ResellerRegisterRequest,
    ) -> Result<ResellerAccount, (StatusCode, String)> {
        self.reseller_service
            .register_reseller(payload)
            .await
            .map_err(|e| {
                let status = if e.to_lowercase().contains("exists") {
                    StatusCode::CONFLICT
                } else {
                    StatusCode::INTERNAL_SERVER_ERROR
                };
                (status, e)
            })
    }

    pub async fn get_by_email(&self, email: &str) -> Option<ResellerAccount> {
        self.reseller_service.get_reseller_by_email(email).await
    }

    pub async fn get_credits(&self, reseller_id: &str) -> Option<ResellerCredits> {
        self.reseller_service.get_credits(reseller_id).await
    }

    pub async fn get_link(&self, reseller_id: &str) -> Option<ResellerLink> {
        self.reseller_service.get_link(reseller_id).await
    }

    pub async fn get_quote(
        &self,
        quantity: ValidatedPurchaseQuantity,
    ) -> Result<ResellerPurchaseQuote, (StatusCode, String)> {
        self.reseller_service
            .quote_purchase(quantity.quantity, &quantity.tier)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e))
    }

    pub async fn get_stats(&self, reseller_id: &str) -> Option<crate::reseller::ResellerStats> {
        self.reseller_service.get_stats(reseller_id).await
    }

    pub async fn create_link(
        &self,
        reseller_id: &str,
        payload: ResellerLinkRequest,
        base_url: &str,
    ) -> Result<ResellerLinkResponse, (StatusCode, String)> {
        self.reseller_service
            .create_link(reseller_id, payload, base_url)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e))
    }

    pub async fn list_sales(&self, reseller_id: &str) -> Vec<ResellerSale> {
        self.reseller_service.list_sales(reseller_id).await
    }

    pub async fn list_performance(
        &self,
        sort_by: &str,
        sort_order: &str,
        limit: usize,
    ) -> Vec<ResellerPerformanceEntry> {
        self.reseller_service
            .list_reseller_performance(sort_by, sort_order, limit)
            .await
    }

    pub async fn list_all_sales(&self, limit: usize) -> Vec<ResellerSale> {
        self.reseller_service.list_all_sales(limit).await
    }

    pub async fn get_pricing_config(&self) -> ResellerPricingConfig {
        self.reseller_service.get_pricing_config().await
    }

    pub async fn update_pricing_config(
        &self,
        payload: ResellerPricingConfigUpdateRequest,
    ) -> Result<ResellerPricingConfig, (StatusCode, String)> {
        self.reseller_service
            .update_pricing_config(payload)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e))
    }

    pub async fn list_whitelist(&self) -> Vec<ResellerWhitelistEntry> {
        self.reseller_service.list_whitelist().await
    }

    pub async fn upsert_whitelist(
        &self,
        payload: ResellerWhitelistUpsertRequest,
    ) -> Result<ResellerWhitelistEntry, (StatusCode, String)> {
        self.reseller_service
            .upsert_whitelist(payload)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e))
    }

    pub async fn delete_whitelist(&self, email: &str) -> Result<(), (StatusCode, String)> {
        self.reseller_service
            .delete_whitelist(email)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e))
    }

    pub async fn validate_link_token(
        &self,
        token: &str,
    ) -> Result<ResellerLinkClaims, (StatusCode, String)> {
        self.reseller_service
            .validate_link_token(token)
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e))
    }

    pub async fn set_approved(
        &self,
        reseller_id: &str,
        approved: bool,
        notes: Option<String>,
    ) -> Result<(), StatusCode> {
        self.reseller_service
            .set_approved(reseller_id, approved, notes)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    }

    pub async fn set_credits(
        &self,
        reseller_id: &str,
        available_licenses: i32,
    ) -> Result<(), StatusCode> {
        self.reseller_service
            .set_credits(reseller_id, available_licenses)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    }

    pub async fn create_pending_purchase_session(
        &self,
        session_id: &str,
        reseller_id: &str,
        quote: &ResellerPurchaseQuote,
    ) -> Result<(), (StatusCode, String)> {
        self.reseller_service
            .create_pending_purchase_session(session_id, reseller_id, quote)
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
    }
}

#[derive(Clone)]
pub struct BillingGateway {
    stripe_service: Option<Arc<StripeService>>,
}

impl BillingGateway {
    pub fn new(stripe_service: Option<Arc<StripeService>>) -> Self {
        Self { stripe_service }
    }

    pub async fn create_checkout_session(
        &self,
        reseller_id: &str,
        quote: &ResellerPurchaseQuote,
    ) -> Result<(String, String), (StatusCode, String)> {
        let stripe_service = self.stripe_service.as_ref().ok_or((
            StatusCode::SERVICE_UNAVAILABLE,
            "Stripe not configured".to_string(),
        ))?;

        stripe_payment::create_reseller_bulk_checkout_session(stripe_service, reseller_id, quote)
            .await
            .map_err(|_| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Failed to create checkout session".to_string(),
                )
            })
    }
}
