use crate::auth::{AuthService, UserIdentity};
use crate::reseller::ResellerService;
use axum::{
    extract::{Json, Path, Query},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Extension,
};
use bs58;
use chrono::{DateTime, Datelike, Duration, Utc};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::RwLock;
use uuid::Uuid;

const ERC20_TRANSFER_TOPIC: &str =
    "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";

#[derive(Debug, Deserialize, Clone)]
pub struct CryptoGatewayConfig {
    pub version: u32,
    pub defaults: CryptoGatewayDefaults,
    pub chains: HashMap<String, ChainConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct CryptoGatewayDefaults {
    pub confirmations: u64,
    pub payment_expiry_seconds: u64,
    pub amount_tolerance_bps: u32,
    #[serde(default = "default_false")]
    pub strict_balance_check: bool,
    #[serde(default = "default_retention_days")]
    pub state_retention_days: u64,
    #[serde(default = "default_true")]
    pub auto_detect_enabled: bool,
    #[serde(default = "default_auto_detect_max_blocks")]
    pub auto_detect_max_blocks: u64,
    #[serde(default = "default_auto_detect_interval_seconds")]
    pub auto_detect_interval_seconds: u64,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ChainConfig {
    pub enabled: bool,
    #[serde(rename = "type")]
    pub chain_type: String,
    pub chain_id: Option<u64>,
    pub rpc: RpcConfig,
    pub native_token: TokenInfo,
    pub confirmations: Option<u64>,
    pub recipient: String,
    pub tokens: HashMap<String, TokenConfig>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct RpcConfig {
    pub http: Vec<String>,
    pub ws: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct TokenInfo {
    pub symbol: String,
    pub decimals: u8,
    pub usd_price: Option<f64>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct TokenConfig {
    #[serde(rename = "type")]
    pub token_type: String,
    pub symbol: String,
    pub decimals: u8,
    pub address: Option<String>,
    pub usd_price: Option<f64>,
}

/// Whether a config can serve a checkout for the requested `(chain, token)` —
/// the routing predicate behind [`CryptoPaymentService::supports`]. With no chain
/// it's supported iff some chain is enabled (we'd pick a default); a named chain
/// must be enabled, and a named token must be its native symbol or a configured
/// token. Pure over the config so it's unit-testable without the live service.
fn config_supports(config: &CryptoGatewayConfig, chain: Option<&str>, token: Option<&str>) -> bool {
    let chain_cfg = match chain.map(str::trim).filter(|c| !c.is_empty()) {
        Some(key) => match config.chains.get(key) {
            Some(c) if c.enabled => c,
            _ => return false,
        },
        None => match config.chains.values().find(|c| c.enabled) {
            Some(c) => c,
            None => return false,
        },
    };
    match token.map(str::trim).filter(|t| !t.is_empty()) {
        None => true,
        Some(tok) => {
            tok.eq_ignore_ascii_case(&chain_cfg.native_token.symbol)
                || chain_cfg
                    .tokens
                    .iter()
                    .any(|(k, v)| k.eq_ignore_ascii_case(tok) || v.symbol.eq_ignore_ascii_case(tok))
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CryptoInvoiceResponse {
    pub invoice_id: String,
    pub chain: String,
    pub chain_id: u64,
    pub token_symbol: String,
    pub token_address: Option<String>,
    pub recipient: String,
    pub amount: String,
    pub amount_display: String,
    pub decimals: u8,
    pub min_confirmations: u64,
    pub expires_at: DateTime<Utc>,
    pub url: String,
    pub payment_uri: String,
    pub qr_payload: String,
    pub status_url: String,
}

#[derive(Debug, Serialize)]
pub struct CryptoStatusResponse {
    pub invoice_id: String,
    pub status: String,
    pub reason: Option<String>,
    pub confirmations: Option<u64>,
    pub tx_hash: Option<String>,
    pub amount_expected: String,
    pub amount_minimum: String,
    pub recipient: String,
    pub chain_id: u64,
    pub token_symbol: String,
    pub token_address: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SubmitTxRequest {
    pub invoice_id: String,
    pub tx_hash: String,
}

#[derive(Debug, Deserialize)]
pub struct CryptoStatusQuery {
    pub tx_hash: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CryptoErrorResponse {
    pub error: String,
}

#[derive(Debug)]
pub struct CryptoGatewayError {
    status: StatusCode,
    message: String,
}

impl CryptoGatewayError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: message.into(),
        }
    }

    pub fn service_unavailable(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: message.into(),
        }
    }
}

impl IntoResponse for CryptoGatewayError {
    fn into_response(self) -> axum::response::Response {
        let body = Json(CryptoErrorResponse {
            error: self.message,
        });
        (self.status, body).into_response()
    }
}

impl std::fmt::Display for CryptoGatewayError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

// No `Debug` derive: this holds Arc<RwLock<Option<Arc<AuthService>>>> /
// BotUserSyncService for tier provisioning, neither of which implements Debug,
// and the service is never debug-printed. Clone is kept (used to spawn workers).
#[derive(Clone)]
pub struct CryptoPaymentService {
    config: Arc<CryptoGatewayConfig>,
    client: Client,
    intents: Arc<RwLock<HashMap<Uuid, PaymentIntent>>>,
    used_tx_hashes: Arc<RwLock<HashMap<String, Uuid>>>,
    state_path: Arc<String>,
    scan_cursors: Arc<RwLock<HashMap<String, ScanCursor>>>,
    store: Arc<CryptoPaymentStore>,
    business_metrics: Arc<RwLock<Option<Arc<crate::business_metrics::BusinessMetricsService>>>>,
    // Tier provisioning on confirmed crypto payment. Without these, a confirmed
    // crypto invoice records revenue but never grants the customer their tier
    // (money collected, nothing delivered). Wired at startup via
    // set_tier_granters(); mirror of the Stripe webhook's grant.
    auth_service: Arc<RwLock<Option<Arc<AuthService>>>>,
    bot_user_sync: Arc<RwLock<Option<Arc<crate::bot_user_sync::BotUserSyncService>>>>,
    // Full downstream-services bundle, used to drive the shared
    // `apply_billing_event` engine when a crypto payment confirms — so crypto
    // grants run through the exact same path (tier + bot sync + email +
    // notification + metrics) as every other gateway. Wired at startup via
    // set_billing_services().
    billing_services: Arc<RwLock<Option<Arc<crate::billing_provider::BillingServicesOwned>>>>,
}

/// Map a tier key (e.g. "basic", "pro") to its numeric tier. Period-independent
/// and kept in sync with `stripe_payment::get_tier_price`'s tier numbers so the
/// crypto and Stripe paths grant identical tiers.
fn tier_number_from_key(tier: &str) -> i32 {
    match tier.trim().to_ascii_lowercase().as_str() {
        "free" | "starter" => 0,
        "basic" => 1,
        "pro" => 2,
        "advanced" => 3,
        "vip" => 4,
        "fund" => 5,
        "enterprise" => 6,
        _ => 0,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PaymentIntent {
    id: Uuid,
    chain: String,
    chain_id: u64,
    token_symbol: String,
    token_address: Option<String>,
    recipient: String,
    #[serde(default)]
    amount_cents: i64,
    amount_expected: u128,
    amount_minimum: u128,
    decimals: u8,
    min_confirmations: u64,
    expires_at: DateTime<Utc>,
    status: PaymentStatus,
    tx_hash: Option<String>,
    #[serde(default = "utc_now")]
    created_at: DateTime<Utc>,
    #[serde(default)]
    created_block: Option<u64>,
    #[serde(default)]
    created_slot: Option<u64>,
    #[serde(default)]
    confirmed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    user_id: Option<Uuid>,
    #[serde(default)]
    user_email: Option<String>,
    #[serde(default)]
    user_username: Option<String>,
    #[serde(default)]
    reseller_id: Option<String>,
    #[serde(default)]
    reseller_link_id: Option<String>,
    #[serde(default)]
    reseller_price_cents: Option<i64>,
    #[serde(default)]
    tier_name: Option<String>,
    #[serde(default)]
    billing_period: Option<String>,
    #[serde(default)]
    coupon_code: Option<String>,
    #[serde(default)]
    coupon_redeemed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
enum PaymentStatus {
    AwaitingPayment,
    TxSubmitted,
    Confirming { confirmations: u64 },
    Confirmed,
    Failed { reason: String },
    Expired,
}

impl CryptoPaymentService {
    pub async fn new_from_env() -> Result<Self, CryptoGatewayError> {
        let path = std::env::var("CRYPTO_GATEWAY_CONFIG_PATH").unwrap_or_else(|_| {
            format!("{}/config/crypto_gateway.yml", env!("CARGO_MANIFEST_DIR"))
        });

        let raw = std::fs::read_to_string(&path).map_err(|e| {
            CryptoGatewayError::internal(format!("Failed to read crypto config: {e}"))
        })?;
        let config: CryptoGatewayConfig = serde_yaml::from_str(&raw)
            .map_err(|e| CryptoGatewayError::internal(format!("Invalid crypto config: {e}")))?;

        let state_path = std::env::var("CRYPTO_GATEWAY_STATE_PATH").unwrap_or_else(|_| {
            format!(
                "{}/config/crypto_gateway_state.json",
                env!("CARGO_MANIFEST_DIR")
            )
        });

        let (intents, used_tx_hashes, scan_cursors) = load_state(&state_path)?;
        let store = Arc::new(CryptoPaymentStore::new_from_env().await.map_err(|e| {
            CryptoGatewayError::internal(format!("Failed to init crypto payment store: {e}"))
        })?);

        Ok(Self {
            config: Arc::new(config),
            client: Client::new(),
            intents: Arc::new(RwLock::new(intents)),
            used_tx_hashes: Arc::new(RwLock::new(used_tx_hashes)),
            state_path: Arc::new(state_path),
            scan_cursors: Arc::new(RwLock::new(scan_cursors)),
            store,
            business_metrics: Arc::new(RwLock::new(None)),
            auth_service: Arc::new(RwLock::new(None)),
            bot_user_sync: Arc::new(RwLock::new(None)),
            billing_services: Arc::new(RwLock::new(None)),
        })
    }

    pub async fn set_business_metrics(
        &self,
        service: Arc<crate::business_metrics::BusinessMetricsService>,
    ) {
        let mut guard = self.business_metrics.write().await;
        *guard = Some(service);
    }

    /// Wire the services used to grant a customer's tier when a crypto payment
    /// confirms. Call once at startup, alongside set_business_metrics.
    pub async fn set_tier_granters(
        &self,
        auth_service: Arc<AuthService>,
        bot_user_sync: Option<Arc<crate::bot_user_sync::BotUserSyncService>>,
    ) {
        *self.auth_service.write().await = Some(auth_service);
        *self.bot_user_sync.write().await = bot_user_sync;
    }

    /// Wire the full services bundle so confirmed crypto payments grant tiers
    /// through the shared `apply_billing_event` engine (same path as every other
    /// gateway). Call once at startup.
    pub async fn set_billing_services(
        &self,
        services: Arc<crate::billing_provider::BillingServicesOwned>,
    ) {
        *self.billing_services.write().await = Some(services);
    }

    pub async fn create_intent(
        &self,
        amount_cents: i64,
        chain: Option<&str>,
        token: Option<&str>,
        base_url: &str,
        amount_override_atomic: Option<&str>,
        identity: Option<&crate::auth::UserIdentity>,
        _user_id: Option<&str>,
        user_email: Option<&str>,
        user_username: Option<&str>,
        reseller_id: Option<String>,
        reseller_link_id: Option<String>,
        reseller_price_cents: Option<i64>,
        tier_name: Option<String>,
        billing_period: Option<String>,
        coupon_code: Option<String>,
    ) -> Result<CryptoInvoiceResponse, CryptoGatewayError> {
        if amount_cents <= 0 {
            return Err(CryptoGatewayError::bad_request("Invalid amount"));
        }

        let (chain_key, chain_config) = self.pick_chain(chain)?;
        let (token_symbol, token_address, decimals, usd_price) =
            self.pick_token(chain_config, token)?;

        let recipient = normalize_recipient(chain_config, &chain_config.recipient)
            .ok_or_else(|| CryptoGatewayError::bad_request("Invalid recipient address"))?;

        let amount_expected = if let Some(raw) = amount_override_atomic {
            parse_amount_override(raw)?
        } else {
            let price = usd_price
                .or_else(|| fallback_stablecoin_price(&token_symbol))
                .ok_or_else(|| CryptoGatewayError::bad_request("usd_price missing for token"))?;
            if price <= 0.0 {
                return Err(CryptoGatewayError::bad_request(
                    "usd_price missing for token",
                ));
            }
            usd_cents_to_token_units(amount_cents, price, decimals)?
        };
        let tolerance = (amount_expected as u128)
            .saturating_mul(self.config.defaults.amount_tolerance_bps as u128)
            / 10_000u128;
        let amount_minimum = amount_expected.saturating_sub(tolerance);

        let now = Utc::now();
        let expires_at =
            now + Duration::seconds(self.config.defaults.payment_expiry_seconds as i64);
        let min_confirmations = chain_config
            .confirmations
            .unwrap_or(self.config.defaults.confirmations);

        let chain_id = chain_config.chain_id.unwrap_or(0);
        let created_at = Utc::now();
        let (created_block, created_slot) =
            if chain_config.chain_type.eq_ignore_ascii_case("solana") {
                let slot: u64 = self
                    .rpc_call_with_fallback::<u64>(&chain_config.rpc.http, "getSlot", vec![])
                    .await
                    .map_err(|e| CryptoGatewayError::internal(e.message))?;
                (None, Some(slot))
            } else if chain_config.chain_type.eq_ignore_ascii_case("bitcoin") {
                let tip = esplora_get_height(&self.client, &chain_config.rpc.http)
                    .await
                    .map_err(CryptoGatewayError::internal)?;
                (Some(tip), None)
            } else {
                let block_hex: String = self
                    .rpc_call_with_fallback(&chain_config.rpc.http, "eth_blockNumber", vec![])
                    .await
                    .map_err(|e| CryptoGatewayError::internal(e.message))?;
                let block =
                    parse_hex_u64(&block_hex).map_err(|e| CryptoGatewayError::internal(e))?;
                (Some(block), None)
            };

        let user_id = identity.map(|i| i.user_id);
        let user_email = identity.map(|i| i.email.clone());
        let user_username = identity.map(|i| i.username.clone());

        let intent = PaymentIntent {
            id: Uuid::new_v4(),
            chain: chain_key,
            chain_id,
            token_symbol: token_symbol.clone(),
            token_address: token_address.clone(),
            recipient: recipient.clone(),
            amount_cents,
            amount_expected,
            amount_minimum,
            decimals,
            min_confirmations,
            expires_at,
            status: PaymentStatus::AwaitingPayment,
            tx_hash: None,
            created_at,
            created_block,
            created_slot,
            confirmed_at: None,
            user_id,
            user_email,
            user_username,
            reseller_id,
            reseller_link_id,
            reseller_price_cents,
            tier_name,
            billing_period,
            coupon_code,
            coupon_redeemed: false,
        };

        let invoice_id = intent.id.to_string();
        let payment_uri = build_payment_uri(&intent, chain_config);
        let status_url = format!(
            "{}/api/payment/crypto/status/{}",
            base_url.trim_end_matches('/'),
            invoice_id
        );

        self.intents.write().await.insert(intent.id, intent.clone());
        self.persist_state().await?;
        self.store.upsert_payment(&intent).await?;

        Ok(CryptoInvoiceResponse {
            invoice_id,
            chain: intent.chain.clone(),
            chain_id: intent.chain_id,
            token_symbol,
            token_address,
            recipient,
            amount: intent.amount_expected.to_string(),
            amount_display: format_units(intent.amount_expected, intent.decimals),
            decimals: intent.decimals,
            min_confirmations,
            expires_at,
            url: payment_uri.clone(),
            payment_uri: payment_uri.clone(),
            qr_payload: payment_uri,
            status_url,
        })
    }

    pub async fn submit_tx_hash(
        &self,
        invoice_id: &str,
        tx_hash: &str,
    ) -> Result<CryptoStatusResponse, CryptoGatewayError> {
        let intent_id = parse_uuid(invoice_id)?;

        let chain_config = {
            let intents = self.intents.read().await;
            let intent = intents
                .get(&intent_id)
                .ok_or_else(|| CryptoGatewayError::not_found("Invoice not found"))?;
            self.config
                .chains
                .get(&intent.chain)
                .ok_or_else(|| CryptoGatewayError::bad_request("Unknown chain"))?
                .clone()
        };
        let tx_hash_normalized = normalize_tx_hash(&chain_config.chain_type, tx_hash)?;

        {
            let used = self.used_tx_hashes.read().await;
            if let Some(existing) = used.get(&tx_hash_normalized) {
                if *existing != intent_id {
                    return Err(CryptoGatewayError::bad_request(
                        "Transaction hash already used by another payment",
                    ));
                }
            }
        }

        let mut intents = self.intents.write().await;
        let intent = intents
            .get_mut(&intent_id)
            .ok_or_else(|| CryptoGatewayError::not_found("Invoice not found"))?;

        intent.tx_hash = Some(tx_hash_normalized.clone());
        intent.status = PaymentStatus::TxSubmitted;

        self.used_tx_hashes
            .write()
            .await
            .insert(tx_hash_normalized, intent_id);

        drop(intents);
        self.persist_state().await?;

        self.check_intent_status(intent_id).await
    }

    async fn ensure_invoice_owner(
        &self,
        invoice_id: &str,
        identity: &UserIdentity,
    ) -> Result<(), CryptoGatewayError> {
        let intent_id = parse_uuid(invoice_id)?;
        let intents = self.intents.read().await;
        let intent = intents
            .get(&intent_id)
            .ok_or_else(|| CryptoGatewayError::not_found("Invoice not found"))?;

        match intent.user_id {
            Some(owner_id) if owner_id == identity.user_id => Ok(()),
            _ => Err(CryptoGatewayError::not_found("Invoice not found")),
        }
    }

    pub async fn get_status(
        &self,
        invoice_id: &str,
        tx_hash: Option<&str>,
    ) -> Result<CryptoStatusResponse, CryptoGatewayError> {
        let intent_id = parse_uuid(invoice_id)?;

        if let Some(tx_hash) = tx_hash {
            self.submit_tx_hash(invoice_id, tx_hash).await?;
        }

        self.check_intent_status(intent_id).await
    }

    pub async fn run_confirmation_worker(self: Arc<Self>) {
        self.reconcile_pending().await;
        let interval_seconds = self.config.defaults.auto_detect_interval_seconds.max(1);
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(interval_seconds));
        loop {
            interval.tick().await;
            let ids: Vec<Uuid> = {
                let intents = self.intents.read().await;
                intents
                    .iter()
                    .filter(|(_, intent)| {
                        matches!(
                            intent.status,
                            PaymentStatus::TxSubmitted | PaymentStatus::Confirming { .. }
                        )
                    })
                    .map(|(id, _)| *id)
                    .collect()
            };

            for id in ids {
                let _ = self.check_intent_status(id).await;
            }
            if self.config.defaults.auto_detect_enabled {
                let _ = self.auto_detect_pending().await;
            }
        }
    }

    /// Periodically downgrade users whose one-time crypto tier has lapsed.
    /// One-time crypto payments don't auto-renew like Stripe/Paddle, so without
    /// this a single payment would grant a paid tier forever. Mirrors each
    /// downgrade to the bot service so entitlements stay in sync.
    pub async fn run_tier_expiry_worker(self: Arc<Self>) {
        // Hourly is ample: expiry is day-granular, so sub-hour precision buys
        // nothing and just adds load.
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            interval.tick().await;
            let auth = { self.auth_service.read().await.clone() };
            let Some(auth) = auth else {
                tracing::warn!("crypto tier expiry: auth service not wired; skipping sweep");
                continue;
            };
            let downgraded = match auth.expire_stale_crypto_tiers().await {
                Ok(rows) => rows,
                Err(err) => {
                    tracing::error!("crypto tier expiry: sweep failed: {err}");
                    continue;
                }
            };

            // Release any BloFin promo month that was banked because the user
            // still had a plan running when they redeemed. This runs after the
            // sweep, and unconditionally — a user can also reach tier 0 via a
            // cancellation webhook or dunning, which never touch the sweep. All
            // those paths converge on tier 0, so this one pass covers them all.
            let released = match auth.apply_pending_blofin_credits().await {
                Ok(rows) => rows,
                Err(err) => {
                    tracing::error!("blofin promo: credit release failed: {err}");
                    Vec::new()
                }
            };

            if downgraded.is_empty() && released.is_empty() {
                continue;
            }
            let sync = { self.bot_user_sync.read().await.clone() };
            if let Some(sync) = sync {
                // Order matters: a user swept to free in this same tick and then
                // granted their banked month must end up at Pro on the bot, not
                // free. Mirroring downgrades first and releases second leaves the
                // later (correct) value in place.
                for (email, _prev_tier) in &downgraded {
                    if let Err(err) = sync.set_subscription_tier_by_email(email, 0).await {
                        tracing::error!(
                            "crypto tier expiry: bot tier sync failed for {} (downgraded to free, bot mirror out of sync): {}",
                            email,
                            err
                        );
                    }
                }
                for (email, tier) in &released {
                    if let Err(err) = sync.set_subscription_tier_by_email(email, *tier).await {
                        tracing::error!(
                            "blofin promo: bot tier sync failed for {} (granted tier {} locally, bot mirror out of sync): {}",
                            email,
                            tier,
                            err
                        );
                    }
                }
            }
        }
    }

    /// Periodically downgrade Stripe subscriptions whose dunning grace window
    /// has elapsed without the payment recovering. Reuses this service's auth +
    /// bot-sync handles (it's the one place wired with both). Mirrors each
    /// downgrade to the bot service.
    pub async fn run_dunning_worker(self: Arc<Self>) {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            interval.tick().await;
            let auth = { self.auth_service.read().await.clone() };
            let Some(auth) = auth else {
                tracing::warn!("dunning: auth service not wired; skipping sweep");
                continue;
            };
            let downgraded = match auth.expire_past_due_subscriptions().await {
                Ok(rows) => rows,
                Err(err) => {
                    tracing::error!("dunning: sweep failed: {err}");
                    continue;
                }
            };
            if downgraded.is_empty() {
                continue;
            }
            let sync = { self.bot_user_sync.read().await.clone() };
            if let Some(sync) = sync {
                for (email, _prev_tier) in &downgraded {
                    if let Err(err) = sync.set_subscription_tier_by_email(email, 0).await {
                        tracing::error!(
                            "dunning: bot tier sync failed for {} (downgraded to free, bot mirror out of sync): {}",
                            email,
                            err
                        );
                    }
                }
            }
        }
    }

    async fn reconcile_pending(&self) {
        let ids: Vec<Uuid> = {
            let intents = self.intents.read().await;
            intents
                .iter()
                .filter(|(_, intent)| {
                    matches!(
                        intent.status,
                        PaymentStatus::TxSubmitted | PaymentStatus::Confirming { .. }
                    )
                })
                .map(|(id, _)| *id)
                .collect()
        };
        for id in ids {
            let _ = self.check_intent_status(id).await;
        }
    }

    async fn check_intent_status(
        &self,
        intent_id: Uuid,
    ) -> Result<CryptoStatusResponse, CryptoGatewayError> {
        let mut intents = self.intents.write().await;
        let intent = intents
            .get_mut(&intent_id)
            .ok_or_else(|| CryptoGatewayError::not_found("Invoice not found"))?;
        let previous_status = intent.status.clone();

        if Utc::now() > intent.expires_at {
            if !matches!(intent.status, PaymentStatus::Confirmed) {
                intent.status = PaymentStatus::Expired;
                let response = status_response(intent);
                drop(intents);
                self.persist_state().await?;
                return Ok(response);
            }
        }

        if let Some(tx_hash) = intent.tx_hash.clone() {
            if let Err(reason) = self.verify_transaction(intent, &tx_hash).await {
                intent.status = PaymentStatus::Failed { reason };
            }
        }

        if matches!(intent.status, PaymentStatus::Confirmed) && intent.confirmed_at.is_none() {
            intent.confirmed_at = Some(Utc::now());
        }

        let response = status_response(intent);
        let status_changed = intent.status != previous_status;
        let updated_intent = if status_changed {
            Some(intent.clone())
        } else {
            None
        };
        drop(intents);
        if status_changed {
            self.persist_state().await?;
            let intents = self.intents.read().await;
            if let Some(intent) = intents.get(&intent_id) {
                self.store.upsert_payment(intent).await?;
            }
        }
        if let Some(intent) = updated_intent {
            if matches!(intent.status, PaymentStatus::Confirmed) {
                let metrics_service = { self.business_metrics.read().await.clone() };
                if let Some(metrics_service) = metrics_service {
                    let event_id = format!("crypto_confirmed:{}", intent.id);
                    let month = intent
                        .confirmed_at
                        .as_ref()
                        .map(month_from_datetime)
                        .unwrap_or_else(current_month);
                    let amount_dollars = intent.amount_cents as f64 / 100.0;
                    let mut delta = crate::business_metrics::MetricsDelta::default();
                    // Revenue (USD) is tracked here; subscription COUNTS and
                    // tier_purchases are owned by apply_billing_event below (so
                    // they're recorded identically to every other gateway and not
                    // double-counted).
                    delta.revenue_gross = amount_dollars;
                    delta.revenue_net = amount_dollars;
                    let billing_period = intent
                        .billing_period
                        .clone()
                        .unwrap_or_else(|| "monthly".to_string());
                    let monthly_amount =
                        if billing_period == "annual" || billing_period == "annual_installments" {
                            amount_dollars / 12.0
                        } else {
                            amount_dollars
                        };
                    delta.mrr = monthly_amount;
                    delta.arr = monthly_amount * 12.0;
                    let _ = metrics_service.apply_delta(&event_id, &month, delta).await;
                }

                // Grant the purchased tier through the SHARED apply_billing_event
                // engine — the same path every other gateway uses (tier + bot
                // sync + confirmation email + notification + subscription-count
                // metrics), tagged source "crypto" (an expiring source, so a
                // one-off payment lapses via the expiry sweep). Runs once on the
                // confirmed transition (the intents write-lock serializes the
                // poll-vs-worker race); the grant itself is idempotent.
                let email = intent
                    .user_email
                    .as_deref()
                    .map(str::trim)
                    .filter(|e| !e.is_empty());
                let tier_key = intent
                    .tier_name
                    .as_deref()
                    .map(str::trim)
                    .filter(|t| !t.is_empty());
                match (email, tier_key) {
                    (Some(email), Some(tier_key)) => {
                        let tier = tier_number_from_key(tier_key);
                        let billing_period = intent
                            .billing_period
                            .clone()
                            .unwrap_or_else(|| "monthly".to_string());
                        let services = { self.billing_services.read().await.clone() };
                        match services {
                            Some(services) => {
                                // Amounts are zeroed here: crypto's USD revenue
                                // (revenue_gross/net/mrr/arr) is recorded in the
                                // metrics block above, so the event only adds the
                                // subscription counts + tier_purchases.
                                let event = crate::billing_provider::ParsedWebhookEvent {
                                    id: format!("crypto:confirmed:{}", intent.id),
                                    month: intent
                                        .confirmed_at
                                        .as_ref()
                                        .map(month_from_datetime)
                                        .unwrap_or_else(current_month),
                                    kind: crate::billing_provider::BillingEvent::SubscriptionActivated(
                                        crate::billing_provider::ActivationData {
                                            email: Some(email.to_string()),
                                            tier_number: tier,
                                            tier_name: tier_key.to_string(),
                                            tier_label: tier_key.to_string(),
                                            billing_period,
                                            amount_total_cents: None,
                                            coupon_code: None,
                                            coupon_percent: None,
                                            monthly_amount: 0.0,
                                            reseller_id: None,
                                            reseller_link_id: None,
                                            subscription_ref: Some(intent.id.to_string()),
                                        },
                                    ),
                                };
                                match crate::billing_provider::apply_billing_event(
                                    &event,
                                    &services.borrow(),
                                    "crypto",
                                )
                                .await
                                {
                                    Ok(()) => tracing::info!(
                                        "crypto: granted tier {} ({}) to {} (invoice {})",
                                        tier,
                                        tier_key,
                                        email,
                                        intent.id
                                    ),
                                    Err(status) => tracing::error!(
                                        "crypto: tier provisioning FAILED for {} (invoice {}, paid, NOT upgraded): {:?}",
                                        email,
                                        intent.id,
                                        status
                                    ),
                                }
                            }
                            None => tracing::error!(
                                "crypto: billing services not wired; invoice {} confirmed but tier NOT granted",
                                intent.id
                            ),
                        }
                    }
                    _ => tracing::warn!(
                        "crypto: confirmed invoice {} missing user_email/tier_name; no tier granted",
                        intent.id
                    ),
                }
            }
        }
        Ok(response)
    }

    async fn verify_transaction(
        &self,
        intent: &mut PaymentIntent,
        tx_hash: &str,
    ) -> Result<(), String> {
        let chain_config = self
            .config
            .chains
            .get(&intent.chain)
            .ok_or_else(|| "Chain config missing".to_string())?;
        let rpc_urls = &chain_config.rpc.http;
        if rpc_urls.is_empty() {
            return Err("No RPC endpoints configured".to_string());
        }

        let strict_balance_check = self.config.defaults.strict_balance_check;
        if chain_config.chain_type.eq_ignore_ascii_case("solana") {
            return verify_solana_transaction(
                rpc_urls,
                chain_config,
                intent,
                tx_hash,
                strict_balance_check,
            )
            .await;
        }
        if chain_config.chain_type.eq_ignore_ascii_case("bitcoin") {
            return verify_bitcoin_transaction(&self.client, rpc_urls, intent, tx_hash).await;
        }

        let tx: Option<RpcTransaction> = self
            .rpc_call_with_fallback(
                rpc_urls,
                "eth_getTransactionByHash",
                vec![serde_json::Value::String(tx_hash.to_string())],
            )
            .await
            .map_err(|e| e.to_string())?;

        let tx = tx.ok_or_else(|| "Transaction not found".to_string())?;

        let receipt: Option<RpcReceipt> = self
            .rpc_call_with_fallback(
                rpc_urls,
                "eth_getTransactionReceipt",
                vec![serde_json::Value::String(tx_hash.to_string())],
            )
            .await
            .map_err(|e| e.to_string())?;

        let from = normalize_address(tx.from.as_deref().unwrap_or_default())
            .ok_or_else(|| "Missing sender".to_string())?;

        let to_normalized = tx.to.as_deref().and_then(normalize_address);

        let receipt = match receipt {
            Some(r) => r,
            None => {
                intent.status = PaymentStatus::TxSubmitted;
                let estimated_gas =
                    estimate_gas(rpc_urls, &tx, &from, to_normalized.as_deref()).await?;
                let latest_balance = get_balance(rpc_urls, &from, "latest").await?;
                let tx_value = tx
                    .value
                    .as_deref()
                    .and_then(|hex| parse_hex_u128(hex).ok())
                    .unwrap_or(0);
                let gas_price = tx_gas_price(&tx).unwrap_or(0);
                let total_cost = tx_value.saturating_add(estimated_gas.saturating_mul(gas_price));
                if latest_balance < total_cost {
                    return Err("Insufficient balance for transfer + gas".to_string());
                }
                if let Some(token_address) = intent.token_address.as_deref() {
                    let token_address = normalize_address(token_address)
                        .ok_or_else(|| "Invalid token address".to_string())?;
                    let sender_token_balance =
                        erc20_balance_of(rpc_urls, &token_address, &from, "latest").await?;
                    if sender_token_balance < intent.amount_minimum {
                        return Err("Insufficient token balance for transfer".to_string());
                    }
                }
                return Ok(());
            }
        };

        if receipt
            .status
            .as_deref()
            .and_then(|hex| parse_hex_u64(hex).ok())
            != Some(1)
        {
            return Err("Transaction reverted".to_string());
        }

        let tx_chain_id = tx
            .chain_id
            .as_deref()
            .and_then(|hex| parse_hex_u64(hex).ok());
        if tx_chain_id != Some(intent.chain_id) {
            return Err("Wrong chain".to_string());
        }

        if intent.token_address.is_none() {
            let to = to_normalized.ok_or_else(|| "Missing recipient".to_string())?;
            if to != intent.recipient {
                return Err("Recipient mismatch".to_string());
            }
            let amount = tx
                .value
                .as_deref()
                .and_then(|hex| parse_hex_u128(hex).ok())
                .ok_or_else(|| "Missing value".to_string())?;
            if amount < intent.amount_minimum {
                return Err("Amount too low".to_string());
            }

            let receipt_block = receipt
                .block_number
                .as_deref()
                .and_then(|hex| parse_hex_u64(hex).ok())
                .ok_or_else(|| "Missing receipt block number".to_string())?;
            let prev_block = receipt_block.saturating_sub(1);
            let before =
                get_balance(rpc_urls, &intent.recipient, &format!("0x{:x}", prev_block)).await?;
            let after = get_balance(
                rpc_urls,
                &intent.recipient,
                &format!("0x{:x}", receipt_block),
            )
            .await?;
            let delta = after.saturating_sub(before);
            if delta < intent.amount_minimum && strict_balance_check {
                return Err("Recipient balance did not increase enough".to_string());
            }
        } else {
            let token_address = normalize_address(intent.token_address.as_ref().unwrap())
                .ok_or_else(|| "Invalid token address".to_string())?;
            let matching = receipt.logs.iter().any(|log| {
                let log_address = normalize_address(&log.address).unwrap_or_default();
                if log_address != token_address {
                    return false;
                }
                if log.topics.is_empty() || log.topics[0].to_lowercase() != ERC20_TRANSFER_TOPIC {
                    return false;
                }
                if log.topics.len() < 3 {
                    return false;
                }
                let to = topic_to_address(&log.topics[2]);
                if to != intent.recipient {
                    return false;
                }
                let value = parse_hex_u128(&log.data).unwrap_or(0);
                value >= intent.amount_minimum
            });
            if !matching {
                return Err("Transfer event not found".to_string());
            }

            let receipt_block = receipt
                .block_number
                .as_deref()
                .and_then(|hex| parse_hex_u64(hex).ok())
                .ok_or_else(|| "Missing receipt block number".to_string())?;
            let prev_block = receipt_block.saturating_sub(1);
            let before = erc20_balance_of(
                rpc_urls,
                &token_address,
                &intent.recipient,
                &format!("0x{:x}", prev_block),
            )
            .await?;
            let after = erc20_balance_of(
                rpc_urls,
                &token_address,
                &intent.recipient,
                &format!("0x{:x}", receipt_block),
            )
            .await?;
            let delta = after.saturating_sub(before);
            if delta < intent.amount_minimum && strict_balance_check {
                return Err("Recipient token balance did not increase enough".to_string());
            }
        }

        let current_block: u64 = self
            .rpc_call_with_fallback::<String>(rpc_urls, "eth_blockNumber", vec![])
            .await
            .map_err(|e| e.to_string())
            .and_then(|hex| parse_hex_u64(&hex).map_err(|e| e.to_string()))?;

        let receipt_block = receipt
            .block_number
            .as_deref()
            .and_then(|hex| parse_hex_u64(hex).ok())
            .ok_or_else(|| "Missing receipt block number".to_string())?;
        let confirmations = current_block.saturating_sub(receipt_block) + 1;

        if confirmations < intent.min_confirmations {
            intent.status = PaymentStatus::Confirming { confirmations };
        } else {
            intent.status = PaymentStatus::Confirmed;
        }

        Ok(())
    }

    async fn rpc_call_with_fallback<T: for<'de> Deserialize<'de>>(
        &self,
        urls: &[String],
        method: &str,
        params: Vec<serde_json::Value>,
    ) -> Result<T, CryptoGatewayError> {
        let mut last_err = None;
        for url in urls {
            let body = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": method,
                "params": params,
            });

            let resp = self.client.post(url).json(&body).send().await;
            match resp {
                Ok(resp) => {
                    let status = resp.status();
                    let payload: RpcResponse<T> = resp.json().await.map_err(|e| {
                        CryptoGatewayError::internal(format!("Invalid RPC response: {e}"))
                    })?;
                    if let Some(error) = payload.error {
                        last_err = Some(CryptoGatewayError::internal(format!(
                            "RPC error: {}",
                            error.message
                        )));
                        continue;
                    }
                    if !status.is_success() {
                        last_err = Some(CryptoGatewayError::internal(format!(
                            "RPC HTTP error: {}",
                            status
                        )));
                        continue;
                    }
                    return Ok(payload.result);
                }
                Err(e) => {
                    last_err = Some(CryptoGatewayError::internal(format!(
                        "RPC call failed: {e}"
                    )));
                }
            }
        }

        Err(last_err.unwrap_or_else(|| CryptoGatewayError::internal("RPC call failed")))
    }

    /// Whether this self-hosted on-chain gateway can serve a checkout for the
    /// requested `(chain, token)`. Used by the checkout handler to decide between
    /// this rail and the NOWPayments crypto fallback (coins we don't run go to
    /// NOWPayments). Mirrors [`pick_chain`]/[`pick_token`] but returns a bool
    /// instead of erroring. With no chain specified it's supported iff some chain
    /// is enabled (we'd pick a default); a named chain must be enabled, and a
    /// named token must exist (native symbol or a configured token) on it.
    pub fn supports(&self, chain: Option<&str>, token: Option<&str>) -> bool {
        config_supports(&self.config, chain, token)
    }

    fn pick_chain(
        &self,
        chain: Option<&str>,
    ) -> Result<(String, &ChainConfig), CryptoGatewayError> {
        let chain_key = chain.unwrap_or_default().trim();
        if !chain_key.is_empty() {
            let config = self
                .config
                .chains
                .get(chain_key)
                .ok_or_else(|| CryptoGatewayError::bad_request("Unknown chain"))?;
            if !config.enabled {
                return Err(CryptoGatewayError::bad_request("Chain disabled"));
            }
            return Ok((chain_key.to_string(), config));
        }

        self.config
            .chains
            .iter()
            .find(|(_, c)| c.enabled)
            .map(|(k, v)| (k.clone(), v))
            .ok_or_else(|| CryptoGatewayError::bad_request("No enabled chain available"))
    }

    fn pick_token(
        &self,
        chain_config: &ChainConfig,
        token: Option<&str>,
    ) -> Result<(String, Option<String>, u8, Option<f64>), CryptoGatewayError> {
        let token_key = token.unwrap_or_default().trim();
        if !token_key.is_empty() {
            if token_key.eq_ignore_ascii_case(&chain_config.native_token.symbol) {
                return Ok((
                    chain_config.native_token.symbol.clone(),
                    None,
                    chain_config.native_token.decimals,
                    chain_config.native_token.usd_price,
                ));
            }
            if let Some((_, token_cfg)) = chain_config.tokens.iter().find(|(k, v)| {
                k.eq_ignore_ascii_case(token_key) || v.symbol.eq_ignore_ascii_case(token_key)
            }) {
                let address = token_cfg
                    .address
                    .clone()
                    .ok_or_else(|| CryptoGatewayError::bad_request("Token address missing"))?;
                return Ok((
                    token_cfg.symbol.clone(),
                    Some(address),
                    token_cfg.decimals,
                    token_cfg.usd_price,
                ));
            }
            return Err(CryptoGatewayError::bad_request("Unknown token"));
        }

        let fallback = chain_config
            .tokens
            .values()
            .next()
            .ok_or_else(|| CryptoGatewayError::bad_request("No tokens configured for chain"))?;

        let address = fallback
            .address
            .clone()
            .ok_or_else(|| CryptoGatewayError::bad_request("Token address missing"))?;

        Ok((
            fallback.symbol.clone(),
            Some(address),
            fallback.decimals,
            fallback.usd_price,
        ))
    }

    pub async fn get_reseller_metadata(&self, invoice_id: &str) -> Option<ResellerMetadata> {
        let intent_id = parse_uuid(invoice_id).ok()?;
        let intents = self.intents.read().await;
        let intent = intents.get(&intent_id)?;
        let reseller_id = intent.reseller_id.clone()?;
        Some(ResellerMetadata {
            reseller_id,
            reseller_link_id: intent.reseller_link_id.clone(),
            reseller_price_cents: intent.reseller_price_cents,
            user_email: intent.user_email.clone(),
        })
    }

    pub async fn get_metrics_metadata(&self, invoice_id: &str) -> Option<MetricsMetadata> {
        let intent_id = parse_uuid(invoice_id).ok()?;
        let intents = self.intents.read().await;
        let intent = intents.get(&intent_id)?;
        Some(MetricsMetadata {
            amount_cents: intent.amount_cents,
            confirmed_at: intent.confirmed_at,
            tier_name: intent.tier_name.clone(),
            billing_period: intent.billing_period.clone(),
        })
    }

    /// If a confirmed crypto invoice carried a coupon and it has not yet been
    /// counted, atomically flip `coupon_redeemed=true` and return the code so
    /// the caller can bump the central redemption counter exactly once. The
    /// flag is persisted before returning so a process restart between this
    /// call and the counter bump cannot double-count.
    pub async fn take_unredeemed_coupon(&self, invoice_id: &str) -> Option<String> {
        let intent_id = parse_uuid(invoice_id).ok()?;
        let snapshot = {
            let mut intents = self.intents.write().await;
            let intent = intents.get_mut(&intent_id)?;
            if !matches!(intent.status, PaymentStatus::Confirmed) {
                return None;
            }
            if intent.coupon_redeemed {
                return None;
            }
            let code = intent.coupon_code.clone()?;
            intent.coupon_redeemed = true;
            (intent.clone(), code)
        };
        let (intent, code) = snapshot;
        if let Err(err) = self.persist_state().await {
            tracing::warn!("failed to persist coupon_redeemed flag: {err}");
        }
        if let Err(err) = self.store.upsert_payment(&intent).await {
            tracing::warn!("failed to store coupon_redeemed flag: {err}");
        }
        Some(code)
    }
}

#[derive(Debug, Clone)]
pub struct ResellerMetadata {
    pub reseller_id: String,
    pub reseller_link_id: Option<String>,
    pub reseller_price_cents: Option<i64>,
    pub user_email: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MetricsMetadata {
    pub amount_cents: i64,
    pub confirmed_at: Option<DateTime<Utc>>,
    pub tier_name: Option<String>,
    pub billing_period: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedState {
    intents: Vec<PaymentIntent>,
    used_tx_hashes: HashMap<String, String>,
    #[serde(default)]
    scan_cursors: HashMap<String, ScanCursor>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
struct ScanCursor {
    last_scanned_block: Option<u64>,
    last_scanned_slot: Option<u64>,
}

fn load_state(
    path: &str,
) -> Result<
    (
        HashMap<Uuid, PaymentIntent>,
        HashMap<String, Uuid>,
        HashMap<String, ScanCursor>,
    ),
    CryptoGatewayError,
> {
    let raw = match std::fs::read_to_string(path) {
        Ok(data) => data,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Ok((HashMap::new(), HashMap::new(), HashMap::new()));
        }
        Err(err) => {
            return Err(CryptoGatewayError::internal(format!(
                "Failed to read crypto state: {err}"
            )));
        }
    };

    let parsed: PersistedState = serde_json::from_str(&raw)
        .map_err(|e| CryptoGatewayError::internal(format!("Invalid crypto state: {e}")))?;

    let mut intents_map = HashMap::new();
    let now = Utc::now();
    for mut intent in parsed.intents {
        if intent.expires_at < now && !matches!(intent.status, PaymentStatus::Confirmed) {
            intent.status = PaymentStatus::Expired;
        }
        intents_map.insert(intent.id, intent);
    }

    let mut used_map = HashMap::new();
    for (hash, id) in parsed.used_tx_hashes {
        if let Ok(uuid) = Uuid::parse_str(&id) {
            used_map.insert(hash, uuid);
        }
    }

    Ok((intents_map, used_map, parsed.scan_cursors))
}

impl CryptoPaymentService {
    async fn persist_state(&self) -> Result<(), CryptoGatewayError> {
        let intents = self.intents.read().await;
        let used_tx_hashes = self.used_tx_hashes.read().await;

        let retention_days = self.config.defaults.state_retention_days;
        let cutoff = Utc::now() - Duration::days(retention_days as i64);
        let filtered_intents: Vec<PaymentIntent> = intents
            .values()
            .filter(|intent| {
                if matches!(intent.status, PaymentStatus::Confirmed) {
                    true
                } else if matches!(
                    intent.status,
                    PaymentStatus::Failed { .. } | PaymentStatus::Expired
                ) {
                    intent.expires_at >= cutoff
                } else {
                    true
                }
            })
            .cloned()
            .collect();

        let persisted = PersistedState {
            intents: filtered_intents,
            used_tx_hashes: used_tx_hashes
                .iter()
                .map(|(k, v)| (k.clone(), v.to_string()))
                .collect(),
            scan_cursors: self.scan_cursors.read().await.clone(),
        };

        let payload = serde_json::to_string_pretty(&persisted).map_err(|e| {
            CryptoGatewayError::internal(format!("Failed to serialize crypto state: {e}"))
        })?;

        let tmp_path = format!("{}.tmp", self.state_path);
        tokio::fs::write(&tmp_path, payload).await.map_err(|e| {
            CryptoGatewayError::internal(format!("Failed to write crypto state: {e}"))
        })?;
        tokio::fs::rename(&tmp_path, self.state_path.as_str())
            .await
            .map_err(|e| {
                CryptoGatewayError::internal(format!("Failed to persist crypto state: {e}"))
            })?;

        Ok(())
    }
}

#[derive(Debug)]
struct CryptoPaymentStore {
    pool: PgPool,
}

impl CryptoPaymentStore {
    async fn new_from_env() -> Result<Self, sqlx::Error> {
        dotenvy::dotenv().ok();
        let database_url = crate::shared::postgres::database_url_from_env()
            .map_err(|err| sqlx::Error::Configuration(Box::new(err)))?;
        let pool = crate::shared::postgres::connect(&database_url, 1, 5).await?;
        let _ = crate::shared::postgres::try_enable_pg_stat_statements(&pool).await;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS crypto_payments (
                invoice_id UUID PRIMARY KEY,
                chain TEXT NOT NULL,
                chain_id BIGINT NOT NULL,
                token_symbol TEXT NOT NULL,
                token_address TEXT,
                recipient TEXT NOT NULL,
                amount_cents BIGINT NOT NULL DEFAULT 0,
                amount_expected TEXT NOT NULL,
                amount_minimum TEXT NOT NULL,
                tx_hash TEXT,
                status TEXT NOT NULL,
                created_at TIMESTAMPTZ NOT NULL,
                confirmed_at TIMESTAMPTZ,
                user_id UUID,
                user_email TEXT,
                user_username TEXT,
                reseller_id TEXT,
                reseller_link_id TEXT,
                reseller_price_cents BIGINT,
                tier_name TEXT,
                billing_period TEXT
            )
            "#,
        )
        .execute(&pool)
        .await?;
        sqlx::query(
            "CREATE INDEX IF NOT EXISTS crypto_payments_status_created_idx ON crypto_payments(status, created_at DESC)",
        )
        .execute(&pool)
        .await?;
        sqlx::query(
            "CREATE INDEX IF NOT EXISTS crypto_payments_user_email_idx ON crypto_payments(user_email)",
        )
        .execute(&pool)
        .await?;
        sqlx::query(
            "CREATE UNIQUE INDEX IF NOT EXISTS crypto_payments_tx_hash_unique ON crypto_payments(tx_hash) WHERE tx_hash IS NOT NULL AND tx_hash <> ''",
        )
        .execute(&pool)
        .await?;

        // Forward-compatible additions for older deployments.
        for stmt in [
            "ALTER TABLE crypto_payments ADD COLUMN IF NOT EXISTS coupon_code TEXT",
            "ALTER TABLE crypto_payments ADD COLUMN IF NOT EXISTS coupon_redeemed BOOLEAN NOT NULL DEFAULT FALSE",
        ] {
            sqlx::query(stmt).execute(&pool).await?;
        }

        Ok(Self { pool })
    }

    async fn upsert_payment(&self, intent: &PaymentIntent) -> Result<(), CryptoGatewayError> {
        let status = format!("{:?}", intent.status);
        sqlx::query(
            r#"
            INSERT INTO crypto_payments (
                invoice_id, chain, chain_id, token_symbol, token_address, recipient,
                amount_cents, amount_expected, amount_minimum, tx_hash, status,
                created_at, confirmed_at, user_id, user_email, user_username,
                reseller_id, reseller_link_id, reseller_price_cents, tier_name, billing_period,
                coupon_code, coupon_redeemed
            ) VALUES (
                $1, $2, $3, $4, $5, $6,
                $7, $8, $9, $10, $11,
                $12, $13, $14, $15, $16,
                $17, $18, $19, $20, $21,
                $22, $23
            )
            ON CONFLICT (invoice_id) DO UPDATE
            SET chain = EXCLUDED.chain,
                chain_id = EXCLUDED.chain_id,
                token_symbol = EXCLUDED.token_symbol,
                token_address = EXCLUDED.token_address,
                recipient = EXCLUDED.recipient,
                amount_cents = EXCLUDED.amount_cents,
                amount_expected = EXCLUDED.amount_expected,
                amount_minimum = EXCLUDED.amount_minimum,
                tx_hash = EXCLUDED.tx_hash,
                status = EXCLUDED.status,
                created_at = EXCLUDED.created_at,
                confirmed_at = EXCLUDED.confirmed_at,
                user_id = EXCLUDED.user_id,
                user_email = EXCLUDED.user_email,
                user_username = EXCLUDED.user_username,
                reseller_id = EXCLUDED.reseller_id,
                reseller_link_id = EXCLUDED.reseller_link_id,
                reseller_price_cents = EXCLUDED.reseller_price_cents,
                tier_name = EXCLUDED.tier_name,
                billing_period = EXCLUDED.billing_period,
                coupon_code = EXCLUDED.coupon_code,
                coupon_redeemed = EXCLUDED.coupon_redeemed
            "#,
        )
        .bind(intent.id)
        .bind(&intent.chain)
        .bind(intent.chain_id as i64)
        .bind(&intent.token_symbol)
        .bind(intent.token_address.clone())
        .bind(&intent.recipient)
        .bind(intent.amount_cents)
        .bind(intent.amount_expected.to_string())
        .bind(intent.amount_minimum.to_string())
        .bind(intent.tx_hash.clone())
        .bind(status)
        .bind(intent.created_at)
        .bind(intent.confirmed_at)
        .bind(intent.user_id)
        .bind(intent.user_email.clone())
        .bind(intent.user_username.clone())
        .bind(intent.reseller_id.clone())
        .bind(intent.reseller_link_id.clone())
        .bind(intent.reseller_price_cents)
        .bind(intent.tier_name.clone())
        .bind(intent.billing_period.clone())
        .bind(intent.coupon_code.clone())
        .bind(intent.coupon_redeemed)
        .execute(&self.pool)
        .await
        .map_err(|e| {
            CryptoGatewayError::internal(format!("Failed to write payment record: {e}"))
        })?;
        Ok(())
    }
}

fn month_from_datetime(dt: &DateTime<Utc>) -> String {
    format!("{:04}-{:02}", dt.year(), dt.month())
}

fn current_month() -> String {
    let now = Utc::now();
    month_from_datetime(&now)
}

fn extract_optional_bearer(headers: &HeaderMap) -> Option<String> {
    let auth_header = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())?;
    auth_header.strip_prefix("Bearer ").map(|t| t.to_string())
}

fn extract_auth_token_from_headers(headers: &HeaderMap) -> Option<String> {
    extract_optional_bearer(headers).or_else(|| cookie_value(headers, "access_token"))
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    let cookie_header = headers.get("cookie")?.to_str().ok()?;
    cookie_header.split(';').find_map(|part| {
        let trimmed = part.trim();
        trimmed
            .strip_prefix(&format!("{name}="))
            .map(|value| value.to_string())
    })
}

async fn require_user_identity(
    auth_service: &AuthService,
    headers: &HeaderMap,
) -> Result<UserIdentity, CryptoGatewayError> {
    let token = extract_auth_token_from_headers(headers)
        .ok_or_else(|| CryptoGatewayError::bad_request("Authentication required"))?;
    auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| CryptoGatewayError::bad_request("Authentication required"))
}

pub async fn submit_crypto_tx(
    Extension(crypto_service): Extension<Arc<CryptoPaymentService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
    Json(payload): Json<SubmitTxRequest>,
) -> Result<impl IntoResponse, CryptoGatewayError> {
    let identity = require_user_identity(&auth_service, &headers).await?;
    crypto_service
        .ensure_invoice_owner(&payload.invoice_id, &identity)
        .await?;
    let response = crypto_service
        .submit_tx_hash(&payload.invoice_id, &payload.tx_hash)
        .await?;
    Ok(Json(response))
}

pub async fn crypto_status(
    Extension(crypto_service): Extension<Arc<CryptoPaymentService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(business_metrics): Extension<Arc<crate::business_metrics::BusinessMetricsService>>,
    Extension(coupon_service): Extension<Arc<crate::coupons::CouponService>>,
    Path(invoice_id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<CryptoStatusQuery>,
) -> Result<impl IntoResponse, CryptoGatewayError> {
    if query.tx_hash.is_some() {
        return Err(CryptoGatewayError::bad_request(
            "tx_hash must be submitted via POST /api/payment/crypto/submit",
        ));
    }

    let identity = require_user_identity(&auth_service, &headers).await?;
    crypto_service
        .ensure_invoice_owner(&invoice_id, &identity)
        .await?;
    let response = crypto_service.get_status(&invoice_id, None).await?;

    if response.status == "confirmed" {
        // Bump the central coupon counter exactly once per confirmed crypto
        // invoice that carried a coupon. Stripe enforces its own count for the
        // Stripe path, so we only do this here.
        if let Some(code) = crypto_service.take_unredeemed_coupon(&invoice_id).await {
            if let Err(err) = coupon_service.record_redemption(&code).await {
                tracing::warn!(
                    "failed to record coupon redemption for {} on invoice {}: {}",
                    code,
                    invoice_id,
                    err
                );
            }
        }
        if let Some(meta) = crypto_service.get_reseller_metadata(&invoice_id).await {
            if let Some(price_cents) = meta.reseller_price_cents {
                let link_id = meta
                    .reseller_link_id
                    .as_deref()
                    .and_then(|value| Uuid::parse_str(value).ok());
                let reference = format!("crypto:{}", invoice_id);
                if let Err(err) = reseller_service
                    .record_one_time_payment(
                        &meta.reseller_id,
                        link_id,
                        price_cents,
                        meta.user_email.clone(),
                        &reference,
                    )
                    .await
                {
                    tracing::error!(
                        "Failed to record reseller one-time payment for {} on invoice {}: {}",
                        meta.reseller_id,
                        invoice_id,
                        err
                    );
                }
            }
        }

        if let Some(meta) = crypto_service.get_metrics_metadata(&invoice_id).await {
            let event_id = format!("crypto_confirmed:{invoice_id}");
            let month = meta
                .confirmed_at
                .as_ref()
                .map(month_from_datetime)
                .unwrap_or_else(current_month);
            let amount_dollars = meta.amount_cents as f64 / 100.0;
            let mut delta = crate::business_metrics::MetricsDelta::default();
            delta.revenue_gross = amount_dollars;
            delta.revenue_net = amount_dollars;
            if let Some(tier_name) = meta.tier_name.clone() {
                if !tier_name.is_empty() {
                    delta.tier_purchases.insert(tier_name, 1);
                }
            }
            let billing_period = meta
                .billing_period
                .clone()
                .unwrap_or_else(|| "monthly".to_string());
            let monthly_amount =
                if billing_period == "annual" || billing_period == "annual_installments" {
                    amount_dollars / 12.0
                } else {
                    amount_dollars
                };
            delta.mrr = monthly_amount;
            delta.arr = monthly_amount * 12.0;
            let _ = business_metrics.apply_delta(&event_id, &month, delta).await;
        }
    }
    Ok(Json(response))
}

#[derive(Debug, Deserialize)]
struct RpcResponse<T> {
    pub result: T,
    pub error: Option<RpcError>,
}

#[derive(Debug, Deserialize)]
struct RpcError {
    pub message: String,
}

#[derive(Debug, Deserialize)]
struct RpcTransaction {
    #[serde(rename = "to")]
    to: Option<String>,
    #[serde(rename = "from")]
    from: Option<String>,
    value: Option<String>,
    input: Option<String>,
    gas: Option<String>,
    #[serde(rename = "gasPrice")]
    gas_price: Option<String>,
    #[serde(rename = "maxFeePerGas")]
    max_fee_per_gas: Option<String>,
    #[serde(rename = "maxPriorityFeePerGas")]
    max_priority_fee_per_gas: Option<String>,
    #[serde(rename = "chainId")]
    chain_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RpcReceipt {
    status: Option<String>,
    #[serde(rename = "blockNumber")]
    block_number: Option<String>,
    logs: Vec<RpcLog>,
}

#[derive(Debug, Deserialize)]
struct RpcLog {
    address: String,
    topics: Vec<String>,
    data: String,
}

#[derive(Debug, Deserialize)]
struct RpcLogWithHash {
    address: String,
    topics: Vec<String>,
    data: String,
    #[serde(rename = "transactionHash")]
    transaction_hash: String,
    #[serde(rename = "blockNumber")]
    block_number: String,
}

#[derive(Debug, Deserialize)]
struct RpcBlock {
    transactions: Vec<RpcBlockTx>,
}

#[derive(Debug, Deserialize)]
struct RpcBlockTx {
    hash: Option<String>,
    to: Option<String>,
    value: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SolanaGetTransactionResult {
    slot: u64,
    meta: SolanaMeta,
    transaction: SolanaTransaction,
}

#[allow(non_snake_case)]
#[derive(Debug, Deserialize)]
struct SolanaMeta {
    err: Option<serde_json::Value>,
    preBalances: Vec<u64>,
    postBalances: Vec<u64>,
    preTokenBalances: Option<Vec<SolanaTokenBalance>>,
    postTokenBalances: Option<Vec<SolanaTokenBalance>>,
}

#[derive(Debug, Deserialize)]
struct SolanaTokenBalance {
    owner: Option<String>,
    mint: String,
    #[serde(rename = "uiTokenAmount")]
    ui_token_amount: SolanaUiTokenAmount,
}

#[derive(Debug, Deserialize)]
struct SolanaUiTokenAmount {
    amount: String,
    decimals: u8,
}

#[derive(Debug, Deserialize)]
struct SolanaTransaction {
    message: SolanaMessage,
}

#[derive(Debug, Deserialize)]
struct SolanaMessage {
    #[serde(rename = "accountKeys")]
    account_keys: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct SolanaSignatureInfo {
    signature: String,
    slot: u64,
}

#[derive(Debug, Deserialize)]
struct SolanaTokenAccountsResponse {
    value: Vec<SolanaTokenAccount>,
}

#[derive(Debug, Deserialize)]
struct SolanaTokenAccount {
    pubkey: String,
}

fn normalize_address(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if !trimmed.starts_with("0x") || trimmed.len() != 42 {
        return None;
    }
    let normalized = trimmed.to_lowercase();
    if normalized == "0x0000000000000000000000000000000000000000" {
        return None;
    }
    Some(normalized)
}

fn normalize_hash(input: &str) -> Result<String, CryptoGatewayError> {
    let trimmed = input.trim();
    if !trimmed.starts_with("0x") || trimmed.len() != 66 {
        return Err(CryptoGatewayError::bad_request("Invalid transaction hash"));
    }
    Ok(trimmed.to_lowercase())
}

fn normalize_solana_signature(input: &str) -> Result<String, CryptoGatewayError> {
    let trimmed = input.trim();
    let decoded = bs58::decode(trimmed)
        .into_vec()
        .map_err(|_| CryptoGatewayError::bad_request("Invalid Solana signature"))?;
    if decoded.len() != 64 {
        return Err(CryptoGatewayError::bad_request("Invalid Solana signature"));
    }
    Ok(trimmed.to_string())
}

fn normalize_bitcoin_txid(input: &str) -> Result<String, CryptoGatewayError> {
    let trimmed = input.trim().trim_start_matches("0x");
    if trimmed.len() == 64 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(trimmed.to_lowercase())
    } else {
        Err(CryptoGatewayError::bad_request(
            "Invalid Bitcoin transaction id",
        ))
    }
}

fn normalize_tx_hash(chain_type: &str, input: &str) -> Result<String, CryptoGatewayError> {
    if chain_type.eq_ignore_ascii_case("solana") {
        normalize_solana_signature(input)
    } else if chain_type.eq_ignore_ascii_case("bitcoin") {
        normalize_bitcoin_txid(input)
    } else {
        normalize_hash(input)
    }
}

fn parse_uuid(input: &str) -> Result<Uuid, CryptoGatewayError> {
    Uuid::parse_str(input).map_err(|_| CryptoGatewayError::bad_request("Invalid invoice id"))
}

fn parse_hex_u128(input: &str) -> Result<u128, String> {
    let hex = input.trim_start_matches("0x");
    u128::from_str_radix(hex, 16).map_err(|e| e.to_string())
}

fn parse_hex_u64(input: &str) -> Result<u64, String> {
    let hex = input.trim_start_matches("0x");
    u64::from_str_radix(hex, 16).map_err(|e| e.to_string())
}

fn parse_amount_override(input: &str) -> Result<u128, CryptoGatewayError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(CryptoGatewayError::bad_request(
            "Invalid crypto_amount_atomic",
        ));
    }
    trimmed
        .parse::<u128>()
        .map_err(|_| CryptoGatewayError::bad_request("Invalid crypto_amount_atomic"))
}

fn utc_now() -> DateTime<Utc> {
    Utc::now()
}

fn default_false() -> bool {
    false
}

fn default_true() -> bool {
    true
}

fn default_retention_days() -> u64 {
    30
}

fn default_auto_detect_max_blocks() -> u64 {
    200
}

fn default_auto_detect_interval_seconds() -> u64 {
    5
}

fn normalize_solana_address(input: &str) -> Option<String> {
    let trimmed = input.trim();
    let decoded = bs58::decode(trimmed).into_vec().ok()?;
    if decoded.len() != 32 {
        return None;
    }
    Some(trimmed.to_string())
}

/// Light validation of a Bitcoin address (we validate our OWN configured
/// recipient, not untrusted input — the real check is that Esplora reports
/// outputs paying exactly this string). Accepts bech32 (bc1/tb1/bcrt1, lowercased
/// to canonical form) and base58check P2PKH/P2SH (1/3 mainnet, m/n/2 testnet).
fn normalize_bitcoin_address(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if !(14..=90).contains(&trimmed.len()) {
        return None;
    }
    let lower = trimmed.to_lowercase();
    if lower.starts_with("bc1") || lower.starts_with("tb1") || lower.starts_with("bcrt1") {
        return lower
            .bytes()
            .all(|b| b.is_ascii_alphanumeric())
            .then_some(lower);
    }
    const B58: &str = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    let first = trimmed.chars().next()?;
    if matches!(first, '1' | '3' | 'm' | 'n' | '2') && trimmed.chars().all(|c| B58.contains(c)) {
        return Some(trimmed.to_string());
    }
    None
}

fn normalize_recipient(chain_config: &ChainConfig, recipient: &str) -> Option<String> {
    if chain_config.chain_type.eq_ignore_ascii_case("solana") {
        normalize_solana_address(recipient)
    } else if chain_config.chain_type.eq_ignore_ascii_case("bitcoin") {
        normalize_bitcoin_address(recipient)
    } else {
        normalize_address(recipient)
    }
}

fn fallback_stablecoin_price(symbol: &str) -> Option<f64> {
    match symbol.to_ascii_uppercase().as_str() {
        "USDC" | "USDT" | "DAI" | "USDC.E" | "BUSD" => Some(1.0),
        _ => None,
    }
}

fn cents_to_token_units(amount_cents: i64, decimals: u8) -> Result<u128, CryptoGatewayError> {
    if decimals < 2 {
        return Err(CryptoGatewayError::bad_request("Token decimals too low"));
    }
    let scale = 10u128
        .checked_pow((decimals - 2) as u32)
        .ok_or_else(|| CryptoGatewayError::bad_request("Token decimals too large"))?;
    Ok((amount_cents as u128).saturating_mul(scale))
}

fn usd_cents_to_token_units(
    amount_cents: i64,
    usd_price: f64,
    decimals: u8,
) -> Result<u128, CryptoGatewayError> {
    if usd_price <= 0.0 {
        return Err(CryptoGatewayError::bad_request("usd_price must be > 0"));
    }
    let amount_usd = (amount_cents as f64) / 100.0;
    let tokens = amount_usd / usd_price;
    let scale = 10u128
        .checked_pow(decimals as u32)
        .ok_or_else(|| CryptoGatewayError::bad_request("Token decimals too large"))?
        as f64;
    let atomic = (tokens * scale).ceil();
    if atomic.is_finite() && atomic > 0.0 {
        Ok(atomic as u128)
    } else {
        Err(CryptoGatewayError::bad_request("Invalid conversion result"))
    }
}

fn format_units(amount: u128, decimals: u8) -> String {
    if decimals == 0 {
        return amount.to_string();
    }
    let scale = 10u128.pow(decimals as u32);
    let whole = amount / scale;
    let frac = amount % scale;
    if frac == 0 {
        return whole.to_string();
    }
    let frac_str = format!("{:0width$}", frac, width = decimals as usize);
    let trimmed = frac_str.trim_end_matches('0');
    format!("{}.{}", whole, trimmed)
}

fn topic_to_address(topic: &str) -> String {
    let hex = topic.trim_start_matches("0x");
    if hex.len() < 40 {
        return String::new();
    }
    format!("0x{}", &hex[hex.len() - 40..]).to_lowercase()
}

fn build_payment_uri(intent: &PaymentIntent, chain_config: &ChainConfig) -> String {
    if chain_config.chain_type.eq_ignore_ascii_case("bitcoin") {
        // BIP21: bitcoin:<address>?amount=<btc decimal>
        return format!(
            "bitcoin:{}?amount={}",
            intent.recipient,
            format_units(intent.amount_expected, intent.decimals)
        );
    }
    if chain_config.chain_type.eq_ignore_ascii_case("solana") {
        let amount_display = format_units(intent.amount_expected, intent.decimals);
        if let Some(token_address) = &intent.token_address {
            format!(
                "solana:{}?amount={}&spl-token={}",
                intent.recipient, amount_display, token_address
            )
        } else {
            format!("solana:{}?amount={}", intent.recipient, amount_display)
        }
    } else if let Some(token_address) = &intent.token_address {
        format!(
            "ethereum:{}@{}/transfer?address={}&uint256={}",
            token_address, intent.chain_id, intent.recipient, intent.amount_expected
        )
    } else {
        format!(
            "ethereum:{}@{}?value={}",
            intent.recipient, intent.chain_id, intent.amount_expected
        )
    }
}

fn status_response(intent: &PaymentIntent) -> CryptoStatusResponse {
    let (status, reason, confirmations) = match &intent.status {
        PaymentStatus::AwaitingPayment => ("awaiting_payment".to_string(), None, None),
        PaymentStatus::TxSubmitted => ("tx_submitted".to_string(), None, None),
        PaymentStatus::Confirming { confirmations } => {
            ("confirming".to_string(), None, Some(*confirmations))
        }
        PaymentStatus::Confirmed => ("confirmed".to_string(), None, None),
        PaymentStatus::Failed { reason } => ("failed".to_string(), Some(reason.clone()), None),
        PaymentStatus::Expired => ("expired".to_string(), None, None),
    };

    CryptoStatusResponse {
        invoice_id: intent.id.to_string(),
        status,
        reason,
        confirmations,
        tx_hash: intent.tx_hash.clone(),
        amount_expected: intent.amount_expected.to_string(),
        amount_minimum: intent.amount_minimum.to_string(),
        recipient: intent.recipient.clone(),
        chain_id: intent.chain_id,
        token_symbol: intent.token_symbol.clone(),
        token_address: intent.token_address.clone(),
    }
}

fn format_topic_address(address: &str) -> String {
    let addr = address.trim_start_matches("0x");
    format!("0x{:0>64}", addr)
}

async fn estimate_gas(
    rpc_urls: &[String],
    tx: &RpcTransaction,
    from: &str,
    to: Option<&str>,
) -> Result<u128, String> {
    let mut obj = serde_json::Map::new();
    obj.insert(
        "from".to_string(),
        serde_json::Value::String(from.to_string()),
    );
    if let Some(to) = to {
        obj.insert("to".to_string(), serde_json::Value::String(to.to_string()));
    }
    if let Some(value) = &tx.value {
        obj.insert(
            "value".to_string(),
            serde_json::Value::String(value.clone()),
        );
    }
    if let Some(input) = &tx.input {
        if !input.is_empty() && input != "0x" {
            obj.insert("data".to_string(), serde_json::Value::String(input.clone()));
        }
    }
    let params = vec![serde_json::Value::Object(obj)];

    let payload: Result<String, CryptoGatewayError> =
        rpc_call_with_fallback_static(rpc_urls, "eth_estimateGas", params).await;

    match payload {
        Ok(hex) => parse_hex_u128(&hex).map_err(|e| e.to_string()),
        Err(err) => Err(format!("Gas estimation failed: {}", err.message)),
    }
}

async fn get_balance(rpc_urls: &[String], address: &str, block: &str) -> Result<u128, String> {
    let params = vec![
        serde_json::Value::String(address.to_string()),
        serde_json::Value::String(block.to_string()),
    ];
    let payload: Result<String, CryptoGatewayError> =
        rpc_call_with_fallback_static(rpc_urls, "eth_getBalance", params).await;
    match payload {
        Ok(hex) => parse_hex_u128(&hex).map_err(|e| e.to_string()),
        Err(err) => Err(err.message),
    }
}

async fn erc20_balance_of(
    rpc_urls: &[String],
    token_address: &str,
    holder: &str,
    block: &str,
) -> Result<u128, String> {
    let data = encode_erc20_balance_of(holder)?;
    let params = vec![
        serde_json::Value::Object(
            [
                (
                    "to".to_string(),
                    serde_json::Value::String(token_address.to_string()),
                ),
                ("data".to_string(), serde_json::Value::String(data)),
            ]
            .into_iter()
            .collect(),
        ),
        serde_json::Value::String(block.to_string()),
    ];
    let payload: Result<String, CryptoGatewayError> =
        rpc_call_with_fallback_static(rpc_urls, "eth_call", params).await;
    match payload {
        Ok(hex) => parse_hex_u128(&hex).map_err(|e| e.to_string()),
        Err(err) => Err(err.message),
    }
}

fn encode_erc20_balance_of(holder: &str) -> Result<String, String> {
    let address = normalize_address(holder).ok_or_else(|| "Invalid holder address".to_string())?;
    let addr = address.trim_start_matches("0x");
    if addr.len() != 40 {
        return Err("Invalid holder address".to_string());
    }
    Ok(format!("0x70a08231{:0>64}", addr))
}

fn tx_gas_price(tx: &RpcTransaction) -> Option<u128> {
    if let Some(max_fee) = tx
        .max_fee_per_gas
        .as_deref()
        .and_then(|hex| parse_hex_u128(hex).ok())
    {
        return Some(max_fee);
    }
    tx.gas_price
        .as_deref()
        .and_then(|hex| parse_hex_u128(hex).ok())
}

async fn rpc_call_with_fallback_static<T: for<'de> Deserialize<'de>>(
    urls: &[String],
    method: &str,
    params: Vec<serde_json::Value>,
) -> Result<T, CryptoGatewayError> {
    let client = Client::new();
    let mut last_err = None;
    for url in urls {
        let body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });

        let resp = client.post(url).json(&body).send().await;
        match resp {
            Ok(resp) => {
                let status = resp.status();
                let payload: RpcResponse<T> = resp.json().await.map_err(|e| {
                    CryptoGatewayError::internal(format!("Invalid RPC response: {e}"))
                })?;
                if let Some(error) = payload.error {
                    last_err = Some(CryptoGatewayError::internal(format!(
                        "RPC error: {}",
                        error.message
                    )));
                    continue;
                }
                if !status.is_success() {
                    last_err = Some(CryptoGatewayError::internal(format!(
                        "RPC HTTP error: {}",
                        status
                    )));
                    continue;
                }
                return Ok(payload.result);
            }
            Err(e) => {
                last_err = Some(CryptoGatewayError::internal(format!(
                    "RPC call failed: {e}"
                )));
            }
        }
    }

    Err(last_err.unwrap_or_else(|| CryptoGatewayError::internal("RPC call failed")))
}

// --- Bitcoin (UTXO) support via the Esplora REST API ---------------------
// `rpc.http` for a `type: bitcoin` chain holds Esplora base URLs (e.g.
// https://blockstream.info/api or a self-hosted Esplora/electrs). No full node
// or JSON-RPC is required: we read `/tx/{txid}`, `/address/{addr}/txs` and
// `/blocks/tip/height`. Bitcoin has no token concept, so only native BTC.

#[derive(Debug, Deserialize)]
struct EsploraTx {
    #[serde(default)]
    txid: String,
    #[serde(default)]
    vout: Vec<EsploraVout>,
    status: EsploraStatus,
}

#[derive(Debug, Deserialize)]
struct EsploraVout {
    #[serde(default)]
    scriptpubkey_address: Option<String>,
    #[serde(default)]
    value: u64, // satoshis
}

#[derive(Debug, Deserialize)]
struct EsploraStatus {
    #[serde(default)]
    confirmed: bool,
    #[serde(default)]
    block_height: Option<u64>,
}

/// Sum (in satoshis) of a transaction's outputs paying exactly `address`.
fn sum_outputs_to(vout: &[EsploraVout], address: &str) -> u128 {
    vout.iter()
        .filter(|o| o.scriptpubkey_address.as_deref() == Some(address))
        .map(|o| o.value as u128)
        .sum()
}

/// GET an Esplora JSON resource, trying each base URL in turn. `Ok(None)` on a
/// 404 (e.g. tx not seen yet); `Err` only if every endpoint fails.
async fn esplora_get_json<T: for<'de> Deserialize<'de>>(
    client: &Client,
    bases: &[String],
    path: &str,
) -> Result<Option<T>, String> {
    let mut last_err = None;
    for base in bases {
        let url = format!(
            "{}/{}",
            base.trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        match client.get(&url).send().await {
            Ok(resp) => {
                if resp.status() == StatusCode::NOT_FOUND {
                    return Ok(None);
                }
                if !resp.status().is_success() {
                    last_err = Some(format!("Esplora HTTP {}", resp.status()));
                    continue;
                }
                match resp.json::<T>().await {
                    Ok(v) => return Ok(Some(v)),
                    Err(e) => last_err = Some(format!("Esplora decode error: {e}")),
                }
            }
            Err(e) => last_err = Some(e.to_string()),
        }
    }
    Err(last_err.unwrap_or_else(|| "No Bitcoin API endpoints configured".to_string()))
}

/// Current best block height (`/blocks/tip/height` returns a plain integer).
async fn esplora_get_height(client: &Client, bases: &[String]) -> Result<u64, String> {
    let mut last_err = None;
    for base in bases {
        let url = format!("{}/blocks/tip/height", base.trim_end_matches('/'));
        match client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => match resp.text().await {
                Ok(t) => match t.trim().parse::<u64>() {
                    Ok(h) => return Ok(h),
                    Err(e) => last_err = Some(format!("parse height: {e}")),
                },
                Err(e) => last_err = Some(e.to_string()),
            },
            Ok(resp) => last_err = Some(format!("Esplora HTTP {}", resp.status())),
            Err(e) => last_err = Some(e.to_string()),
        }
    }
    Err(last_err.unwrap_or_else(|| "No Bitcoin API endpoints configured".to_string()))
}

/// Verify a customer-submitted Bitcoin txid: confirm it pays our recipient at
/// least the expected amount and count confirmations. Mirrors the EVM/Solana
/// verifiers; `strict_balance_check` is irrelevant for UTXO (outputs are exact).
async fn verify_bitcoin_transaction(
    client: &Client,
    api_urls: &[String],
    intent: &mut PaymentIntent,
    txid: &str,
) -> Result<(), String> {
    let tx: Option<EsploraTx> = esplora_get_json(client, api_urls, &format!("tx/{txid}")).await?;
    let tx = match tx {
        Some(t) => t,
        None => {
            // Not yet visible to the indexer — treat as broadcast, keep polling.
            intent.status = PaymentStatus::TxSubmitted;
            return Ok(());
        }
    };

    let received = sum_outputs_to(&tx.vout, &intent.recipient);
    if received == 0 {
        return Err("No output to recipient address".to_string());
    }
    if received < intent.amount_minimum {
        return Err("Amount too low".to_string());
    }

    if !tx.status.confirmed {
        intent.status = PaymentStatus::Confirming { confirmations: 0 };
        return Ok(());
    }
    let block_height = tx
        .status
        .block_height
        .ok_or_else(|| "Confirmed tx missing block height".to_string())?;
    let tip = esplora_get_height(client, api_urls).await?;
    let confirmations = tip.saturating_sub(block_height) + 1;
    if confirmations < intent.min_confirmations {
        intent.status = PaymentStatus::Confirming { confirmations };
    } else {
        intent.status = PaymentStatus::Confirmed;
    }
    Ok(())
}

async fn verify_solana_transaction(
    rpc_urls: &[String],
    chain_config: &ChainConfig,
    intent: &mut PaymentIntent,
    signature: &str,
    strict_balance_check: bool,
) -> Result<(), String> {
    let tx_params = vec![
        serde_json::Value::String(signature.to_string()),
        serde_json::json!({
            "encoding": "jsonParsed",
            "commitment": "confirmed",
            "maxSupportedTransactionVersion": 0
        }),
    ];
    let tx_opt: Option<SolanaGetTransactionResult> =
        rpc_call_with_fallback_static(rpc_urls, "getTransaction", tx_params)
            .await
            .map_err(|e| e.message)?;

    let tx = match tx_opt {
        Some(tx) => tx,
        None => {
            intent.status = PaymentStatus::TxSubmitted;
            return Ok(());
        }
    };

    if tx.meta.err.is_some() {
        return Err("Transaction failed on Solana".to_string());
    }

    let recipient = intent.recipient.clone();
    if intent.token_address.is_none() {
        let index = find_account_index(&tx.transaction.message.account_keys, &recipient)
            .ok_or_else(|| "Recipient not found in transaction".to_string())?;
        let pre = tx.meta.preBalances.get(index).copied().unwrap_or(0) as u128;
        let post = tx.meta.postBalances.get(index).copied().unwrap_or(0) as u128;
        let delta = post.saturating_sub(pre);
        if delta < intent.amount_minimum && strict_balance_check {
            return Err("Recipient balance did not increase enough".to_string());
        }
    } else {
        let mint = intent.token_address.as_ref().unwrap().clone();
        let pre = token_balance_delta(tx.meta.preTokenBalances.as_ref(), &recipient, &mint);
        let post = token_balance_delta(tx.meta.postTokenBalances.as_ref(), &recipient, &mint);
        let delta = post.saturating_sub(pre);
        if delta < intent.amount_minimum && strict_balance_check {
            return Err("Recipient token balance did not increase enough".to_string());
        }
    }

    let current_slot: u64 = rpc_call_with_fallback_static(rpc_urls, "getSlot", vec![])
        .await
        .map_err(|e| e.message)?;
    let confirmations = current_slot.saturating_sub(tx.slot) + 1;
    let min_confirmations = chain_config.confirmations.unwrap_or(1);
    if confirmations < min_confirmations {
        intent.status = PaymentStatus::Confirming { confirmations };
    } else {
        intent.status = PaymentStatus::Confirmed;
    }

    Ok(())
}

impl CryptoPaymentService {
    async fn auto_detect_pending(&self) -> Result<(), CryptoGatewayError> {
        let pending: Vec<PaymentIntent> = {
            let intents = self.intents.read().await;
            intents
                .values()
                .filter(|intent| {
                    matches!(intent.status, PaymentStatus::AwaitingPayment)
                        && intent.tx_hash.is_none()
                        && intent.expires_at > Utc::now()
                })
                .cloned()
                .collect()
        };
        if pending.is_empty() {
            return Ok(());
        }

        let mut by_chain: HashMap<String, Vec<PaymentIntent>> = HashMap::new();
        for intent in pending {
            by_chain
                .entry(intent.chain.clone())
                .or_default()
                .push(intent);
        }

        for (chain_key, intents) in by_chain {
            let chain_config = match self.config.chains.get(&chain_key) {
                Some(c) => c,
                None => continue,
            };
            if chain_config.chain_type.eq_ignore_ascii_case("solana") {
                self.scan_solana(&chain_key, chain_config, &intents).await?;
            } else if chain_config.chain_type.eq_ignore_ascii_case("bitcoin") {
                self.scan_bitcoin(chain_config, &intents).await?;
            } else {
                self.scan_evm(&chain_key, chain_config, &intents).await?;
            }
        }
        Ok(())
    }

    /// Auto-detect Bitcoin payments: for each pending invoice's recipient
    /// address, fetch its recent transactions from Esplora and submit any whose
    /// output to that address covers the expected amount. `submit_tx_hash` then
    /// re-verifies through [`verify_bitcoin_transaction`], so a loose match here
    /// is safe. Customers can also confirm directly via the submit-txid endpoint.
    async fn scan_bitcoin(
        &self,
        chain_config: &ChainConfig,
        intents: &[PaymentIntent],
    ) -> Result<(), CryptoGatewayError> {
        let mut by_addr: HashMap<String, Vec<&PaymentIntent>> = HashMap::new();
        for intent in intents {
            by_addr
                .entry(intent.recipient.clone())
                .or_default()
                .push(intent);
        }

        for (address, addr_intents) in by_addr {
            let txs: Option<Vec<EsploraTx>> = esplora_get_json(
                &self.client,
                &chain_config.rpc.http,
                &format!("address/{address}/txs"),
            )
            .await
            .unwrap_or(None);
            let Some(txs) = txs else { continue };
            for tx in txs {
                if tx.txid.is_empty() {
                    continue;
                }
                let received = sum_outputs_to(&tx.vout, &address);
                if received == 0 {
                    continue;
                }
                for intent in &addr_intents {
                    if received >= intent.amount_minimum {
                        let _ = self.submit_tx_hash(&intent.id.to_string(), &tx.txid).await;
                    }
                }
            }
        }
        Ok(())
    }

    async fn scan_evm(
        &self,
        chain_key: &str,
        chain_config: &ChainConfig,
        intents: &[PaymentIntent],
    ) -> Result<(), CryptoGatewayError> {
        let current_block_hex: String = self
            .rpc_call_with_fallback(&chain_config.rpc.http, "eth_blockNumber", vec![])
            .await?;
        let current_block =
            parse_hex_u64(&current_block_hex).map_err(|e| CryptoGatewayError::internal(e))?;
        let max_back = self.config.defaults.auto_detect_max_blocks;
        let floor = current_block.saturating_sub(max_back);
        let earliest_created = intents
            .iter()
            .filter_map(|i| i.created_block)
            .min()
            .unwrap_or(current_block);

        let mut cursor = self.scan_cursors.write().await;
        let entry = cursor.entry(chain_key.to_string()).or_default();
        let start = std::cmp::max(
            floor,
            std::cmp::max(
                earliest_created,
                entry.last_scanned_block.unwrap_or(floor).saturating_add(1),
            ),
        );
        let end = current_block;
        if start > end {
            return Ok(());
        }

        let pending_by_token: HashMap<String, Vec<&PaymentIntent>> = intents
            .iter()
            .filter(|i| i.token_address.is_some())
            .fold(HashMap::new(), |mut acc, i| {
                let key = i.token_address.clone().unwrap();
                acc.entry(key).or_default().push(i);
                acc
            });

        for (token_address, token_intents) in pending_by_token {
            let recipient = token_intents
                .first()
                .map(|i| i.recipient.clone())
                .unwrap_or_default();
            let recipient_topic = format_topic_address(&recipient);
            let params = vec![serde_json::json!({
                "fromBlock": format!("0x{:x}", start),
                "toBlock": format!("0x{:x}", end),
                "address": token_address,
                "topics": [ERC20_TRANSFER_TOPIC, null, recipient_topic]
            })];
            let logs: Vec<RpcLogWithHash> = self
                .rpc_call_with_fallback(&chain_config.rpc.http, "eth_getLogs", params)
                .await
                .unwrap_or_default();

            let mut by_amount: HashMap<u128, Vec<&PaymentIntent>> = HashMap::new();
            for intent in &token_intents {
                by_amount
                    .entry(intent.amount_expected)
                    .or_default()
                    .push(*intent);
            }

            for log in logs {
                let value = parse_hex_u128(&log.data).unwrap_or(0);
                let candidates = match by_amount.get(&value) {
                    Some(c) => c,
                    None => continue,
                };
                let block_number = parse_hex_u64(&log.block_number).unwrap_or(0);
                for intent in candidates.iter().copied() {
                    if intent.recipient != recipient {
                        continue;
                    }
                    if let Some(created_block) = intent.created_block {
                        if block_number < created_block
                            || block_number > created_block.saturating_add(max_back)
                        {
                            continue;
                        }
                    }
                    let _ = self
                        .submit_tx_hash(&intent.id.to_string(), &log.transaction_hash)
                        .await;
                }
            }
        }

        let native_intents: Vec<&PaymentIntent> = intents
            .iter()
            .filter(|i| i.token_address.is_none())
            .collect();
        if !native_intents.is_empty() {
            for block in start..=end {
                let block_hex = format!("0x{:x}", block);
                let params = vec![
                    serde_json::Value::String(block_hex),
                    serde_json::Value::Bool(true),
                ];
                let block_data: Option<RpcBlock> = self
                    .rpc_call_with_fallback(&chain_config.rpc.http, "eth_getBlockByNumber", params)
                    .await
                    .unwrap_or(None);
                let block_data = match block_data {
                    Some(b) => b,
                    None => continue,
                };
                for tx in block_data.transactions {
                    if let (Some(to), Some(value), Some(hash)) =
                        (tx.to.as_deref(), tx.value.as_deref(), tx.hash.as_deref())
                    {
                        if let Some(recipient) = normalize_address(to) {
                            for intent in &native_intents {
                                if recipient != intent.recipient {
                                    continue;
                                }
                                let amount = parse_hex_u128(value).unwrap_or(0);
                                if amount != intent.amount_expected {
                                    continue;
                                }
                                if let Some(created_block) = intent.created_block {
                                    if block < created_block
                                        || block > created_block.saturating_add(max_back)
                                    {
                                        continue;
                                    }
                                }
                                let _ = self.submit_tx_hash(&intent.id.to_string(), hash).await;
                            }
                        }
                    }
                }
            }
        }

        entry.last_scanned_block = Some(end);
        drop(cursor);
        self.persist_state().await?;
        Ok(())
    }

    async fn scan_solana(
        &self,
        chain_key: &str,
        chain_config: &ChainConfig,
        intents: &[PaymentIntent],
    ) -> Result<(), CryptoGatewayError> {
        let current_slot: u64 = self
            .rpc_call_with_fallback(&chain_config.rpc.http, "getSlot", vec![])
            .await?;
        let max_back = self.config.defaults.auto_detect_max_blocks;
        let floor = current_slot.saturating_sub(max_back);
        let earliest_created = intents
            .iter()
            .filter_map(|i| i.created_slot)
            .min()
            .unwrap_or(current_slot);

        let mut cursor = self.scan_cursors.write().await;
        let entry = cursor.entry(chain_key.to_string()).or_default();
        let start = std::cmp::max(
            floor,
            std::cmp::max(
                earliest_created,
                entry.last_scanned_slot.unwrap_or(floor).saturating_add(1),
            ),
        );
        let end = current_slot;
        if start > end {
            return Ok(());
        }

        let recipient = match intents.first() {
            Some(i) => i.recipient.clone(),
            None => return Ok(()),
        };

        let mut scan_addresses = vec![recipient.clone()];
        let mut mints: Vec<String> = intents
            .iter()
            .filter_map(|i| i.token_address.clone())
            .collect();
        mints.sort();
        mints.dedup();

        for mint in mints {
            let params = vec![
                serde_json::Value::String(recipient.clone()),
                serde_json::json!({ "mint": mint }),
                serde_json::json!({ "encoding": "jsonParsed" }),
            ];
            let accounts: SolanaTokenAccountsResponse = rpc_call_with_fallback_static(
                &chain_config.rpc.http,
                "getTokenAccountsByOwner",
                params,
            )
            .await
            .map_err(|e| CryptoGatewayError::internal(e.message))?;
            for acct in accounts.value {
                scan_addresses.push(acct.pubkey);
            }
        }

        let mut signature_set: HashMap<String, u64> = HashMap::new();
        for address in scan_addresses {
            let params = vec![
                serde_json::Value::String(address),
                serde_json::json!({ "limit": 200 }),
            ];
            let signatures: Vec<SolanaSignatureInfo> = rpc_call_with_fallback_static(
                &chain_config.rpc.http,
                "getSignaturesForAddress",
                params,
            )
            .await
            .map_err(|e| CryptoGatewayError::internal(e.message))?;
            for sig in signatures {
                signature_set.entry(sig.signature).or_insert(sig.slot);
            }
        }

        let mut native_by_amount: HashMap<u128, Vec<&PaymentIntent>> = HashMap::new();
        let mut token_by_amount: HashMap<(String, u128), Vec<&PaymentIntent>> = HashMap::new();
        for intent in intents {
            if intent.token_address.is_none() {
                native_by_amount
                    .entry(intent.amount_expected)
                    .or_default()
                    .push(intent);
            } else {
                let mint = intent.token_address.as_ref().unwrap().clone();
                token_by_amount
                    .entry((mint, intent.amount_expected))
                    .or_default()
                    .push(intent);
            }
        }

        for (signature, slot) in signature_set {
            if slot < start || slot > end {
                continue;
            }
            let tx_params = vec![
                serde_json::Value::String(signature.clone()),
                serde_json::json!({
                    "encoding": "jsonParsed",
                    "commitment": "confirmed",
                    "maxSupportedTransactionVersion": 0
                }),
            ];
            let tx_opt: Option<SolanaGetTransactionResult> =
                rpc_call_with_fallback_static(&chain_config.rpc.http, "getTransaction", tx_params)
                    .await
                    .map_err(|e| CryptoGatewayError::internal(e.message))?;
            let tx = match tx_opt {
                Some(tx) => tx,
                None => continue,
            };
            if tx.meta.err.is_some() {
                continue;
            }
            if let Some(index) =
                find_account_index(&tx.transaction.message.account_keys, &recipient)
            {
                let pre = tx.meta.preBalances.get(index).copied().unwrap_or(0) as u128;
                let post = tx.meta.postBalances.get(index).copied().unwrap_or(0) as u128;
                let delta = post.saturating_sub(pre);
                if let Some(candidates) = native_by_amount.get(&delta) {
                    for intent in candidates.iter().copied() {
                        if let Some(created_slot) = intent.created_slot {
                            if slot < created_slot || slot > created_slot.saturating_add(max_back) {
                                continue;
                            }
                        }
                        let _ = self
                            .submit_tx_hash(&intent.id.to_string(), &signature)
                            .await;
                    }
                }
            }

            let deltas = solana_token_deltas(
                tx.meta.preTokenBalances.as_ref(),
                tx.meta.postTokenBalances.as_ref(),
                &recipient,
            );
            for (mint, delta) in deltas {
                if let Some(candidates) = token_by_amount.get(&(mint.clone(), delta)) {
                    for intent in candidates.iter().copied() {
                        if let Some(created_slot) = intent.created_slot {
                            if slot < created_slot || slot > created_slot.saturating_add(max_back) {
                                continue;
                            }
                        }
                        let _ = self
                            .submit_tx_hash(&intent.id.to_string(), &signature)
                            .await;
                    }
                }
            }
        }

        entry.last_scanned_slot = Some(end);
        drop(cursor);
        self.persist_state().await?;
        Ok(())
    }
}

fn find_account_index(account_keys: &[serde_json::Value], recipient: &str) -> Option<usize> {
    for (idx, value) in account_keys.iter().enumerate() {
        if let Some(key) = value.as_str() {
            if key == recipient {
                return Some(idx);
            }
        } else if let Some(obj) = value.as_object() {
            if let Some(key) = obj.get("pubkey").and_then(|v| v.as_str()) {
                if key == recipient {
                    return Some(idx);
                }
            }
        }
    }
    None
}

fn token_balance_delta(
    balances: Option<&Vec<SolanaTokenBalance>>,
    owner: &str,
    mint: &str,
) -> u128 {
    let balances = match balances {
        Some(b) => b,
        None => return 0,
    };
    balances
        .iter()
        .find(|b| b.owner.as_deref() == Some(owner) && b.mint == mint)
        .and_then(|b| b.ui_token_amount.amount.parse::<u128>().ok())
        .unwrap_or(0)
}

fn solana_token_deltas(
    pre: Option<&Vec<SolanaTokenBalance>>,
    post: Option<&Vec<SolanaTokenBalance>>,
    owner: &str,
) -> HashMap<String, u128> {
    let mut pre_map: HashMap<String, u128> = HashMap::new();
    let mut post_map: HashMap<String, u128> = HashMap::new();
    if let Some(pre) = pre {
        for b in pre {
            if b.owner.as_deref() == Some(owner) {
                if let Ok(amount) = b.ui_token_amount.amount.parse::<u128>() {
                    pre_map.insert(b.mint.clone(), amount);
                }
            }
        }
    }
    if let Some(post) = post {
        for b in post {
            if b.owner.as_deref() == Some(owner) {
                if let Ok(amount) = b.ui_token_amount.amount.parse::<u128>() {
                    post_map.insert(b.mint.clone(), amount);
                }
            }
        }
    }
    let mut deltas = HashMap::new();
    for (mint, post_amount) in post_map {
        let pre_amount = pre_map.get(&mint).copied().unwrap_or(0);
        let delta = post_amount.saturating_sub(pre_amount);
        if delta > 0 {
            deltas.insert(mint, delta);
        }
    }
    deltas
}

#[cfg(test)]
mod supports_tests {
    use super::*;

    // Minimal config: ethereum enabled (native ETH + USDC token), polygon
    // disabled, no bitcoin chain. Only the three required `defaults` fields are
    // set; the rest use serde defaults.
    const YAML: &str = r#"
version: 1
defaults:
  confirmations: 12
  payment_expiry_seconds: 3600
  amount_tolerance_bps: 100
chains:
  ethereum:
    enabled: true
    type: evm
    chain_id: 1
    rpc:
      http: ["https://eth.example"]
    native_token:
      symbol: ETH
      decimals: 18
    recipient: "0xrecipient"
    tokens:
      USDC:
        type: erc20
        symbol: USDC
        decimals: 6
        address: "0xusdc"
  polygon:
    enabled: false
    type: evm
    chain_id: 137
    rpc:
      http: ["https://polygon.example"]
    native_token:
      symbol: MATIC
      decimals: 18
    recipient: "0xrecipient"
    tokens: {}
"#;

    fn cfg() -> CryptoGatewayConfig {
        serde_yaml::from_str(YAML).expect("valid fixture")
    }

    #[test]
    fn enabled_chain_native_and_token_supported() {
        let c = cfg();
        assert!(config_supports(&c, Some("ethereum"), None));
        assert!(config_supports(&c, Some("ethereum"), Some("ETH")));
        assert!(config_supports(&c, Some("ethereum"), Some("usdc"))); // case-insensitive
    }

    #[test]
    fn no_chain_supported_when_any_chain_enabled() {
        assert!(config_supports(&cfg(), None, None));
    }

    #[test]
    fn unknown_or_disabled_chain_not_supported() {
        let c = cfg();
        // Bitcoin: not in config → NOWPayments fallback.
        assert!(!config_supports(&c, Some("bitcoin"), None));
        // Polygon present but disabled → fallback.
        assert!(!config_supports(&c, Some("polygon"), Some("MATIC")));
    }

    #[test]
    fn unknown_token_on_known_chain_not_supported() {
        assert!(!config_supports(&cfg(), Some("ethereum"), Some("DOGE")));
    }

    #[test]
    fn no_enabled_chain_means_nothing_supported() {
        let mut c = cfg();
        for chain in c.chains.values_mut() {
            chain.enabled = false;
        }
        assert!(!config_supports(&c, None, None));
        assert!(!config_supports(&c, Some("ethereum"), None));
    }
}

#[cfg(test)]
mod bitcoin_tests {
    use super::*;

    #[test]
    fn txid_validation() {
        let valid = "a".repeat(64);
        assert_eq!(normalize_bitcoin_txid(&valid).unwrap(), valid);
        // 0x-prefixed and uppercase are normalized.
        let upper = format!("0x{}", "AB".repeat(32));
        assert_eq!(normalize_bitcoin_txid(&upper).unwrap(), "ab".repeat(32));
        assert!(normalize_bitcoin_txid("tooshort").is_err());
        assert!(normalize_bitcoin_txid(&"g".repeat(64)).is_err()); // non-hex
    }

    #[test]
    fn address_validation() {
        // bech32 → canonical lowercase
        assert_eq!(
            normalize_bitcoin_address("BC1QAR0SRRR7XFKVY5L643LYDNW9RE59GTZZWF5MDQ").as_deref(),
            Some("bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq")
        );
        // base58 P2PKH / P2SH preserved as-is
        assert_eq!(
            normalize_bitcoin_address("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa").as_deref(),
            Some("1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa")
        );
        assert!(normalize_bitcoin_address("3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy").is_some());
        // garbage / wrong format
        assert!(normalize_bitcoin_address("0xabc").is_none());
        assert!(normalize_bitcoin_address("not an address").is_none());
        assert!(normalize_bitcoin_address("short").is_none());
    }

    #[test]
    fn sum_outputs_only_counts_matching_address() {
        let tx: EsploraTx = serde_json::from_str(
            r#"{
                "txid": "deadbeef",
                "vout": [
                    {"scriptpubkey_address": "bc1qme", "value": 150000},
                    {"scriptpubkey_address": "bc1qother", "value": 999},
                    {"scriptpubkey_address": "bc1qme", "value": 50000},
                    {"value": 42}
                ],
                "status": {"confirmed": true, "block_height": 800000}
            }"#,
        )
        .unwrap();
        assert_eq!(sum_outputs_to(&tx.vout, "bc1qme"), 200_000);
        assert_eq!(sum_outputs_to(&tx.vout, "bc1qabsent"), 0);
        assert!(tx.status.confirmed);
        assert_eq!(tx.status.block_height, Some(800000));
    }

    #[test]
    fn unconfirmed_status_parses() {
        let tx: EsploraTx =
            serde_json::from_str(r#"{"txid":"x","vout":[],"status":{"confirmed":false}}"#).unwrap();
        assert!(!tx.status.confirmed);
        assert_eq!(tx.status.block_height, None);
    }
}
