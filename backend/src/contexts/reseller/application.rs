use axum::http::StatusCode;
use serde::Serialize;

use crate::auth::UserIdentity;
use crate::reseller::{
    ResellerAccount, ResellerCredits, ResellerLink, ResellerLinkClaims, ResellerLinkRequest,
    ResellerLinkResponse, ResellerPerformanceEntry, ResellerPricingConfig,
    ResellerPricingConfigUpdateRequest, ResellerPurchaseQuote, ResellerPurchaseRequest,
    ResellerRegisterRequest, ResellerSale, ResellerWhitelistEntry, ResellerWhitelistUpsertRequest,
};

use super::domain::{
    normalize_base_url, normalize_sort, validate_link_request, validate_pricing_update,
    DomainError, ValidatedPurchaseQuantity, ValidatedRegistration,
};
use super::infrastructure::{BillingGateway, IdentityGateway, ResellerRepository};

#[derive(Serialize)]
pub struct ResellerMeResponse {
    pub account: Option<ResellerAccount>,
    pub credits: Option<ResellerCredits>,
    pub link: Option<ResellerLink>,
    pub stats: Option<ResellerPublicStats>,
}

#[derive(Serialize)]
pub struct ResellerPublicStats {
    pub conversion_score: i32,
    pub total_sales_count: i64,
    pub initial_sales_count: i64,
    pub renewal_sales_count: i64,
    pub total_conversions: i64,
    pub total_sold_cents: i64,
    pub total_payout_cents: i64,
    pub total_licenses_purchased: i32,
    pub total_license_purchase_cents: i64,
}

#[derive(Serialize)]
pub struct ResellerPurchaseCheckoutResponse {
    pub session_id: String,
    pub url: String,
}

#[derive(Clone)]
pub struct ResellerApplication {
    identity: IdentityGateway,
    reseller: ResellerRepository,
    billing: BillingGateway,
}

impl ResellerApplication {
    pub fn new(
        identity: IdentityGateway,
        reseller: ResellerRepository,
        billing: BillingGateway,
    ) -> Self {
        Self {
            identity,
            reseller,
            billing,
        }
    }

    pub async fn register(
        &self,
        identity: &UserIdentity,
        payload: ResellerRegisterRequest,
    ) -> Result<ResellerAccount, (StatusCode, String)> {
        let validated = ValidatedRegistration::try_from(payload).map_err(map_domain_error)?;
        let request = ResellerRegisterRequest {
            reseller_id: validated.reseller_id,
            // Identity is authoritative. Never allow a caller to create or claim a
            // reseller account for someone else's email address.
            username: identity.username.clone(),
            email: identity.email.clone(),
        };
        self.reseller.register(request).await
    }

    pub async fn get_identity(&self, token: &str) -> Result<UserIdentity, (StatusCode, String)> {
        self.identity.authenticate(token).await
    }

    pub async fn me(&self, identity: &UserIdentity) -> ResellerMeResponse {
        let account = self.reseller.get_by_email(&identity.email).await;
        let (credits, link) = if let Some(ref account) = account {
            let credits = self.reseller.get_credits(&account.reseller_id).await;
            let link = self.reseller.get_link(&account.reseller_id).await;
            (credits, link)
        } else {
            (None, None)
        };

        let stats = if let Some(ref account) = account {
            self.reseller
                .get_stats(&account.reseller_id)
                .await
                .map(|stats| ResellerPublicStats {
                    conversion_score: stats.conversion_score,
                    total_sales_count: stats.total_sales_count,
                    initial_sales_count: stats.initial_sales_count,
                    renewal_sales_count: stats.renewal_sales_count,
                    total_conversions: stats.total_conversions,
                    total_sold_cents: stats.total_sold_cents,
                    total_payout_cents: stats.total_payout_cents,
                    total_licenses_purchased: stats.total_licenses_purchased,
                    total_license_purchase_cents: stats.total_license_purchase_cents,
                })
        } else {
            None
        };

        ResellerMeResponse {
            account,
            credits,
            link,
            stats,
        }
    }

    pub async fn purchase_quote(
        &self,
        identity: &UserIdentity,
        payload: ResellerPurchaseRequest,
    ) -> Result<ResellerPurchaseQuote, (StatusCode, String)> {
        let quantity = ValidatedPurchaseQuantity::try_from(payload).map_err(map_domain_error)?;
        self.get_reseller_for_identity(identity).await?;
        self.reseller.get_quote(quantity).await
    }

    pub async fn purchase_checkout(
        &self,
        identity: &UserIdentity,
        payload: ResellerPurchaseRequest,
    ) -> Result<ResellerPurchaseCheckoutResponse, (StatusCode, String)> {
        let quantity = ValidatedPurchaseQuantity::try_from(payload).map_err(map_domain_error)?;
        let account = self.get_reseller_for_identity(identity).await?;
        let quote = self.reseller.get_quote(quantity).await?;
        let (session_id, url) = self
            .billing
            .create_checkout_session(&account.reseller_id, &quote)
            .await?;
        self.reseller
            .create_pending_purchase_session(&session_id, &account.reseller_id, &quote)
            .await?;

        Ok(ResellerPurchaseCheckoutResponse { session_id, url })
    }

    pub async fn create_link(
        &self,
        identity: &UserIdentity,
        payload: ResellerLinkRequest,
    ) -> Result<ResellerLinkResponse, (StatusCode, String)> {
        validate_link_request(&payload).map_err(map_domain_error)?;
        let account = self.get_reseller_for_identity(identity).await?;
        let base_url = normalize_base_url();
        self.reseller
            .create_link(&account.reseller_id, payload, &base_url)
            .await
    }

    pub async fn list_sales(
        &self,
        identity: &UserIdentity,
    ) -> Result<Vec<ResellerSale>, (StatusCode, String)> {
        let account = self.get_reseller_for_identity(identity).await?;
        Ok(self.reseller.list_sales(&account.reseller_id).await)
    }

    pub async fn list_performance(
        &self,
        sort_by: Option<&str>,
        sort_order: Option<&str>,
        limit: usize,
    ) -> Vec<ResellerPerformanceEntry> {
        let (sort_by, sort_order) = normalize_sort(sort_by, sort_order);
        self.reseller
            .list_performance(&sort_by, &sort_order, limit)
            .await
    }

    pub async fn list_all_sales(&self, limit: usize) -> Vec<ResellerSale> {
        self.reseller.list_all_sales(limit).await
    }

    pub async fn get_pricing_config(&self) -> ResellerPricingConfig {
        self.reseller.get_pricing_config().await
    }

    pub async fn update_pricing_config(
        &self,
        payload: ResellerPricingConfigUpdateRequest,
    ) -> Result<ResellerPricingConfig, (StatusCode, String)> {
        validate_pricing_update(&payload).map_err(map_domain_error)?;
        self.reseller.update_pricing_config(payload).await
    }

    pub async fn list_whitelist(&self) -> Vec<ResellerWhitelistEntry> {
        self.reseller.list_whitelist().await
    }

    pub async fn upsert_whitelist(
        &self,
        payload: ResellerWhitelistUpsertRequest,
    ) -> Result<ResellerWhitelistEntry, (StatusCode, String)> {
        self.reseller.upsert_whitelist(payload).await
    }

    pub async fn delete_whitelist(&self, email: &str) -> Result<(), (StatusCode, String)> {
        self.reseller.delete_whitelist(email).await
    }

    pub async fn decode_token(
        &self,
        token: &str,
    ) -> Result<ResellerLinkClaims, (StatusCode, String)> {
        self.reseller.validate_link_token(token).await
    }

    pub async fn set_approved(
        &self,
        reseller_id: &str,
        approved: bool,
        notes: Option<String>,
    ) -> Result<(), StatusCode> {
        self.reseller
            .set_approved(reseller_id, approved, notes)
            .await
    }

    pub async fn set_credits(
        &self,
        reseller_id: &str,
        available_licenses: i32,
    ) -> Result<(), StatusCode> {
        self.reseller
            .set_credits(reseller_id, available_licenses)
            .await
    }

    async fn get_reseller_for_identity(
        &self,
        identity: &UserIdentity,
    ) -> Result<ResellerAccount, (StatusCode, String)> {
        let account = self
            .reseller
            .get_by_email(&identity.email)
            .await
            .ok_or((StatusCode::NOT_FOUND, "Reseller not found".to_string()))?;
        if !account.approved {
            return Err((
                StatusCode::FORBIDDEN,
                "Reseller account is not approved".to_string(),
            ));
        }
        Ok(account)
    }
}

fn map_domain_error(err: DomainError) -> (StatusCode, String) {
    (err.status, err.message)
}
