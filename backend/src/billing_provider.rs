//! Provider-agnostic billing abstraction.
//!
//! All card billing flows through a [`BillingProvider`]. The concrete provider
//! (Stripe or Paddle) is chosen once at startup from the `PAYMENT_PROVIDER`
//! environment variable (see [`build_billing_provider`]) and inserted as an
//! axum `Extension<Option<Arc<dyn BillingProvider>>>`.
//!
//! Each provider is responsible for two provider-specific things only:
//!   1. creating a hosted checkout ([`BillingProvider::create_checkout`]), and
//!   2. verifying + parsing its webhook into normalized [`BillingEvent`]s
//!      ([`BillingProvider::parse_webhook`]).
//!
//! Everything downstream of a webhook — tier provisioning, bot sync, business
//! metrics, emails, affiliate commissions, reseller accounting — is shared,
//! provider-agnostic code living in [`apply_billing_event`]. Providers resolve
//! any data that needs a provider API call (e.g. resolving the account email
//! from a dispute) *during* parsing, so the shared engine never needs a
//! provider client.

use std::collections::HashMap;
use std::sync::Arc;

use axum::http::{HeaderMap, StatusCode};
use futures::future::BoxFuture;

use crate::affiliate::AffiliateService;
use crate::affiliate_commissions::record_affiliate_commissions;
use crate::auth::{AuthService, UserIdentity};
use crate::bot_user_sync::BotUserSyncService;
use crate::business_metrics::{BusinessMetricsService, MetricsDelta};
use crate::coupons::CouponService;
use crate::email_service::EmailService;
use crate::notification_service::NotificationService;
use crate::reseller::ResellerService;
use crate::stripe_payment::{
    CreateCheckoutRequest, PricingRegion, ResellerCheckout, StripeProvider, StripeService,
};

/// Error surface common to every billing provider. Mapped to HTTP status codes
/// by [`map_billing_error`] at the axum boundary.
#[derive(Debug)]
pub enum BillingError {
    /// The active provider does not implement this capability (e.g. Paddle has
    /// no Stripe-style coupon sync in the core-lifecycle scope).
    Unsupported,
    Unauthorized,
    BadRequest(String),
    /// The provider's upstream API returned an error / failed signature check.
    Upstream(String),
    Internal(String),
}

impl BillingError {
    pub fn bad_request(msg: impl Into<String>) -> Self {
        BillingError::BadRequest(msg.into())
    }
    pub fn upstream(msg: impl Into<String>) -> Self {
        BillingError::Upstream(msg.into())
    }
    pub fn internal(msg: impl Into<String>) -> Self {
        BillingError::Internal(msg.into())
    }
}

pub fn map_billing_error(err: BillingError) -> StatusCode {
    match err {
        BillingError::Unsupported => StatusCode::NOT_IMPLEMENTED,
        BillingError::Unauthorized => StatusCode::UNAUTHORIZED,
        BillingError::BadRequest(_) => StatusCode::BAD_REQUEST,
        BillingError::Upstream(_) => StatusCode::BAD_GATEWAY,
        BillingError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Inputs a provider needs to build a checkout. Stripe consumes `region` /
/// `reseller` / `coupon_service`; Paddle ignores them (it does its own
/// geo-pricing and discounting).
pub struct CheckoutContext<'a> {
    pub request: &'a CreateCheckoutRequest,
    pub identity: &'a UserIdentity,
    pub region: PricingRegion,
    pub reseller: Option<&'a ResellerCheckout>,
    pub coupon_service: &'a CouponService,
    /// Needed only for the zero-amount (fully-discounted) fast path, which
    /// provisions the tier directly without a hosted checkout.
    pub auth_service: &'a AuthService,
    pub bot_user_sync: Option<&'a BotUserSyncService>,
}

/// Result of creating a checkout.
pub enum CheckoutOutcome {
    /// Redirect/overlay the customer to this provider-hosted URL.
    Hosted { id: String, url: String },
    /// A fully-discounted (100% off) order: the tier was already provisioned,
    /// just send the customer to the success URL.
    ProvisionedFree { id: String, url: String },
}

/// One normalized, signature-verified webhook event. `id` is the provider's
/// own event id, used as the idempotency claim key. `month` is the
/// `YYYY-MM` bucket (provider event timestamp) for business metrics.
pub struct ParsedWebhookEvent {
    pub id: String,
    pub month: String,
    pub kind: BillingEvent,
}

/// A new subscription was paid for and should be provisioned.
pub struct ActivationData {
    pub email: Option<String>,
    pub tier_number: i32,
    /// Display name for the confirmation email (default "EpochalQuant Plan").
    pub tier_name: String,
    /// Label for metrics `tier_purchases` (default "Unknown").
    pub tier_label: String,
    pub billing_period: String,
    pub amount_total_cents: Option<i64>,
    pub coupon_code: Option<String>,
    pub coupon_percent: Option<i32>,
    /// Normalized monthly amount in dollars for MRR/ARR deltas.
    pub monthly_amount: f64,
    pub reseller_id: Option<String>,
    pub reseller_link_id: Option<String>,
    pub subscription_ref: Option<String>,
}

/// A recurring invoice was paid (renewal). Drives affiliate + reseller payouts.
pub struct RecurringData {
    pub email: Option<String>,
    pub amount_cents: i64,
    pub tier_label: Option<String>,
    /// Affiliate wallet from the subscription/invoice metadata, if present.
    /// When `None`, the engine falls back to looking the affiliate up by email.
    pub affiliate_address: Option<String>,
    pub subscription_id: Option<String>,
    pub reseller_id: Option<String>,
    pub reseller_link_id: Option<String>,
}

/// Provider-agnostic billing events. A provider's `parse_webhook` translates
/// its own webhook payload into these; [`apply_billing_event`] runs the shared
/// side effects.
pub enum BillingEvent {
    SubscriptionActivated(ActivationData),
    /// A reseller bulk license purchase (Stripe-only today).
    ResellerBulkPurchase {
        session_id: String,
        amount_cents: i64,
    },
    RecurringPaymentSucceeded(RecurringData),
    SubscriptionCanceled {
        email: Option<String>,
        monthly_amount: Option<f64>,
    },
    SubscriptionReactivated {
        monthly_amount: Option<f64>,
    },
    Refunded {
        email: Option<String>,
        /// `true` for a full refund (triggers a tier downgrade) — but ONLY for an
        /// actual subscription charge. A one-off marketplace purchase is reversed
        /// instead (see `purchase_id`/`provider_ref`) and never downgrades a tier.
        full: bool,
        refunded_cents: i64,
        monthly_amount: Option<f64>,
        /// Marketplace purchase id, when the refunded charge carried it (Stripe
        /// charge metadata). Lets the handler reverse the sale instead of
        /// treating it as a subscription refund.
        purchase_id: Option<String>,
        /// Originating charge/transaction id of the refunded payment. Matched
        /// against `marketplace_purchases.provider_ref` (Paddle transaction id)
        /// as a fallback way to recognize a marketplace refund.
        provider_ref: Option<String>,
    },
    DisputeOpened {
        email: Option<String>,
        amount_cents: i64,
        monthly_amount: Option<f64>,
    },
    DisputeClosed {
        email: Option<String>,
        won: bool,
    },
    /// A recurring payment failed. Starts the dunning grace window; access is
    /// NOT revoked here — the dunning worker downgrades only if the grace window
    /// elapses without recovery.
    PaymentFailed {
        email: Option<String>,
        grace_days: i64,
    },
    /// A previously-failing subscription paid successfully — clear dunning.
    PaymentRecovered {
        email: Option<String>,
    },
    /// A one-off marketplace strategy purchase was paid. Grants the buyer's
    /// copy and credits the creator via `MarketplaceService::complete_purchase`.
    MarketplaceStrategyPurchase {
        purchase_id: String,
        provider: &'static str,
        provider_ref: String,
    },
    /// An event we acknowledge but take no action on.
    Ignored,
}

/// The trait every card billing provider implements. Uses `BoxFuture` rather
/// than `async-trait` to match the existing `PaymentGateway` style in this
/// crate (keeps the dependency set unchanged).
pub trait BillingProvider: Send + Sync {
    /// `"stripe"` | `"paddle"`. Surfaced in `PaymentResponse.gateway`.
    fn name(&self) -> &'static str;

    fn create_checkout<'a>(
        &'a self,
        ctx: &'a CheckoutContext<'a>,
    ) -> BoxFuture<'a, Result<CheckoutOutcome, BillingError>>;

    /// Verify the webhook signature and translate it into normalized events.
    /// Any provider-API lookups required to resolve event data (e.g. resolving
    /// an account email from a dispute, or stamping subscription metadata)
    /// happen here so the shared engine stays provider-free.
    fn parse_webhook<'a>(
        &'a self,
        headers: &'a HeaderMap,
        body: &'a str,
    ) -> BoxFuture<'a, Result<Vec<ParsedWebhookEvent>, BillingError>>;

    /// URL of the customer self-service portal (cancel / update card).
    fn billing_portal_url<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<String, BillingError>>;

    /// Create a one-off hosted checkout for a marketplace strategy purchase.
    /// Returns `(provider_ref, checkout_url)`. The `purchase_id` is carried in
    /// provider metadata so the webhook can resolve it back to
    /// `MarketplaceService::complete_purchase`.
    fn create_marketplace_checkout<'a>(
        &'a self,
        purchase_id: &'a str,
        title: &'a str,
        amount_cents: i64,
    ) -> BoxFuture<'a, Result<(String, String), BillingError>>;
}

/// Borrowed bundle of the downstream services every webhook side effect needs.
pub struct BillingServices<'a> {
    pub auth: &'a AuthService,
    pub bot_sync: Option<&'a BotUserSyncService>,
    pub business_metrics: &'a BusinessMetricsService,
    pub email: &'a EmailService,
    pub notification: &'a NotificationService,
    pub affiliate: &'a AffiliateService,
    pub reseller: &'a ResellerService,
    pub marketplace: Option<&'a crate::marketplace::MarketplaceService>,
}

/// Run the shared, provider-agnostic side effects for one normalized event.
/// Returns `Err(status)` on a failure that should make the provider retry the
/// webhook (the caller releases the idempotency claim in that case).
pub async fn apply_billing_event(
    event: &ParsedWebhookEvent,
    svc: &BillingServices<'_>,
) -> Result<(), StatusCode> {
    match &event.kind {
        BillingEvent::MarketplaceStrategyPurchase {
            purchase_id,
            provider,
            provider_ref,
        } => {
            let Some(marketplace) = svc.marketplace else {
                tracing::error!(
                    "MarketplaceStrategyPurchase event but no MarketplaceService wired"
                );
                return Ok(());
            };
            match uuid::Uuid::parse_str(purchase_id) {
                Ok(pid) => {
                    if let Err(err) = marketplace
                        .complete_purchase(pid, provider, provider_ref)
                        .await
                    {
                        tracing::error!(
                            "Failed to complete marketplace purchase {}: {}",
                            purchase_id,
                            err
                        );
                        // Make the provider retry — the buyer paid and must get
                        // their copy / the creator their credit.
                        return Err(StatusCode::INTERNAL_SERVER_ERROR);
                    }
                }
                Err(_) => {
                    tracing::error!("Marketplace purchase id is not a UUID: {}", purchase_id);
                }
            }
        }
        BillingEvent::ResellerBulkPurchase {
            session_id,
            amount_cents,
        } => {
            if let Err(err) = svc
                .reseller
                .finalize_purchase_session(session_id, *amount_cents)
                .await
            {
                tracing::error!(
                    "Failed to finalize reseller bulk purchase session {}: {}",
                    session_id,
                    err
                );
            }
        }
        BillingEvent::SubscriptionActivated(data) => {
            // For customer subscriptions via a reseller link, consume the credit
            // and record the initial sale at activation time. record_subscription_payment
            // is idempotent (mark_subscription_if_new), so a later duplicate from a
            // recurring-payment event is safe.
            if let Some(reseller_id) = data.reseller_id.as_ref() {
                let link_id = data
                    .reseller_link_id
                    .as_deref()
                    .and_then(|value| uuid::Uuid::parse_str(value).ok());
                if let Err(err) = svc
                    .reseller
                    .record_subscription_payment(
                        reseller_id,
                        link_id,
                        data.amount_total_cents.unwrap_or(0),
                        data.email.clone(),
                        data.subscription_ref.clone(),
                    )
                    .await
                {
                    tracing::error!(
                        "Failed to record reseller sale on activation for {}: {}",
                        reseller_id,
                        err
                    );
                }
            }

            if let Some(email) = data.email.clone() {
                if let Err(err) = svc
                    .auth
                    .set_subscription_tier_by_email(&email, data.tier_number, "stripe", None)
                    .await
                {
                    tracing::error!("auth tier provisioning failed for {}: {}", email, err);
                    return Err(StatusCode::INTERNAL_SERVER_ERROR);
                }
                if let Some(sync) = svc.bot_sync {
                    if let Err(err) = sync
                        .set_subscription_tier_by_email(&email, data.tier_number)
                        .await
                    {
                        tracing::error!("bot tier provisioning failed for {}: {}", email, err);
                        return Err(StatusCode::INTERNAL_SERVER_ERROR);
                    }
                }

                if let Err(err) = svc
                    .email
                    .send_subscription_confirmation_email(
                        &email,
                        &data.tier_name,
                        &data.billing_period,
                        data.amount_total_cents,
                        data.coupon_code.as_deref(),
                        data.coupon_percent,
                    )
                    .await
                {
                    tracing::warn!("subscription email failed: {}", err);
                }
                let _ = svc
                    .notification
                    .notify_plan_upgraded_by_email(
                        &email,
                        &data.tier_name,
                        &data.billing_period,
                        data.amount_total_cents,
                        svc.email,
                    )
                    .await;

                if let Ok(converted) = svc.auth.mark_trial_converted_by_email(&email).await {
                    if converted {
                        let mut trial_delta = MetricsDelta::default();
                        trial_delta.trials_converted = 1;
                        let _ = svc
                            .business_metrics
                            .apply_delta(
                                &format!("trial_converted:{}", event.id),
                                &event.month,
                                trial_delta,
                            )
                            .await;
                    }
                }
            }

            let mut delta = MetricsDelta::default();
            delta.new_subscriptions = 1;
            delta.active_subscriptions = 1;
            delta.mrr = data.monthly_amount;
            delta.arr = data.monthly_amount * 12.0;
            delta.tier_purchases.insert(data.tier_label.clone(), 1);
            let _ = svc
                .business_metrics
                .apply_delta(&event.id, &event.month, delta)
                .await;
        }
        BillingEvent::RecurringPaymentSucceeded(data) => {
            let primary_affiliate = if let Some(address) = data.affiliate_address.clone() {
                Some(address)
            } else if let Some(email) = data.email.clone() {
                svc.affiliate
                    .find_affiliate_for_email(&email)
                    .await
                    .map(|attr| attr.affiliate_address)
            } else {
                None
            };

            if let Err(err) = record_affiliate_commissions(
                svc.affiliate,
                primary_affiliate,
                data.amount_cents,
                "subscription_recurring",
                data.email.clone(),
                data.subscription_id.clone(),
            )
            .await
            {
                tracing::error!(
                    "Failed to record affiliate commissions on recurring payment: {}",
                    err
                );
            }

            if let Some(reseller_id) = data.reseller_id.as_ref() {
                let link_id = data
                    .reseller_link_id
                    .as_deref()
                    .and_then(|value| uuid::Uuid::parse_str(value).ok());
                if let Err(err) = svc
                    .reseller
                    .record_subscription_payment(
                        reseller_id,
                        link_id,
                        data.amount_cents,
                        data.email.clone(),
                        data.subscription_id.clone(),
                    )
                    .await
                {
                    tracing::error!(
                        "Failed to record reseller subscription payment for {}: {}",
                        reseller_id,
                        err
                    );
                }
            }

            // A successful recurring charge clears any pending dunning state.
            if let Some(email) = data.email.as_ref().filter(|v| !v.is_empty()) {
                if let Err(err) = svc.auth.clear_subscription_past_due(email).await {
                    tracing::warn!("dunning: failed to clear past-due for {}: {}", email, err);
                }
            }

            let mut delta = MetricsDelta::default();
            let amount_dollars = data.amount_cents as f64 / 100.0;
            delta.revenue_gross = amount_dollars;
            delta.revenue_net = amount_dollars;
            if let Some(tier_name) = data.tier_label.clone() {
                delta.tier_purchases.insert(tier_name, 1);
            }
            let _ = svc
                .business_metrics
                .apply_delta(&event.id, &event.month, delta)
                .await;
        }
        BillingEvent::PaymentFailed { email, grace_days } => {
            // Start the grace window; don't revoke access yet (Stripe keeps
            // retrying). The dunning worker downgrades if the window elapses.
            if let Some(email) = email.as_ref().filter(|v| !v.is_empty()) {
                match svc.auth.mark_subscription_past_due(email, *grace_days).await {
                    Ok(true) => {
                        svc.auth
                            .record_subscription_event_public(email, "payment_failed", "stripe")
                            .await;
                        tracing::warn!(
                            "dunning: {} entered grace window ({} days) after failed payment",
                            email,
                            grace_days
                        );
                    }
                    Ok(false) => {}
                    Err(err) => tracing::error!("dunning: mark past-due failed for {}: {}", email, err),
                }
            }
        }
        BillingEvent::PaymentRecovered { email } => {
            if let Some(email) = email.as_ref().filter(|v| !v.is_empty()) {
                if let Err(err) = svc.auth.clear_subscription_past_due(email).await {
                    tracing::warn!("dunning: failed to clear past-due for {}: {}", email, err);
                }
            }
        }
        BillingEvent::SubscriptionCanceled {
            email,
            monthly_amount,
        } => {
            if let Some(email) = email.as_ref().filter(|v| !v.is_empty()) {
                if let Err(err) = svc
                    .auth
                    .set_subscription_tier_by_email(email, 0, "stripe", None)
                    .await
                {
                    tracing::error!("auth tier rollback failed for {}: {}", email, err);
                    return Err(StatusCode::INTERNAL_SERVER_ERROR);
                }
                if let Some(sync) = svc.bot_sync {
                    if let Err(err) = sync.set_subscription_tier_by_email(email, 0).await {
                        tracing::error!("bot tier rollback failed for {}: {}", email, err);
                        return Err(StatusCode::INTERNAL_SERVER_ERROR);
                    }
                }
            }
            let mut delta = MetricsDelta::default();
            delta.active_subscriptions = -1;
            delta.canceled_subscriptions = 1;
            if let Some(monthly_amount) = monthly_amount {
                delta.mrr = -monthly_amount;
                delta.arr = -monthly_amount * 12.0;
            }
            let _ = svc
                .business_metrics
                .apply_delta(&event.id, &event.month, delta)
                .await;
        }
        BillingEvent::SubscriptionReactivated { monthly_amount } => {
            let mut delta = MetricsDelta::default();
            delta.active_subscriptions = 1;
            delta.reactivated_subscriptions = 1;
            if let Some(monthly_amount) = monthly_amount {
                delta.mrr = *monthly_amount;
                delta.arr = monthly_amount * 12.0;
            }
            let _ = svc
                .business_metrics
                .apply_delta(
                    &format!("subscription_reactivated:{}", event.id),
                    &event.month,
                    delta,
                )
                .await;
        }
        BillingEvent::Refunded {
            email,
            full,
            refunded_cents,
            monthly_amount,
            purchase_id,
            provider_ref,
        } => {
            // Marketplace-first: if this refund maps to a one-off strategy
            // purchase, reverse the SALE (mark refunded, offset creator earnings,
            // revoke the copy) and STOP — it must never downgrade the buyer's
            // subscription tier. Only fall through to the subscription-refund
            // path when no marketplace purchase matches.
            if let Some(marketplace) = svc.marketplace {
                let pid = purchase_id
                    .as_deref()
                    .and_then(|s| uuid::Uuid::parse_str(s).ok());
                if pid.is_some() || provider_ref.is_some() {
                    match marketplace
                        .refund_strategy_purchase(pid, provider_ref.as_deref())
                        .await
                    {
                        Ok(true) => {
                            tracing::info!(
                                "marketplace refund: reversed sale (purchase_id={:?}, provider_ref={:?})",
                                purchase_id,
                                provider_ref
                            );
                            if *refunded_cents > 0 {
                                let mut delta = MetricsDelta::default();
                                let amount_dollars = *refunded_cents as f64 / 100.0;
                                delta.refunds = amount_dollars;
                                delta.revenue_net = -amount_dollars;
                                // One-off sale: no MRR/ARR impact.
                                let _ = svc
                                    .business_metrics
                                    .apply_delta(&event.id, &event.month, delta)
                                    .await;
                            }
                            return Ok(());
                        }
                        Ok(false) => {
                            // Not a marketplace purchase — fall through to the
                            // subscription-refund handling below.
                        }
                        Err(err) => {
                            tracing::error!("marketplace refund reversal failed: {}", err);
                            return Err(StatusCode::INTERNAL_SERVER_ERROR);
                        }
                    }
                }
            }

            if *refunded_cents > 0 {
                let mut delta = MetricsDelta::default();
                let amount_dollars = *refunded_cents as f64 / 100.0;
                delta.refunds = amount_dollars;
                delta.revenue_net = -amount_dollars;
                let monthly = monthly_amount.unwrap_or(amount_dollars);
                delta.mrr = -monthly;
                delta.arr = -monthly * 12.0;
                let _ = svc
                    .business_metrics
                    .apply_delta(&event.id, &event.month, delta)
                    .await;
            }

            // Downgrade access only on a FULL refund. Partial refunds keep access.
            if *full {
                match email.as_ref().filter(|v| !v.is_empty()) {
                    Some(email) => {
                        if let Err(err) = svc
                            .auth
                            .set_subscription_tier_by_email(email, 0, "stripe", None)
                            .await
                        {
                            tracing::error!("refund: tier downgrade failed for {}: {}", email, err);
                            return Err(StatusCode::INTERNAL_SERVER_ERROR);
                        }
                        tracing::info!("refund: downgraded {} to tier 0 (full refund)", email);
                        if let Some(sync) = svc.bot_sync {
                            if let Err(err) = sync.set_subscription_tier_by_email(email, 0).await {
                                tracing::error!(
                                    "refund: bot tier downgrade failed for {}: {}",
                                    email,
                                    err
                                );
                                return Err(StatusCode::INTERNAL_SERVER_ERROR);
                            }
                        }
                    }
                    None => tracing::warn!(
                        "refund: full refund but no email found to downgrade; manual review needed"
                    ),
                }
            }
        }
        BillingEvent::DisputeOpened {
            email,
            amount_cents,
            monthly_amount,
        } => {
            if *amount_cents > 0 {
                let mut delta = MetricsDelta::default();
                let amount_dollars = *amount_cents as f64 / 100.0;
                delta.chargebacks = amount_dollars;
                delta.revenue_net = -amount_dollars;
                let monthly = monthly_amount.unwrap_or(amount_dollars);
                delta.mrr = -monthly;
                delta.arr = -monthly * 12.0;
                let _ = svc
                    .business_metrics
                    .apply_delta(&event.id, &event.month, delta)
                    .await;
            }

            // A chargeback is a strong revoke signal. Preserve the prior tier so
            // it can be reinstated if the dispute is later won.
            match email.as_ref().filter(|v| !v.is_empty()) {
                Some(email) => {
                    if let Err(err) = svc.auth.revoke_tier_preserving_restore(email).await {
                        tracing::error!("dispute: tier downgrade failed for {}: {}", email, err);
                        return Err(StatusCode::INTERNAL_SERVER_ERROR);
                    }
                    tracing::info!("dispute: downgraded {} to tier 0 (chargeback)", email);
                    if let Some(sync) = svc.bot_sync {
                        if let Err(err) = sync.set_subscription_tier_by_email(email, 0).await {
                            tracing::error!(
                                "dispute: bot tier downgrade failed for {}: {}",
                                email,
                                err
                            );
                            return Err(StatusCode::INTERNAL_SERVER_ERROR);
                        }
                    }
                }
                None => tracing::warn!(
                    "dispute: chargeback but no email found to downgrade; manual review needed"
                ),
            }
        }
        BillingEvent::DisputeClosed { email, won } => {
            if !*won {
                tracing::info!("dispute closed (not won); access stays revoked");
                return Ok(());
            }
            match email.as_ref().filter(|v| !v.is_empty()) {
                Some(email) => match svc.auth.restore_tier_after_dispute(email).await {
                    Ok(Some(tier)) => {
                        tracing::info!("dispute won: restored {} to tier {}", email, tier);
                        if let Some(sync) = svc.bot_sync {
                            if let Err(err) = sync.set_subscription_tier_by_email(email, tier).await {
                                tracing::error!(
                                    "dispute won: bot tier restore failed for {}: {}",
                                    email,
                                    err
                                );
                                return Err(StatusCode::INTERNAL_SERVER_ERROR);
                            }
                        }
                    }
                    Ok(None) => {
                        tracing::info!("dispute won: nothing pending to restore for {}", email)
                    }
                    Err(err) => {
                        tracing::error!("dispute won: tier restore failed for {}: {}", email, err);
                        return Err(StatusCode::INTERNAL_SERVER_ERROR);
                    }
                },
                None => tracing::warn!(
                    "dispute won: no email found to restore; manual review needed"
                ),
            }
        }
        BillingEvent::Ignored => {}
    }

    Ok(())
}

/// Generic webhook endpoint shared by every provider. Resolves the active
/// provider, verifies + parses the payload, then for each normalized event:
/// claims the event id for at-most-once side effects, runs
/// [`apply_billing_event`], and releases the claim on failure so the provider's
/// retry can re-process.
#[allow(clippy::too_many_arguments)]
pub async fn handle_provider_webhook(
    axum::Extension(provider): axum::Extension<Option<Arc<dyn BillingProvider>>>,
    axum::Extension(affiliate_service): axum::Extension<Arc<AffiliateService>>,
    axum::Extension(reseller_service): axum::Extension<Arc<ResellerService>>,
    axum::Extension(email_service): axum::Extension<Arc<EmailService>>,
    axum::Extension(notification_service): axum::Extension<Arc<NotificationService>>,
    axum::Extension(auth_service): axum::Extension<Arc<AuthService>>,
    axum::Extension(bot_user_sync): axum::Extension<Option<Arc<BotUserSyncService>>>,
    axum::Extension(business_metrics): axum::Extension<Arc<BusinessMetricsService>>,
    axum::Extension(marketplace): axum::Extension<Arc<crate::marketplace::MarketplaceService>>,
    headers: HeaderMap,
    body: String,
) -> Result<StatusCode, StatusCode> {
    let provider = provider.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let events = provider
        .parse_webhook(&headers, &body)
        .await
        .map_err(map_billing_error)?;

    for event in events {
        let claimed = business_metrics
            .try_claim_webhook_event(&event.id)
            .await
            .map_err(|err| {
                tracing::error!("Failed to claim webhook event {}: {}", event.id, err);
                StatusCode::INTERNAL_SERVER_ERROR
            })?;
        if !claimed {
            tracing::info!("Skipping duplicate webhook event: {}", event.id);
            continue;
        }

        let services = BillingServices {
            auth: auth_service.as_ref(),
            bot_sync: bot_user_sync.as_deref(),
            business_metrics: business_metrics.as_ref(),
            email: email_service.as_ref(),
            notification: notification_service.as_ref(),
            affiliate: affiliate_service.as_ref(),
            reseller: reseller_service.as_ref(),
            marketplace: Some(marketplace.as_ref()),
        };

        if let Err(status) = apply_billing_event(&event, &services).await {
            if let Err(err) = business_metrics.release_webhook_event(&event.id).await {
                tracing::error!(
                    "Failed to release webhook event {} after processing error: {}",
                    event.id,
                    err
                );
            }
            return Err(status);
        }
    }

    Ok(StatusCode::OK)
}

/// Build the active billing provider from `PAYMENT_PROVIDER` (default
/// `"stripe"`). Returns `None` (→ 503 on payment endpoints) when the selected
/// provider's secrets are missing, mirroring the previous Stripe-only fallback.
///
/// The already-constructed `stripe` service is reused so Stripe env parsing
/// happens once and the Stripe-only endpoints (annual installments, coupon
/// sync) share the same instance.
pub fn build_billing_provider(
    stripe: Option<Arc<StripeService>>,
) -> Option<Arc<dyn BillingProvider>> {
    let selected = std::env::var("PAYMENT_PROVIDER")
        .unwrap_or_else(|_| "stripe".to_string())
        .trim()
        .to_lowercase();

    match selected.as_str() {
        "paddle" => match crate::paddle_payment::PaddleService::new() {
            Ok(service) => {
                println!("✅ Billing provider: Paddle");
                Some(Arc::new(crate::paddle_payment::PaddleProvider::new(Arc::new(
                    service,
                ))) as Arc<dyn BillingProvider>)
            }
            Err(e) => {
                println!("⚠️  Paddle selected (PAYMENT_PROVIDER=paddle) but not configured: {e}");
                println!("   Payment endpoints will return 503 until PADDLE_* secrets are set");
                None
            }
        },
        other => {
            if other != "stripe" {
                println!("⚠️  Unknown PAYMENT_PROVIDER='{other}', defaulting to Stripe");
            }
            match &stripe {
                Some(_) => println!("✅ Billing provider: Stripe"),
                None => println!("⚠️  Stripe selected but not configured; payment endpoints 503"),
            }
            stripe.map(|s| Arc::new(StripeProvider::new(s)) as Arc<dyn BillingProvider>)
        }
    }
}

/// Helper for providers that need to bucket a unix timestamp into `YYYY-MM`.
pub fn month_from_unix(timestamp: i64) -> String {
    use chrono::Datelike;
    let dt = chrono::DateTime::<chrono::Utc>::from_timestamp(timestamp, 0)
        .unwrap_or_else(chrono::Utc::now);
    format!("{:04}-{:02}", dt.year(), dt.month())
}

/// Re-export so providers can build the metadata-driven monthly amount the same
/// way the metrics deltas expect.
pub type MetadataMap = HashMap<String, String>;
