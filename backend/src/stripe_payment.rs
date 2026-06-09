use crate::affiliate::AffiliateService;
use crate::affiliate_commissions::record_affiliate_commissions;
use crate::auth::{AuthService, UserIdentity};
use crate::bot_user_sync::BotUserSyncService;
use crate::business_metrics::{BusinessMetricsService, MetricsDelta};
use crate::coupons::{Coupon, CouponService, CouponUpdateRequest, CouponUpsertRequest};
use crate::crypto_payment::{CryptoGatewayError, CryptoInvoiceResponse, CryptoPaymentService};
use crate::email_service::EmailService;
use crate::reseller::{ResellerPurchaseQuote, ResellerService};
use axum::http::HeaderMap;
use axum::{
    extract::{Json, Path},
    http::StatusCode,
    response::IntoResponse,
    Extension,
};
use chrono::Datelike;
use futures::future::BoxFuture;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use stripe::{
    BillingPortalSession, Charge, CheckoutSession, CheckoutSessionBillingAddressCollection,
    CheckoutSessionMode, Client, CreateBillingPortalSession, CreateCheckoutSession,
    CreateCheckoutSessionAutomaticTax, CreateCheckoutSessionDiscounts,
    CreateCheckoutSessionLineItems, CreateCheckoutSessionLineItemsPriceData,
    CreateCheckoutSessionLineItemsPriceDataRecurring,
    CreateCheckoutSessionLineItemsPriceDataRecurringInterval,
    CreateCheckoutSessionLineItemsPriceDataTaxBehavior, CreateCheckoutSessionSubscriptionData,
    CreateCheckoutSessionTaxIdCollection, Currency, Customer, DisputeStatus, EventObject, EventType,
    ListCustomers, ListPromotionCodes, Price, PromotionCode, Subscription, UpdateSubscription,
    Webhook,
};
use uuid::Uuid;

#[derive(Clone)]
pub struct StripeService {
    client: Client,
    webhook_secret: String,
    app_base_url: String,
    success_url: String,
    cancel_url: String,
}

impl StripeService {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let secret_key = std::env::var("STRIPE_SECRET_KEY").ok();
        let webhook_secret = std::env::var("STRIPE_WEBHOOK_SECRET").ok();

        match (&secret_key, &webhook_secret) {
            (Some(sk), Some(ws))
                if !sk.starts_with("sk_test_placeholder")
                    && !ws.starts_with("whsec_placeholder") =>
            {
                // Treat a set-but-empty env var as absent. Otherwise a
                // `REPLIT_DEV_DOMAIN=` in the environment returns Ok("") and
                // short-circuits the APP_BASE_URL fallback, producing a
                // base_url of "https://" and Stripe-rejected success/cancel
                // URLs ("https:///payment/success" -> UrlInvalid).
                let domain = std::env::var("REPLIT_DEV_DOMAIN")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        std::env::var("APP_BASE_URL")
                            .ok()
                            .filter(|s| !s.trim().is_empty())
                    })
                    .unwrap_or_else(|| "localhost:5000".to_string());

                let base_url = if domain.starts_with("http") {
                    domain
                } else {
                    format!("https://{}", domain)
                };

                let success_url = format!("{}/payment/success", base_url);
                let cancel_url = format!("{}/payment/cancel", base_url);

                Ok(Self {
                    client: Client::new(sk.clone()),
                    webhook_secret: ws.clone(),
                    app_base_url: base_url,
                    success_url,
                    cancel_url,
                })
            }
            _ => {
                println!("⚠️  Stripe not configured: STRIPE_SECRET_KEY and STRIPE_WEBHOOK_SECRET required");
                println!("   Payment features will be disabled until secrets are provided");
                Err("Stripe secrets not configured. Set STRIPE_SECRET_KEY and STRIPE_WEBHOOK_SECRET environment variables.".into())
            }
        }
    }

    pub fn is_configured() -> bool {
        std::env::var("STRIPE_SECRET_KEY").is_ok() && std::env::var("STRIPE_WEBHOOK_SECRET").is_ok()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreateCheckoutRequest {
    pub tier: String,
    pub billing_period: String,
    pub payment_method: Option<String>,
    pub affiliate_address: Option<String>,
    pub reseller_token: Option<String>,
    pub coupon_code: Option<String>,
    pub crypto_chain: Option<String>,
    pub crypto_token: Option<String>,
    pub crypto_amount_atomic: Option<String>,
    pub user_id: Option<String>,
    pub user_email: Option<String>,
    pub user_username: Option<String>,
    pub pricing_locale_hint: Option<String>,
    pub pricing_timezone_hint: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CheckoutResponse {
    pub session_id: String,
    pub url: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BillingPortalResponse {
    pub url: String,
}

/// Enable Stripe Tax on a Checkout Session for tax compliance:
///   - `automatic_tax`: Stripe calculates, collects, and reports sales tax /
///     VAT / GST per jurisdiction (and produces filing reports).
///   - `billing_address_collection = Required`: the customer's address is the
///     tax-location input automatic tax needs. For new customers created from
///     Checkout, the collected address is also saved to the Customer so future
///     subscription invoices recalculate tax correctly.
///   - `tax_id_collection`: lets B2B buyers enter a VAT/GST/Tax ID so EU
///     reverse-charge and similar exemptions apply.
///
/// Tax is added on top of the displayed price (tax-EXCLUSIVE). For existing
/// Stripe Prices that requires `tax_behavior = exclusive` on the Price object
/// (set in the Dashboard or via the API — it cannot be overridden at
/// checkout); inline `price_data` line items set `tax_behavior` directly
/// below. The origin address, per-jurisdiction tax registrations, and the
/// default product tax code are configured once in the Stripe Dashboard
/// (Settings → Tax). See STRIPE_TAX_COMPLIANCE.md.
fn apply_stripe_tax(params: &mut CreateCheckoutSession<'_>) {
    params.automatic_tax = Some(CreateCheckoutSessionAutomaticTax {
        enabled: true,
        ..Default::default()
    });
    params.billing_address_collection = Some(CheckoutSessionBillingAddressCollection::Required);
    params.tax_id_collection = Some(CreateCheckoutSessionTaxIdCollection { enabled: true });
}

pub async fn create_reseller_bulk_checkout_session(
    stripe_service: &StripeService,
    reseller_id: &str,
    quote: &ResellerPurchaseQuote,
) -> Result<(String, String), StatusCode> {
    let mut params = CreateCheckoutSession::new();
    params.mode = Some(CheckoutSessionMode::Payment);
    params.success_url = Some(&stripe_service.success_url);
    params.cancel_url = Some(&stripe_service.cancel_url);
    params.payment_method_types = None;

    let price_data = CreateCheckoutSessionLineItemsPriceData {
        currency: Currency::USD,
        product_data: Some(stripe::CreateCheckoutSessionLineItemsPriceDataProductData {
            name: format!(
                "EpochalQuant {} Reseller License Pack ({} licenses)",
                quote.tier.to_uppercase(),
                quote.quantity
            ),
            ..Default::default()
        }),
        unit_amount: Some(quote.total_cents),
        recurring: None,
        tax_behavior: Some(CreateCheckoutSessionLineItemsPriceDataTaxBehavior::Exclusive),
        ..Default::default()
    };

    params.line_items = Some(vec![CreateCheckoutSessionLineItems {
        price_data: Some(price_data),
        quantity: Some(1),
        ..Default::default()
    }]);

    apply_stripe_tax(&mut params);

    let metadata = HashMap::from([
        (
            "checkout_kind".to_string(),
            "reseller_bulk_purchase".to_string(),
        ),
        ("reseller_id".to_string(), reseller_id.to_string()),
        ("tier".to_string(), quote.tier.clone()),
        ("quantity".to_string(), quote.quantity.to_string()),
        (
            "unit_price_cents".to_string(),
            quote.unit_price_cents.to_string(),
        ),
        (
            "discount_percent".to_string(),
            quote.discount_percent.to_string(),
        ),
        (
            "subtotal_cents".to_string(),
            quote.subtotal_cents.to_string(),
        ),
        (
            "discount_cents".to_string(),
            quote.discount_cents.to_string(),
        ),
        ("total_cents".to_string(), quote.total_cents.to_string()),
    ]);
    params.metadata = Some(metadata);

    let session = CheckoutSession::create(&stripe_service.client, params)
        .await
        .map_err(|e| {
            tracing::error!("Stripe reseller checkout error: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    Ok((session.id.to_string(), session.url.unwrap_or_default()))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PaymentResponse {
    pub id: String,
    pub url: String,
    pub gateway: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crypto_invoice: Option<CryptoInvoiceResponse>,
}

#[derive(Debug, Clone)]
struct ResolvedStripeDiscount {
    promotion_code_id: Option<String>,
    code: Option<String>,
    percent_off: Option<i32>,
    fully_discounted: bool,
}

#[derive(Debug, Clone)]
struct ResolvedStripeCheckout {
    price_id: String,
    product_id: Option<String>,
    price_amount_cents: i64,
    currency: Currency,
    discount: ResolvedStripeDiscount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PricingRegion {
    GlobalUsd,
    BrazilBrl,
    MexicoMxn,
    ColombiaCop,
    ChileClp,
    PeruPen,
    ArgentinaUsd,
    CanadaCad,
    EurozoneEur,
    AustraliaAud,
}

fn normalize_country_code(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    if trimmed.len() == 2 {
        Some(trimmed)
    } else {
        None
    }
}

fn region_from_country_code(country: &str) -> Option<PricingRegion> {
    match country.to_ascii_uppercase().as_str() {
        "BR" => Some(PricingRegion::BrazilBrl),
        "MX" => Some(PricingRegion::MexicoMxn),
        "CO" => Some(PricingRegion::ColombiaCop),
        "CL" => Some(PricingRegion::ChileClp),
        "PE" => Some(PricingRegion::PeruPen),
        "AR" => Some(PricingRegion::ArgentinaUsd),
        "PY" => Some(PricingRegion::ArgentinaUsd),
        "CA" => Some(PricingRegion::CanadaCad),
        "AU" => Some(PricingRegion::AustraliaAud),
        // Eurozone (EU members using EUR) + Andorra, Monaco, San Marino,
        // Vatican, Montenegro, Kosovo (de facto EUR).
        "AT" | "BE" | "HR" | "CY" | "EE" | "FI" | "FR" | "DE" | "GR" | "IE" | "IT" | "LV"
        | "LT" | "LU" | "MT" | "NL" | "PT" | "SK" | "SI" | "ES" | "AD" | "MC" | "SM" | "VA"
        | "ME" | "XK" => Some(PricingRegion::EurozoneEur),
        _ => None,
    }
}

fn region_from_locale(value: &str) -> Option<PricingRegion> {
    let normalized = value.trim().replace('_', "-").to_ascii_uppercase();
    let country = normalized.rsplit('-').next()?;
    if country.len() == 2 {
        region_from_country_code(country)
    } else {
        None
    }
}

fn region_from_timezone(value: &str) -> Option<PricingRegion> {
    match value {
        "America/Sao_Paulo"
        | "America/Rio_Branco"
        | "America/Manaus"
        | "America/Cuiaba"
        | "America/Boa_Vista"
        | "America/Porto_Velho"
        | "America/Eirunepe"
        | "America/Belem"
        | "America/Fortaleza"
        | "America/Recife"
        | "America/Maceio"
        | "America/Bahia"
        | "America/Noronha"
        | "America/Araguaina" => Some(PricingRegion::BrazilBrl),
        "America/Mexico_City"
        | "America/Cancun"
        | "America/Merida"
        | "America/Monterrey"
        | "America/Matamoros"
        | "America/Chihuahua"
        | "America/Ciudad_Juarez"
        | "America/Hermosillo"
        | "America/Tijuana"
        | "America/Bahia_Banderas"
        | "America/Mazatlan"
        | "America/Ojinaga" => Some(PricingRegion::MexicoMxn),
        "America/Bogota" => Some(PricingRegion::ColombiaCop),
        "America/Santiago" | "Pacific/Easter" => Some(PricingRegion::ChileClp),
        "America/Lima" => Some(PricingRegion::PeruPen),
        "America/Argentina/Buenos_Aires"
        | "America/Argentina/Cordoba"
        | "America/Argentina/Salta"
        | "America/Argentina/Jujuy"
        | "America/Argentina/Tucuman"
        | "America/Argentina/Catamarca"
        | "America/Argentina/La_Rioja"
        | "America/Argentina/San_Juan"
        | "America/Argentina/Mendoza"
        | "America/Argentina/San_Luis"
        | "America/Argentina/Rio_Gallegos"
        | "America/Argentina/Ushuaia"
        | "America/Asuncion" => Some(PricingRegion::ArgentinaUsd),
        "America/Toronto"
        | "America/Montreal"
        | "America/Vancouver"
        | "America/Edmonton"
        | "America/Winnipeg"
        | "America/Halifax"
        | "America/St_Johns"
        | "America/Regina"
        | "America/Whitehorse"
        | "America/Yellowknife"
        | "America/Iqaluit"
        | "America/Moncton"
        | "America/Goose_Bay"
        | "America/Glace_Bay"
        | "America/Thunder_Bay"
        | "America/Atikokan"
        | "America/Dawson"
        | "America/Dawson_Creek"
        | "America/Fort_Nelson"
        | "America/Creston"
        | "America/Blanc-Sablon"
        | "America/Swift_Current"
        | "America/Cambridge_Bay"
        | "America/Inuvik" => Some(PricingRegion::CanadaCad),
        "Europe/Berlin"
        | "Europe/Paris"
        | "Europe/Madrid"
        | "Europe/Rome"
        | "Europe/Amsterdam"
        | "Europe/Brussels"
        | "Europe/Vienna"
        | "Europe/Lisbon"
        | "Europe/Dublin"
        | "Europe/Helsinki"
        | "Europe/Athens"
        | "Europe/Bratislava"
        | "Europe/Ljubljana"
        | "Europe/Tallinn"
        | "Europe/Riga"
        | "Europe/Vilnius"
        | "Europe/Luxembourg"
        | "Europe/Malta"
        | "Europe/Andorra"
        | "Europe/Monaco"
        | "Europe/San_Marino"
        | "Europe/Vatican"
        | "Europe/Podgorica"
        | "Atlantic/Madeira"
        | "Atlantic/Azores"
        | "Atlantic/Canary" => Some(PricingRegion::EurozoneEur),
        "Australia/Sydney"
        | "Australia/Melbourne"
        | "Australia/Brisbane"
        | "Australia/Perth"
        | "Australia/Adelaide"
        | "Australia/Hobart"
        | "Australia/Darwin"
        | "Australia/Currie"
        | "Australia/Broken_Hill"
        | "Australia/Lindeman"
        | "Australia/Lord_Howe"
        | "Australia/Eucla" => Some(PricingRegion::AustraliaAud),
        _ => None,
    }
}

fn detect_pricing_region(
    headers: &HeaderMap,
    request: Option<&CreateCheckoutRequest>,
) -> PricingRegion {
    for header_name in [
        "cf-ipcountry",
        "x-vercel-ip-country",
        "cloudfront-viewer-country",
        "x-country-code",
    ] {
        if let Some(country) = headers
            .get(header_name)
            .and_then(|value| value.to_str().ok())
            .and_then(normalize_country_code)
        {
            if let Some(region) = region_from_country_code(country) {
                return region;
            }
        }
    }

    if let Some(locale) = request
        .and_then(|value| value.pricing_locale_hint.as_deref())
        .map(|value| value.to_ascii_lowercase())
    {
        if let Some(region) = region_from_locale(&locale) {
            return region;
        }
    }

    if let Some(timezone) = request.and_then(|value| value.pricing_timezone_hint.as_deref()) {
        if let Some(region) = region_from_timezone(timezone) {
            return region;
        }
    }

    if let Some(language) = headers
        .get(axum::http::header::ACCEPT_LANGUAGE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.to_ascii_lowercase())
    {
        for token in language.split(',') {
            if let Some(region) = region_from_locale(token.trim()) {
                return region;
            }
        }
    }

    PricingRegion::GlobalUsd
}

fn regional_price_cents(
    region: PricingRegion,
    tier: &str,
    billing_period: &str,
) -> (i64, &'static str, i32) {
    match region {
        PricingRegion::BrazilBrl => match (tier, billing_period) {
            ("free", _) | ("starter", _) => (0, "Starter", 0),
            ("basic", "monthly") => (9770, "Basic", 1),
            ("basic", "annual") => (99654, "Basic Annual", 1),
            ("basic", "annual_installments") => (99654, "Basic Annual Installments", 1),
            ("pro", "monthly") => (24770, "Pro", 2),
            ("pro", "annual") => (252654, "Pro Annual", 2),
            ("pro", "annual_installments") => (252654, "Pro Annual Installments", 2),
            ("advanced", "monthly") => (49770, "Advanced", 3),
            ("advanced", "annual") => (507654, "Advanced Annual", 3),
            ("advanced", "annual_installments") => (507654, "Advanced Annual Installments", 3),
            ("vip", "monthly") => (84770, "VIP", 4),
            ("vip", "annual") => (864654, "VIP Annual", 4),
            ("vip", "annual_installments") => (864654, "VIP Annual Installments", 4),
            ("fund", "monthly") => (149770, "Fund", 5),
            ("fund", "annual") => (1527654, "Fund Annual", 5),
            ("fund", "annual_installments") => (1527654, "Fund Annual Installments", 5),
            ("enterprise", _) => (0, "Enterprise", 6),
            _ => (0, "Starter", 0),
        },
        PricingRegion::MexicoMxn => match (tier, billing_period) {
            ("free", _) | ("starter", _) => (0, "Starter", 0),
            ("basic", "monthly") => (39700, "Basic", 1),
            ("basic", "annual") => (404940, "Basic Annual", 1),
            ("basic", "annual_installments") => (404940, "Basic Annual Installments", 1),
            ("pro", "monthly") => (99700, "Pro", 2),
            ("pro", "annual") => (1016940, "Pro Annual", 2),
            ("pro", "annual_installments") => (1016940, "Pro Annual Installments", 2),
            ("advanced", "monthly") => (199700, "Advanced", 3),
            ("advanced", "annual") => (2036940, "Advanced Annual", 3),
            ("advanced", "annual_installments") => (2036940, "Advanced Annual Installments", 3),
            ("vip", "monthly") => (349700, "VIP", 4),
            ("vip", "annual") => (3566940, "VIP Annual", 4),
            ("vip", "annual_installments") => (3566940, "VIP Annual Installments", 4),
            ("fund", "monthly") => (599700, "Fund", 5),
            ("fund", "annual") => (6116940, "Fund Annual", 5),
            ("fund", "annual_installments") => (6116940, "Fund Annual Installments", 5),
            ("enterprise", _) => (0, "Enterprise", 6),
            _ => (0, "Starter", 0),
        },
        PricingRegion::ColombiaCop => match (tier, billing_period) {
            ("free", _) | ("starter", _) => (0, "Starter", 0),
            ("basic", "monthly") => (97700, "Basic", 1),
            ("basic", "annual") => (996540, "Basic Annual", 1),
            ("basic", "annual_installments") => (996540, "Basic Annual Installments", 1),
            ("pro", "monthly") => (247700, "Pro", 2),
            ("pro", "annual") => (2526540, "Pro Annual", 2),
            ("pro", "annual_installments") => (2526540, "Pro Annual Installments", 2),
            ("advanced", "monthly") => (497700, "Advanced", 3),
            ("advanced", "annual") => (5076540, "Advanced Annual", 3),
            ("advanced", "annual_installments") => (5076540, "Advanced Annual Installments", 3),
            ("vip", "monthly") => (847700, "VIP", 4),
            ("vip", "annual") => (8646540, "VIP Annual", 4),
            ("vip", "annual_installments") => (8646540, "VIP Annual Installments", 4),
            ("fund", "monthly") => (1497700, "Fund", 5),
            ("fund", "annual") => (15276540, "Fund Annual", 5),
            ("fund", "annual_installments") => (15276540, "Fund Annual Installments", 5),
            ("enterprise", _) => (0, "Enterprise", 6),
            _ => (0, "Starter", 0),
        },
        PricingRegion::ChileClp => match (tier, billing_period) {
            ("free", _) | ("starter", _) => (0, "Starter", 0),
            ("basic", "monthly") => (18997, "Basic", 1),
            ("basic", "annual") => (193769, "Basic Annual", 1),
            ("basic", "annual_installments") => (193769, "Basic Annual Installments", 1),
            ("pro", "monthly") => (47997, "Pro", 2),
            ("pro", "annual") => (489569, "Pro Annual", 2),
            ("pro", "annual_installments") => (489569, "Pro Annual Installments", 2),
            ("advanced", "monthly") => (96997, "Advanced", 3),
            ("advanced", "annual") => (989369, "Advanced Annual", 3),
            ("advanced", "annual_installments") => (989369, "Advanced Annual Installments", 3),
            ("vip", "monthly") => (164997, "VIP", 4),
            ("vip", "annual") => (1682969, "VIP Annual", 4),
            ("vip", "annual_installments") => (1682969, "VIP Annual Installments", 4),
            ("fund", "monthly") => (289997, "Fund", 5),
            ("fund", "annual") => (2957969, "Fund Annual", 5),
            ("fund", "annual_installments") => (2957969, "Fund Annual Installments", 5),
            ("enterprise", _) => (0, "Enterprise", 6),
            _ => (0, "Starter", 0),
        },
        PricingRegion::PeruPen => get_tier_price(tier, billing_period),
        // CAD / EUR / AUD: display gate falls back to USD amounts; the
        // authoritative charge amount comes from the Stripe Price object
        // resolved via the localized env keys (see stripe_price_env_keys).
        PricingRegion::CanadaCad => get_tier_price(tier, billing_period),
        PricingRegion::EurozoneEur => get_tier_price(tier, billing_period),
        PricingRegion::AustraliaAud => get_tier_price(tier, billing_period),
        PricingRegion::ArgentinaUsd => match (tier, billing_period) {
            ("free", _) | ("starter", _) => (0, "Starter", 0),
            ("basic", "monthly") => (1770, "Basic", 1),
            ("basic", "annual") => (18054, "Basic Annual", 1),
            ("basic", "annual_installments") => (18054, "Basic Annual Installments", 1),
            ("pro", "monthly") => (4770, "Pro", 2),
            ("pro", "annual") => (48654, "Pro Annual", 2),
            ("pro", "annual_installments") => (48654, "Pro Annual Installments", 2),
            ("advanced", "monthly") => (9770, "Advanced", 3),
            ("advanced", "annual") => (99654, "Advanced Annual", 3),
            ("advanced", "annual_installments") => (99654, "Advanced Annual Installments", 3),
            ("vip", "monthly") => (16770, "VIP", 4),
            ("vip", "annual") => (171054, "VIP Annual", 4),
            ("vip", "annual_installments") => (171054, "VIP Annual Installments", 4),
            ("fund", "monthly") => (28770, "Fund", 5),
            ("fund", "annual") => (293454, "Fund Annual", 5),
            ("fund", "annual_installments") => (293454, "Fund Annual Installments", 5),
            ("enterprise", _) => (0, "Enterprise", 6),
            _ => (0, "Starter", 0),
        },
        PricingRegion::GlobalUsd => get_tier_price(tier, billing_period),
    }
}

async fn complete_zero_amount_checkout(
    success_url: &str,
    auth_service: &AuthService,
    bot_user_sync: Option<&BotUserSyncService>,
    request: &CreateCheckoutRequest,
    identity: &UserIdentity,
    reseller_checkout: Option<&ResellerCheckout>,
) -> Result<PaymentResponse, String> {
    let (tier_key, billing_period) = if let Some(reseller) = reseller_checkout {
        (reseller.tier.as_str(), reseller.billing_period.as_str())
    } else {
        (request.tier.as_str(), request.billing_period.as_str())
    };
    let (_, _, tier_number) = get_tier_price(tier_key, billing_period);

    auth_service
        .set_subscription_tier_by_email(&identity.email, tier_number, "stripe", Some(billing_period))
        .await
        .map_err(|err| format!("Failed to provision tier: {err}"))?;

    if let Some(sync) = bot_user_sync {
        sync.set_subscription_tier_by_email(&identity.email, tier_number)
            .await
            .map_err(|err| format!("Failed to sync tier to bot service: {err}"))?;
    }

    Ok(PaymentResponse {
        id: format!("free_checkout_{}", identity.user_id),
        url: success_url.to_string(),
        gateway: "internal".to_string(),
        crypto_invoice: None,
    })
}

fn stripe_price_env_keys(
    tier: &str,
    billing_period: &str,
    region: PricingRegion,
) -> Option<Vec<&'static str>> {
    let usd_key = match (tier, billing_period) {
        ("basic", "monthly") => "STRIPE_PRICE_BASIC_MONTHLY",
        ("basic", "annual") | ("basic", "annual_installments") => "STRIPE_PRICE_BASIC_YEARLY",
        ("pro", "monthly") => "STRIPE_PRICE_PRO_MONTHLY",
        ("pro", "annual") | ("pro", "annual_installments") => "STRIPE_PRICE_PRO_YEARLY",
        ("advanced", "monthly") => "STRIPE_PRICE_ADVANCED_MONTHLY",
        ("advanced", "annual") | ("advanced", "annual_installments") => {
            "STRIPE_PRICE_ADVANCED_YEARLY"
        }
        ("vip", "monthly") => "STRIPE_PRICE_VIP_MONTHLY",
        ("vip", "annual") | ("vip", "annual_installments") => "STRIPE_PRICE_VIP_YEARLY",
        ("fund", "monthly") => "STRIPE_PRICE_FUND_MONTHLY",
        ("fund", "annual") | ("fund", "annual_installments") => "STRIPE_PRICE_FUND_YEARLY",
        _ => return None,
    };

    let keys = match region {
        PricingRegion::BrazilBrl => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_BRL", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_BRL", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_BRL", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_BRL", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_BRL", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_BRL", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_BRL", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_BRL", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_BRL", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_BRL", usd_key]
            }
            _ => return None,
        },
        PricingRegion::MexicoMxn => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_MXN", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_MXN", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_MXN", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_MXN", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_MXN", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_MXN", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_MXN", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_MXN", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_MXN", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_MXN", usd_key]
            }
            _ => return None,
        },
        PricingRegion::ColombiaCop => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_COP", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_COP", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_COP", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_COP", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_COP", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_COP", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_COP", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_COP", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_COP", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_COP", usd_key]
            }
            _ => return None,
        },
        PricingRegion::ChileClp => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_CLP", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_CLP", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_CLP", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_CLP", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_CLP", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_CLP", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_CLP", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_CLP", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_CLP", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_CLP", usd_key]
            }
            _ => return None,
        },
        PricingRegion::PeruPen => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_PEN", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_PEN", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_PEN", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_PEN", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_PEN", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_PEN", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_PEN", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_PEN", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_PEN", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_PEN", usd_key]
            }
            _ => return None,
        },
        PricingRegion::ArgentinaUsd => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_AR", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_AR", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_AR", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_AR", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_AR", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_AR", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_AR", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_AR", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_AR", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_AR", usd_key]
            }
            _ => return None,
        },
        PricingRegion::CanadaCad => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_CAD", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_CAD", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_CAD", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_CAD", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_CAD", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_CAD", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_CAD", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_CAD", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_CAD", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_CAD", usd_key]
            }
            _ => return None,
        },
        PricingRegion::EurozoneEur => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_EUR", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_EUR", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_EUR", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_EUR", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_EUR", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_EUR", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_EUR", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_EUR", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_EUR", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_EUR", usd_key]
            }
            _ => return None,
        },
        PricingRegion::AustraliaAud => match (tier, billing_period) {
            ("basic", "monthly") => vec!["STRIPE_PRICE_BASIC_MONTHLY_AUD", usd_key],
            ("basic", "annual") | ("basic", "annual_installments") => {
                vec!["STRIPE_PRICE_BASIC_YEARLY_AUD", usd_key]
            }
            ("pro", "monthly") => vec!["STRIPE_PRICE_PRO_MONTHLY_AUD", usd_key],
            ("pro", "annual") | ("pro", "annual_installments") => {
                vec!["STRIPE_PRICE_PRO_YEARLY_AUD", usd_key]
            }
            ("advanced", "monthly") => vec!["STRIPE_PRICE_ADVANCED_MONTHLY_AUD", usd_key],
            ("advanced", "annual") | ("advanced", "annual_installments") => {
                vec!["STRIPE_PRICE_ADVANCED_YEARLY_AUD", usd_key]
            }
            ("vip", "monthly") => vec!["STRIPE_PRICE_VIP_MONTHLY_AUD", usd_key],
            ("vip", "annual") | ("vip", "annual_installments") => {
                vec!["STRIPE_PRICE_VIP_YEARLY_AUD", usd_key]
            }
            ("fund", "monthly") => vec!["STRIPE_PRICE_FUND_MONTHLY_AUD", usd_key],
            ("fund", "annual") | ("fund", "annual_installments") => {
                vec!["STRIPE_PRICE_FUND_YEARLY_AUD", usd_key]
            }
            _ => return None,
        },
        PricingRegion::GlobalUsd => vec![usd_key],
    };

    Some(keys)
}

fn resolve_stripe_price_id(
    tier: &str,
    billing_period: &str,
    region: PricingRegion,
) -> Result<String, StatusCode> {
    let env_keys =
        stripe_price_env_keys(tier, billing_period, region).ok_or(StatusCode::BAD_REQUEST)?;
    for env_key in env_keys {
        if let Ok(value) = std::env::var(env_key) {
            let trimmed = value.trim();
            if !trimmed.is_empty() && trimmed.starts_with("price_") {
                return Ok(trimmed.to_string());
            }
        }
    }
    Err(StatusCode::SERVICE_UNAVAILABLE)
}

async fn resolve_stripe_discount(
    stripe_service: &StripeService,
    coupon_service: &CouponService,
    coupon_code: Option<&str>,
    price_amount_cents: i64,
    tier: &str,
) -> Result<ResolvedStripeDiscount, StatusCode> {
    let Some(code) = coupon_code.and_then(normalize_coupon_code) else {
        return Ok(ResolvedStripeDiscount {
            promotion_code_id: None,
            code: None,
            percent_off: None,
            fully_discounted: false,
        });
    };

    // Local pre-check: reject expired / over-cap / wrong-tier coupons before
    // round-tripping to Stripe. Stripe also enforces these (we sync all three
    // constraints in sync_coupon_to_stripe), but doing it here keeps responses
    // fast and avoids a checkout session that Stripe would silently accept if
    // a coupon was edited locally without re-syncing.
    if let Some(local) = coupon_service
        .get_coupon(&code)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    {
        crate::coupons::validate_coupon_usage(&local, tier).map_err(map_coupon_error)?;
    }

    let mut params = ListPromotionCodes::new();
    params.active = Some(true);
    params.code = Some(&code);
    params.limit = Some(10);

    let promotion_codes = PromotionCode::list(&stripe_service.client, &params)
        .await
        .map_err(|err| {
            tracing::error!(
                "Stripe promotion code lookup failed for {}: {:?}",
                code,
                err
            );
            StatusCode::BAD_GATEWAY
        })?;

    let promotion_code = promotion_codes
        .data
        .into_iter()
        .find(|item| {
            item.active
                && item.code.eq_ignore_ascii_case(&code)
                && item.coupon.valid.unwrap_or(true)
        })
        .ok_or(StatusCode::BAD_REQUEST)?;

    let percent_off = promotion_code
        .coupon
        .percent_off
        .map(|value| value.round() as i32);
    let fully_discounted = percent_off.map(|value| value >= 100).unwrap_or(false)
        || promotion_code
            .coupon
            .amount_off
            .map(|value| value >= price_amount_cents)
            .unwrap_or(false);

    Ok(ResolvedStripeDiscount {
        promotion_code_id: Some(promotion_code.id.to_string()),
        code: Some(promotion_code.code),
        percent_off,
        fully_discounted,
    })
}

async fn resolve_stripe_checkout(
    stripe_service: &StripeService,
    coupon_service: &CouponService,
    request: &CreateCheckoutRequest,
    region: PricingRegion,
    reseller_checkout: Option<&ResellerCheckout>,
) -> Result<ResolvedStripeCheckout, StatusCode> {
    let (tier_key, billing_period) = if let Some(reseller) = reseller_checkout {
        (reseller.tier.as_str(), reseller.billing_period.as_str())
    } else {
        (request.tier.as_str(), request.billing_period.as_str())
    };

    let price_id = resolve_stripe_price_id(tier_key, billing_period, region)?;
    let price_id_typed = price_id
        .parse()
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let price = Price::retrieve(&stripe_service.client, &price_id_typed, &[])
        .await
        .map_err(|err| {
            tracing::error!("Stripe price lookup failed for {}: {:?}", price_id, err);
            StatusCode::BAD_GATEWAY
        })?;
    let price_amount_cents = price.unit_amount.ok_or(StatusCode::BAD_GATEWAY)?;
    let discount = resolve_stripe_discount(
        stripe_service,
        coupon_service,
        request.coupon_code.as_deref(),
        price_amount_cents,
        tier_key,
    )
    .await?;

    Ok(ResolvedStripeCheckout {
        price_id,
        product_id: price.product.map(|product| product.id().to_string()),
        price_amount_cents,
        currency: price.currency.unwrap_or(Currency::USD),
        discount,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GatewayKind {
    Stripe,
    Crypto,
    Performance,
}

#[derive(Debug, Clone)]
struct ResellerCheckout {
    reseller_id: String,
    link_id: String,
    price_cents: i64,
    tier: String,
    billing_period: String,
}

fn resolve_gateway(payment_method: Option<&str>) -> GatewayKind {
    match payment_method {
        Some("crypto") => GatewayKind::Crypto,
        Some("performance") => GatewayKind::Performance,
        _ => GatewayKind::Stripe,
    }
}

trait PaymentGateway {
    fn create_payment<'a>(
        &'a self,
        request: &'a CreateCheckoutRequest,
        coupon_service: &'a CouponService,
    ) -> BoxFuture<'a, Result<PaymentResponse, CryptoGatewayError>>;
}

struct StripeGateway {
    stripe_service: Arc<StripeService>,
}

impl StripeGateway {
    fn new(stripe_service: Arc<StripeService>) -> Self {
        Self { stripe_service }
    }
}

impl PaymentGateway for StripeGateway {
    fn create_payment<'a>(
        &'a self,
        request: &'a CreateCheckoutRequest,
        coupon_service: &'a CouponService,
    ) -> BoxFuture<'a, Result<PaymentResponse, CryptoGatewayError>> {
        Box::pin(async move {
            let (session_id, url) = stripe_create_checkout(
                &self.stripe_service,
                coupon_service,
                request,
                PricingRegion::GlobalUsd,
                None,
                None,
            )
            .await
            .map_err(|_| CryptoGatewayError::internal("Stripe checkout failed"))?;
            Ok(PaymentResponse {
                id: session_id,
                url,
                gateway: "stripe".to_string(),
                crypto_invoice: None,
            })
        })
    }
}

struct CryptoGatewayService {
    crypto_service: Arc<CryptoPaymentService>,
    base_url: String,
}

impl PaymentGateway for CryptoGatewayService {
    fn create_payment<'a>(
        &'a self,
        request: &'a CreateCheckoutRequest,
        coupon_service: &'a CouponService,
    ) -> BoxFuture<'a, Result<PaymentResponse, CryptoGatewayError>> {
        Box::pin(async move {
            let invoice = crypto_create_invoice(
                coupon_service,
                request,
                &self.crypto_service,
                &self.base_url,
                None,
                None,
            )
            .await?;
            Ok(PaymentResponse {
                id: invoice.invoice_id.clone(),
                url: invoice.payment_uri.clone(),
                gateway: "crypto".to_string(),
                crypto_invoice: Some(invoice),
            })
        })
    }
}

impl CryptoGatewayService {
    async fn create_payment_with_identity(
        &self,
        request: &CreateCheckoutRequest,
        coupon_service: &CouponService,
        identity: Option<&UserIdentity>,
        reseller_checkout: Option<&ResellerCheckout>,
    ) -> Result<PaymentResponse, CryptoGatewayError> {
        let invoice = crypto_create_invoice(
            coupon_service,
            request,
            &self.crypto_service,
            &self.base_url,
            identity,
            reseller_checkout,
        )
        .await?;
        Ok(PaymentResponse {
            id: invoice.invoice_id.clone(),
            url: invoice.payment_uri.clone(),
            gateway: "crypto".to_string(),
            crypto_invoice: Some(invoice),
        })
    }
}

async fn require_user_identity(
    auth_service: &AuthService,
    headers: &HeaderMap,
    _request: &CreateCheckoutRequest,
) -> Result<UserIdentity, StatusCode> {
    let token = extract_auth_token_from_headers(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)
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

async fn resolve_reseller_checkout(
    reseller_service: Option<&ResellerService>,
    auth_service: Option<&AuthService>,
    identity: Option<&UserIdentity>,
    request: Option<&CreateCheckoutRequest>,
    token: Option<&str>,
) -> Result<Option<ResellerCheckout>, StatusCode> {
    let Some(token) = token else {
        return Ok(None);
    };
    if let (Some(auth_service), Some(request)) = (auth_service, request) {
        ensure_reseller_target_eligible(auth_service, identity, request).await?;
    }
    let reseller_service = reseller_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let claims = reseller_service
        .validate_link_token(token)
        .await
        .map_err(|_| StatusCode::BAD_REQUEST)?;
    Ok(Some(ResellerCheckout {
        reseller_id: claims.sub,
        link_id: claims.link_id,
        price_cents: claims.price_cents,
        tier: claims.tier,
        billing_period: claims.billing_period,
    }))
}

async fn ensure_reseller_target_eligible(
    auth_service: &AuthService,
    identity: Option<&UserIdentity>,
    request: &CreateCheckoutRequest,
) -> Result<(), StatusCode> {
    let identity = identity.ok_or(StatusCode::UNAUTHORIZED)?;
    if identity.tier > 0 {
        return Err(StatusCode::CONFLICT);
    }

    if let Some(email) = request.user_email.as_deref() {
        if auth_service
            .user_has_active_subscription_by_email(email)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        {
            return Err(StatusCode::CONFLICT);
        }
    }

    Ok(())
}

pub async fn list_coupons(
    Extension(coupon_service): Extension<Arc<CouponService>>,
) -> Result<Json<Vec<Coupon>>, StatusCode> {
    let coupons = coupon_service
        .list_coupons()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(coupons))
}

pub async fn create_coupon(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Json(payload): Json<CouponUpsertRequest>,
) -> Result<Json<Coupon>, StatusCode> {
    let code = normalize_coupon_code(&payload.code).ok_or(StatusCode::BAD_REQUEST)?;
    let active = payload.active.unwrap_or(true);
    let coupon = coupon_service
        .upsert_coupon(
            &code,
            payload.discount_percent,
            active,
            payload.valid_until,
            payload.max_redemptions,
            payload.allowed_tiers.unwrap_or_default(),
        )
        .await
        .map_err(map_coupon_error)?;
    sync_coupon_to_stripe(stripe_service.as_deref(), &coupon).await?;
    Ok(Json(coupon))
}

pub async fn update_coupon(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Path(code): Path<String>,
    Json(payload): Json<CouponUpdateRequest>,
) -> Result<Json<Coupon>, StatusCode> {
    let code = normalize_coupon_code(&code).ok_or(StatusCode::BAD_REQUEST)?;
    let coupon = coupon_service
        .update_coupon(
            &code,
            payload.discount_percent,
            payload.active,
            payload.valid_until,
            payload.max_redemptions,
            payload.allowed_tiers,
        )
        .await
        .map_err(map_coupon_error)?;
    sync_coupon_to_stripe(stripe_service.as_deref(), &coupon).await?;
    Ok(Json(coupon))
}

pub async fn delete_coupon(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Path(code): Path<String>,
) -> Result<StatusCode, StatusCode> {
    let code = normalize_coupon_code(&code).ok_or(StatusCode::BAD_REQUEST)?;
    coupon_service
        .delete_coupon(&code)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    sync_deleted_coupon_to_stripe(stripe_service.as_deref(), &code).await?;
    Ok(StatusCode::NO_CONTENT)
}

fn get_tier_price(tier: &str, billing_period: &str) -> (i64, &'static str, i32) {
    match (tier, billing_period) {
        ("free", _) | ("starter", _) => (0, "Starter", 0),
        ("basic", "monthly") => (2770, "Basic", 1),
        ("basic", "annual") => (28254, "Basic Annual", 1), // $27.70 * 12 * 0.85 = $282.54
        ("basic", "annual_installments") => (28254, "Basic Annual Installments", 1),
        ("pro", "monthly") => (7770, "Pro", 2),
        ("pro", "annual") => (79254, "Pro Annual", 2), // $77.70 * 12 * 0.85 = $792.54
        ("pro", "annual_installments") => (79254, "Pro Annual Installments", 2),
        ("advanced", "monthly") => (14770, "Advanced", 3),
        ("advanced", "annual") => (150654, "Advanced Annual", 3), // $147.70 * 12 * 0.85 = $1,506.54
        ("advanced", "annual_installments") => (150654, "Advanced Annual Installments", 3),
        ("vip", "monthly") => (27770, "VIP", 4),
        ("vip", "annual") => (283254, "VIP Annual", 4), // $277.70 * 12 * 0.85 = $2,832.54
        ("vip", "annual_installments") => (283254, "VIP Annual Installments", 4),
        ("fund", "monthly") => (47770, "Fund", 5),
        ("fund", "annual") => (487254, "Fund Annual", 5), // $477.70 * 12 * 0.85 = $4,872.54
        ("fund", "annual_installments") => (487254, "Fund Annual Installments", 5),
        ("enterprise", _) => (0, "Enterprise", 6), // Custom pricing, handled separately
        _ => (0, "Starter", 0),
    }
}

pub async fn create_checkout_session(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Extension(_affiliate_service): Extension<Arc<AffiliateService>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(bot_user_sync): Extension<Option<Arc<BotUserSyncService>>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, StatusCode> {
    let stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let identity = require_user_identity(&auth_service, &headers, &request).await?;
    let pricing_region = detect_pricing_region(&headers, Some(&request));
    let reseller_checkout = resolve_reseller_checkout(
        Some(reseller_service.as_ref()),
        Some(auth_service.as_ref()),
        Some(&identity),
        Some(&request),
        request.reseller_token.as_deref(),
    )
    .await?;
    let resolved_checkout = resolve_stripe_checkout(
        &stripe_service,
        coupon_service.as_ref(),
        &request,
        pricing_region,
        reseller_checkout.as_ref(),
    )
    .await?;
    if resolved_checkout.discount.fully_discounted {
        let response = complete_zero_amount_checkout(
            &stripe_service.success_url,
            auth_service.as_ref(),
            bot_user_sync.as_deref(),
            &request,
            &identity,
            reseller_checkout.as_ref(),
        )
        .await
        .map_err(|err| {
            tracing::error!("Zero-amount checkout provisioning failed: {}", err);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
        return Ok(Json(CheckoutResponse {
            session_id: response.id,
            url: response.url,
        }));
    }
    let (session_id, url) = stripe_create_checkout(
        &stripe_service,
        coupon_service.as_ref(),
        &request,
        pricing_region,
        Some(&identity),
        reseller_checkout.as_ref(),
    )
    .await?;

    let response = CheckoutResponse { session_id, url };

    Ok(Json(response))
}

#[derive(Debug, Serialize)]
pub struct AnnualInstallmentStatusResponse {
    pub has_active_plan: bool,
    /// Unix seconds. None when no active annual_installments plan exists.
    pub commitment_end: Option<i64>,
    /// Unix seconds. Set iff cancellation has been requested.
    pub cancel_at: Option<i64>,
    pub cancellation_requested: bool,
}

/// Fetch the user's active `annual_installments` subscription, or None.
/// Returns the subscription id, its commitment_start unix seconds, and the
/// existing `cancel_at` (Some when cancellation already requested).
async fn find_annual_installment_subscription(
    auth_service: &AuthService,
    headers: &HeaderMap,
) -> Result<Option<(String, i64, Option<i64>, bool)>, StatusCode> {
    let token = extract_auth_token_from_headers(headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    let customer_search = stripe_api_get(
        "customers",
        &[
            ("email", identity.email.clone()),
            ("limit", "10".to_string()),
        ],
    )
    .await?;
    let customers = customer_search
        .get("data")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let Some(customer_id) = customers
        .iter()
        .find(|c| {
            c.get("email")
                .and_then(|v| v.as_str())
                .map(|e| e.eq_ignore_ascii_case(&identity.email))
                .unwrap_or(false)
        })
        .and_then(|c| c.get("id").and_then(|v| v.as_str()).map(str::to_string))
    else {
        return Ok(None);
    };

    let subs = stripe_api_get(
        "subscriptions",
        &[
            ("customer", customer_id),
            ("status", "all".to_string()),
            ("limit", "20".to_string()),
        ],
    )
    .await?;

    for sub in subs
        .get("data")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default()
    {
        let metadata = sub
            .get("metadata")
            .cloned()
            .unwrap_or(serde_json::json!({}));
        let billing_period = metadata
            .get("billing_period")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        if billing_period != "annual_installments" {
            continue;
        }
        let status = sub.get("status").and_then(|v| v.as_str()).unwrap_or("");
        if !matches!(status, "active" | "trialing" | "past_due") {
            continue;
        }
        let id = sub
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or(StatusCode::BAD_GATEWAY)?
            .to_string();
        let commitment_start = metadata
            .get("commitment_start_date")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<i64>().ok())
            .or_else(|| sub.get("start_date").and_then(|v| v.as_i64()))
            .ok_or(StatusCode::BAD_GATEWAY)?;
        let cancel_at = sub.get("cancel_at").and_then(|v| v.as_i64());
        let cancellation_requested = metadata
            .get("installment_cancel_requested")
            .and_then(|v| v.as_str())
            .map(|s| s == "true")
            .unwrap_or(false);
        return Ok(Some((
            id,
            commitment_start,
            cancel_at,
            cancellation_requested,
        )));
    }

    Ok(None)
}

/// Smallest 12-month boundary from `start_unix` that is strictly after `now`.
/// Used to find the end of the *current* commitment cycle, even if a renewal
/// has already happened (e.g. user cancels in month 14: returns start+24mo).
fn next_commitment_boundary(start_unix: i64, now: chrono::DateTime<chrono::Utc>) -> Option<i64> {
    let start = chrono::DateTime::<chrono::Utc>::from_timestamp(start_unix, 0)?;
    let mut boundary = start.checked_add_months(chrono::Months::new(12))?;
    while boundary <= now {
        boundary = boundary.checked_add_months(chrono::Months::new(12))?;
    }
    Some(boundary.timestamp())
}

pub async fn annual_installment_status(
    Extension(_stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<AnnualInstallmentStatusResponse>, StatusCode> {
    let Some((_id, start_unix, cancel_at, cancellation_requested)) =
        find_annual_installment_subscription(&auth_service, &headers).await?
    else {
        return Ok(Json(AnnualInstallmentStatusResponse {
            has_active_plan: false,
            commitment_end: None,
            cancel_at: None,
            cancellation_requested: false,
        }));
    };
    let commitment_end = next_commitment_boundary(start_unix, chrono::Utc::now());
    Ok(Json(AnnualInstallmentStatusResponse {
        has_active_plan: true,
        commitment_end,
        cancel_at,
        cancellation_requested,
    }))
}

/// Marks the user's annual_installments subscription to terminate at the end
/// of its current 12-month commitment cycle. Stripe will keep billing the
/// remaining monthly installments until then.
pub async fn cancel_annual_installments(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<AnnualInstallmentStatusResponse>, StatusCode> {
    let _stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let (sub_id, start_unix, _existing_cancel_at, _) =
        find_annual_installment_subscription(&auth_service, &headers)
            .await?
            .ok_or(StatusCode::NOT_FOUND)?;
    let cancel_at =
        next_commitment_boundary(start_unix, chrono::Utc::now()).ok_or(StatusCode::BAD_GATEWAY)?;

    stripe_api_post(
        &format!("subscriptions/{sub_id}"),
        &[
            ("cancel_at", cancel_at.to_string()),
            ("cancel_at_period_end", "false".to_string()),
            ("metadata[installment_cancel_requested]", "true".to_string()),
        ],
    )
    .await?;

    Ok(Json(AnnualInstallmentStatusResponse {
        has_active_plan: true,
        commitment_end: Some(cancel_at),
        cancel_at: Some(cancel_at),
        cancellation_requested: true,
    }))
}

/// Clears a pending cancellation so the subscription resumes auto-renewing.
/// Only meaningful while the cycle being canceled has not yet ended.
pub async fn resume_annual_installments(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<Json<AnnualInstallmentStatusResponse>, StatusCode> {
    let _stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let (sub_id, start_unix, _, _) = find_annual_installment_subscription(&auth_service, &headers)
        .await?
        .ok_or(StatusCode::NOT_FOUND)?;

    // Stripe's form encoding has no native "set field to null". The empty
    // string clears `cancel_at` on the subscription endpoint.
    stripe_api_post(
        &format!("subscriptions/{sub_id}"),
        &[
            ("cancel_at", "".to_string()),
            (
                "metadata[installment_cancel_requested]",
                "false".to_string(),
            ),
        ],
    )
    .await?;

    let commitment_end = next_commitment_boundary(start_unix, chrono::Utc::now());
    Ok(Json(AnnualInstallmentStatusResponse {
        has_active_plan: true,
        commitment_end,
        cancel_at: None,
        cancellation_requested: false,
    }))
}

pub async fn create_billing_portal_session(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, StatusCode> {
    let stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    let token = extract_auth_token_from_headers(&headers).ok_or(StatusCode::UNAUTHORIZED)?;
    let identity = auth_service
        .get_user_identity(&token)
        .await
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    let mut customer_params = ListCustomers::new();
    customer_params.email = Some(&identity.email);
    customer_params.limit = Some(10);
    let customers = Customer::list(&stripe_service.client, &customer_params)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let customer = customers
        .data
        .into_iter()
        .find(|customer| customer.email.as_deref() == Some(identity.email.as_str()))
        .ok_or(StatusCode::NOT_FOUND)?;

    let mut params = CreateBillingPortalSession::new(customer.id);
    let return_url = format!(
        "{}/en-us/profile",
        stripe_service.app_base_url.trim_end_matches('/')
    );
    params.return_url = Some(&return_url);
    let session = BillingPortalSession::create(&stripe_service.client, params)
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;

    Ok(Json(BillingPortalResponse { url: session.url }))
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WebhookEvent {
    pub event_type: String,
    pub customer_id: Option<String>,
    pub subscription_id: Option<String>,
    pub tier: Option<i32>,
}

pub async fn handle_webhook(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(affiliate_service): Extension<Arc<AffiliateService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    Extension(notification_service): Extension<
        Arc<crate::notification_service::NotificationService>,
    >,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(bot_user_sync): Extension<Option<Arc<BotUserSyncService>>>,
    Extension(business_metrics): Extension<Arc<BusinessMetricsService>>,
    headers: axum::http::HeaderMap,
    body: String,
) -> Result<impl IntoResponse, StatusCode> {
    let stripe_service = stripe_service.ok_or(StatusCode::SERVICE_UNAVAILABLE)?;

    let signature = headers
        .get("stripe-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::BAD_REQUEST)?;

    let event = Webhook::construct_event(&body, signature, &stripe_service.webhook_secret)
        .map_err(|e| {
            tracing::error!("Webhook validation error: {:?}", e);
            StatusCode::BAD_REQUEST
        })?;

    // Stripe retries webhooks on non-2xx responses; claim the event_id so side-effects
    // (tier provisioning, emails, affiliate payouts) run at most once per event.
    let event_id = event.id.to_string();
    let claimed = business_metrics
        .try_claim_webhook_event(&event_id)
        .await
        .map_err(|err| {
            tracing::error!("Failed to claim Stripe webhook event {}: {}", event_id, err);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;
    if !claimed {
        tracing::info!("Skipping duplicate Stripe webhook event: {}", event_id);
        return Ok(StatusCode::OK);
    }

    let event_month = month_from_unix(event.created);
    let outcome: Result<StatusCode, StatusCode> = async {
        match event.type_ {
            EventType::CheckoutSessionCompleted => {
                if let EventObject::CheckoutSession(session) = event.data.object {
                    let checkout_kind = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("checkout_kind"))
                        .map(|v| v.as_str())
                        .unwrap_or_default();
                    if checkout_kind == "reseller_bulk_purchase" {
                        let session_id = session.id.to_string();
                        let amount_cents = session.amount_total.unwrap_or(0);
                        if let Err(err) = reseller_service
                            .finalize_purchase_session(&session_id, amount_cents)
                            .await
                        {
                            tracing::error!(
                                "Failed to finalize reseller bulk purchase session {}: {}",
                                session_id,
                                err
                            );
                        }
                        return Ok(StatusCode::OK);
                    }

                    // For customer subscriptions via a reseller link, consume the credit
                    // and record the initial sale at checkout time rather than waiting for
                    // the first InvoicePaid event. record_subscription_payment is idempotent
                    // via mark_subscription_if_new, so a duplicate call from InvoicePaid is safe.
                    let reseller_id_from_session = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("reseller_id"))
                        .map(|s| s.to_string())
                        .filter(|s| !s.is_empty());
                    if let Some(reseller_id) = reseller_id_from_session.as_ref() {
                        let link_id = session
                            .metadata
                            .as_ref()
                            .and_then(|m| m.get("reseller_link_id"))
                            .and_then(|value| Uuid::parse_str(value).ok());
                        let amount_cents = session.amount_total.unwrap_or(0);
                        let user_email = session
                            .customer_details
                            .as_ref()
                            .and_then(|d| d.email.clone())
                            .or_else(|| {
                                session
                                    .metadata
                                    .as_ref()
                                    .and_then(|m| m.get("user_email").cloned())
                                    .filter(|value| !value.is_empty())
                            });
                        let subscription_ref =
                            session.subscription.as_ref().map(|s| s.id().to_string());
                        if let Err(err) = reseller_service
                            .record_subscription_payment(
                                reseller_id,
                                link_id,
                                amount_cents,
                                user_email,
                                subscription_ref,
                            )
                            .await
                        {
                            tracing::error!(
                                "Failed to record reseller sale on checkout for {}: {}",
                                reseller_id,
                                err
                            );
                        }
                    }

                    let tier = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("tier"))
                        .and_then(|t| t.parse::<i32>().ok())
                        .unwrap_or(0);

                    let customer_id = session.customer.as_ref().map(|c| format!("{:?}", c));
                    let subscription_id = session.subscription.as_ref().map(|s| format!("{:?}", s));
                    let subscription_id_for_update =
                        session.subscription.as_ref().map(|s| s.id().to_string());
                    let customer_email = session
                        .customer_details
                        .as_ref()
                        .and_then(|d| d.email.clone())
                        .or_else(|| {
                            session
                                .metadata
                                .as_ref()
                                .and_then(|m| m.get("user_email").cloned())
                                .filter(|value| !value.is_empty())
                        });

                    if let Some(email) = customer_email.clone() {
                        if let Err(err) = auth_service
                            .set_subscription_tier_by_email(&email, tier, "stripe", None)
                            .await
                        {
                            tracing::error!("auth tier provisioning failed for {}: {}", email, err);
                            return Err(StatusCode::INTERNAL_SERVER_ERROR);
                        }
                        if let Some(sync) = bot_user_sync.as_ref() {
                            if let Err(err) =
                                sync.set_subscription_tier_by_email(&email, tier).await
                            {
                                tracing::error!(
                                    "bot tier provisioning failed for {}: {}",
                                    email,
                                    err
                                );
                                return Err(StatusCode::INTERNAL_SERVER_ERROR);
                            }
                        }

                        let tier_name = session
                            .metadata
                            .as_ref()
                            .and_then(|m| m.get("tier_name"))
                            .map(|s| s.as_str())
                            .unwrap_or("EpochalQuant Plan");
                        let billing_period = session
                            .metadata
                            .as_ref()
                            .and_then(|m| m.get("billing_period"))
                            .map(|s| s.as_str())
                            .unwrap_or("monthly");
                        let coupon_code = session
                            .metadata
                            .as_ref()
                            .and_then(|m| m.get("coupon_code"))
                            .map(|s| s.as_str());
                        let coupon_percent = session
                            .metadata
                            .as_ref()
                            .and_then(|m| m.get("coupon_discount_percent"))
                            .and_then(|s| s.parse::<i32>().ok());

                        if let Err(err) = email_service
                            .send_subscription_confirmation_email(
                                &email,
                                tier_name,
                                billing_period,
                                session.amount_total,
                                coupon_code,
                                coupon_percent,
                            )
                            .await
                        {
                            tracing::warn!("subscription email failed: {}", err);
                        }
                        let _ = notification_service
                            .notify_plan_upgraded_by_email(
                                &email,
                                tier_name,
                                billing_period,
                                session.amount_total,
                                email_service.as_ref(),
                            )
                            .await;

                        if let Ok(converted) =
                            auth_service.mark_trial_converted_by_email(&email).await
                        {
                            if converted {
                                let mut trial_delta = MetricsDelta::default();
                                trial_delta.trials_converted = 1;
                                let _ = business_metrics
                                    .apply_delta(
                                        &format!("trial_converted:{}", event.id),
                                        &event_month,
                                        trial_delta,
                                    )
                                    .await;
                            }
                        }
                    }

                    let annual_installment_plan = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("annual_installment_plan"))
                        .map(|value| value == "true")
                        .unwrap_or(false);
                    if annual_installment_plan {
                        // Stamp commitment_start_date onto the subscription metadata
                        // so the cancel-renewal endpoint can compute the next
                        // 12-month boundary later. We do not set cancel_at here:
                        // by default the plan auto-renews in 12-month commitment
                        // cycles, and the user opts out via the cancel endpoint.
                        if let Some(subscription_id) = subscription_id_for_update.as_ref() {
                            let subscription_id_typed = subscription_id
                                .parse()
                                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                            let subscription = Subscription::retrieve(
                                &stripe_service.client,
                                &subscription_id_typed,
                                &[],
                            )
                            .await
                            .map_err(|err| {
                                tracing::error!(
                                    "Failed to retrieve annual installment subscription {}: {:?}",
                                    subscription_id,
                                    err
                                );
                                StatusCode::BAD_GATEWAY
                            })?;
                            let mut metadata = subscription.metadata.clone();
                            metadata.insert(
                                "commitment_start_date".to_string(),
                                subscription.start_date.to_string(),
                            );
                            let mut update = UpdateSubscription::new();
                            update.metadata = Some(metadata);
                            Subscription::update(
                                &stripe_service.client,
                                &subscription_id_typed,
                                update,
                            )
                            .await
                            .map_err(|err| {
                                tracing::error!(
                                    "Failed to stamp commitment_start_date on {}: {:?}",
                                    subscription_id,
                                    err
                                );
                                StatusCode::BAD_GATEWAY
                            })?;
                        }
                    }

                    let webhook_event = WebhookEvent {
                        event_type: "checkout.session.completed".to_string(),
                        customer_id,
                        subscription_id,
                        tier: Some(tier),
                    };

                    let tier_label = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("tier_name"))
                        .map(|s| s.as_str())
                        .unwrap_or("Unknown")
                        .to_string();
                    let billing_period = session
                        .metadata
                        .as_ref()
                        .and_then(|m| m.get("billing_period"))
                        .map(|s| s.as_str())
                        .unwrap_or("monthly");
                    let amount_cents = session.amount_total.unwrap_or(0);
                    let monthly_amount =
                        if billing_period == "annual" || billing_period == "annual_installments" {
                            (amount_cents as f64 / 100.0) / 12.0
                        } else {
                            amount_cents as f64 / 100.0
                        };
                    let mut delta = MetricsDelta::default();
                    delta.new_subscriptions = 1;
                    delta.active_subscriptions = 1;
                    delta.mrr = monthly_amount;
                    delta.arr = monthly_amount * 12.0;
                    delta.tier_purchases.insert(tier_label, 1);

                    let _ = business_metrics
                        .apply_delta(&event.id, &event_month, delta)
                        .await;

                    tracing::info!("Payment successful for tier {}: {:?}", tier, webhook_event);
                }
            }
            EventType::InvoicePaid | EventType::InvoicePaymentSucceeded => {
                if let EventObject::Invoice(invoice) = event.data.object {
                    let amount = invoice.amount_paid.or(invoice.total).unwrap_or(0);
                    let customer_email = invoice.customer_email.clone();
                    let subscription_id = invoice.subscription.as_ref().map(|s| format!("{:?}", s));
                    let tier_label = invoice
                        .subscription_details
                        .as_ref()
                        .and_then(|details| details.metadata.as_ref())
                        .and_then(|metadata| metadata.get("tier_name").cloned())
                        .filter(|value| !value.is_empty())
                        .or_else(|| {
                            invoice
                                .metadata
                                .as_ref()
                                .and_then(|metadata| metadata.get("tier_name").cloned())
                                .filter(|value| !value.is_empty())
                        });
                    let affiliate_from_metadata = invoice
                        .subscription_details
                        .as_ref()
                        .and_then(|details| details.metadata.as_ref())
                        .and_then(|metadata| metadata.get("affiliate_address").cloned())
                        .filter(|value| !value.is_empty())
                        .or_else(|| {
                            invoice
                                .metadata
                                .as_ref()
                                .and_then(|metadata| metadata.get("affiliate_address").cloned())
                                .filter(|value| !value.is_empty())
                        });

                    let primary_affiliate = if let Some(address) = affiliate_from_metadata {
                        Some(address)
                    } else if let Some(email) = customer_email.clone() {
                        affiliate_service
                            .find_affiliate_for_email(&email)
                            .await
                            .map(|attr| attr.affiliate_address)
                    } else {
                        None
                    };

                    if let Err(err) = record_affiliate_commissions(
                        affiliate_service.as_ref(),
                        primary_affiliate,
                        amount,
                        "subscription_recurring",
                        customer_email.clone(),
                        subscription_id.clone(),
                    )
                    .await
                    {
                        tracing::error!(
                            "Failed to record affiliate commissions on InvoicePaid: {}",
                            err
                        );
                    }

                    let reseller_from_metadata = invoice
                        .subscription_details
                        .as_ref()
                        .and_then(|details| details.metadata.as_ref())
                        .and_then(|metadata| metadata.get("reseller_id").cloned())
                        .filter(|value| !value.is_empty())
                        .or_else(|| {
                            invoice
                                .metadata
                                .as_ref()
                                .and_then(|metadata| metadata.get("reseller_id").cloned())
                                .filter(|value| !value.is_empty())
                        });

                    if let Some(reseller_id) = reseller_from_metadata {
                        let link_id = invoice
                            .subscription_details
                            .as_ref()
                            .and_then(|details| details.metadata.as_ref())
                            .and_then(|metadata| metadata.get("reseller_link_id").cloned())
                            .or_else(|| {
                                invoice
                                    .metadata
                                    .as_ref()
                                    .and_then(|metadata| metadata.get("reseller_link_id").cloned())
                            })
                            .and_then(|value| Uuid::parse_str(&value).ok());
                        if let Err(err) = reseller_service
                            .record_subscription_payment(
                                &reseller_id,
                                link_id,
                                amount,
                                customer_email.clone(),
                                subscription_id.clone(),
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

                    let mut delta = MetricsDelta::default();
                    let amount_dollars = amount as f64 / 100.0;
                    delta.revenue_gross = amount_dollars;
                    delta.revenue_net = amount_dollars;
                    if let Some(tier_name) = tier_label {
                        delta.tier_purchases.insert(tier_name, 1);
                    }
                    let _ = business_metrics
                        .apply_delta(&event.id, &event_month, delta)
                        .await;
                }
            }
            EventType::CustomerSubscriptionDeleted => {
                if let EventObject::Subscription(subscription) = event.data.object {
                    tracing::info!("Subscription cancelled: {:?}", subscription.id);
                    if let Some(email) = subscription
                        .metadata
                        .get("user_email")
                        .filter(|value| !value.is_empty())
                    {
                        if let Err(err) = auth_service
                            .set_subscription_tier_by_email(email, 0, "stripe", None)
                            .await
                        {
                            tracing::error!("auth tier rollback failed for {}: {}", email, err);
                            return Err(StatusCode::INTERNAL_SERVER_ERROR);
                        }
                        if let Some(sync) = bot_user_sync.as_ref() {
                            if let Err(err) = sync.set_subscription_tier_by_email(email, 0).await {
                                tracing::error!("bot tier rollback failed for {}: {}", email, err);
                                return Err(StatusCode::INTERNAL_SERVER_ERROR);
                            }
                        }
                    }
                    let mut delta = MetricsDelta::default();
                    delta.active_subscriptions = -1;
                    delta.canceled_subscriptions = 1;
                    if let Some(monthly_amount) =
                        monthly_amount_from_metadata(&subscription.metadata)
                    {
                        delta.mrr = -monthly_amount;
                        delta.arr = -monthly_amount * 12.0;
                    }
                    let _ = business_metrics
                        .apply_delta(&event.id, &event_month, delta)
                        .await;
                }
            }
            EventType::CustomerSubscriptionUpdated => {
                if let EventObject::Subscription(subscription) = event.data.object {
                    let current_status = format!("{:?}", subscription.status).to_lowercase();
                    let previous_status = event
                        .data
                        .previous_attributes
                        .as_ref()
                        .and_then(|value| value.get("status"))
                        .and_then(|value| value.as_str())
                        .map(|value| value.to_lowercase());
                    if current_status == "active" {
                        if matches!(
                            previous_status.as_deref(),
                            Some("canceled") | Some("unpaid") | Some("past_due") | Some("paused")
                        ) {
                            let mut delta = MetricsDelta::default();
                            delta.active_subscriptions = 1;
                            delta.reactivated_subscriptions = 1;
                            if let Some(monthly_amount) =
                                monthly_amount_from_metadata(&subscription.metadata)
                            {
                                delta.mrr = monthly_amount;
                                delta.arr = monthly_amount * 12.0;
                            }
                            let event_id = format!("subscription_reactivated:{}", event.id);
                            let _ = business_metrics
                                .apply_delta(&event_id, &event_month, delta)
                                .await;
                        }
                    }
                }
            }
            EventType::ChargeRefunded => {
                if let EventObject::Charge(charge) = event.data.object {
                    let refunded = charge.amount_refunded;
                    if refunded > 0 {
                        let mut delta = MetricsDelta::default();
                        let amount_dollars = refunded as f64 / 100.0;
                        delta.refunds = amount_dollars;
                        delta.revenue_net = -amount_dollars;
                        let monthly_amount = monthly_amount_from_metadata(&charge.metadata)
                            .unwrap_or(amount_dollars);
                        delta.mrr = -monthly_amount;
                        delta.arr = -monthly_amount * 12.0;
                        let _ = business_metrics
                            .apply_delta(&event.id, &event_month, delta)
                            .await;
                    }

                    // Downgrade access on a FULL refund. Partial refunds keep
                    // access (service was partly paid for). Subscription refunds
                    // usually also emit CustomerSubscriptionDeleted (which
                    // downgrades); this covers one-time/standalone refunds. Set
                    // tier 0 — idempotent. Email is resolved from checkout
                    // metadata, then the receipt/billing email.
                    if charge.refunded {
                        let email = charge
                            .metadata
                            .get("user_email")
                            .filter(|v| !v.is_empty())
                            .cloned()
                            .or_else(|| charge.receipt_email.clone())
                            .or_else(|| charge.billing_details.email.clone())
                            .filter(|v| !v.is_empty());
                        match email {
                            Some(email) => {
                                if let Err(err) = auth_service
                                    .set_subscription_tier_by_email(&email, 0, "stripe", None)
                                    .await
                                {
                                    tracing::error!(
                                        "refund: tier downgrade failed for {} (charge {}): {}",
                                        email,
                                        charge.id,
                                        err
                                    );
                                    return Err(StatusCode::INTERNAL_SERVER_ERROR);
                                }
                                tracing::info!(
                                    "refund: downgraded {} to tier 0 (full refund, charge {})",
                                    email,
                                    charge.id
                                );
                                if let Some(sync) = bot_user_sync.as_ref() {
                                    if let Err(err) =
                                        sync.set_subscription_tier_by_email(&email, 0).await
                                    {
                                        tracing::error!(
                                            "refund: bot tier downgrade failed for {} (charge {}): {}",
                                            email,
                                            charge.id,
                                            err
                                        );
                                        return Err(StatusCode::INTERNAL_SERVER_ERROR);
                                    }
                                }
                            }
                            None => tracing::warn!(
                                "refund: full refund on charge {} but no email found to downgrade; manual review needed",
                                charge.id
                            ),
                        }
                    }
                }
            }
            EventType::ChargeDisputeCreated => {
                if let EventObject::Dispute(dispute) = event.data.object {
                    let amount = dispute.amount;
                    if amount > 0 {
                        let mut delta = MetricsDelta::default();
                        let amount_dollars = amount as f64 / 100.0;
                        delta.chargebacks = amount_dollars;
                        delta.revenue_net = -amount_dollars;
                        let monthly_amount = monthly_amount_from_metadata(&dispute.metadata)
                            .unwrap_or(amount_dollars);
                        delta.mrr = -monthly_amount;
                        delta.arr = -monthly_amount * 12.0;
                        let _ = business_metrics
                            .apply_delta(&event.id, &event_month, delta)
                            .await;
                    }

                    // A chargeback is a strong revoke signal — downgrade access.
                    // Dispute objects carry no account email, so resolve it from
                    // the dispute metadata, else fetch the disputed charge from
                    // Stripe and read its checkout/receipt/billing email.
                    let charge_id = dispute.charge.id();
                    let email = match dispute
                        .metadata
                        .get("user_email")
                        .filter(|v| !v.is_empty())
                        .cloned()
                    {
                        Some(e) => Some(e),
                        None => match Charge::retrieve(&stripe_service.client, &charge_id, &[]).await
                        {
                            Ok(charge) => charge
                                .metadata
                                .get("user_email")
                                .filter(|v| !v.is_empty())
                                .cloned()
                                .or_else(|| charge.receipt_email.clone())
                                .or_else(|| charge.billing_details.email.clone())
                                .filter(|v| !v.is_empty()),
                            Err(err) => {
                                tracing::error!(
                                    "dispute: failed to retrieve charge {} (dispute {}): {}",
                                    charge_id,
                                    dispute.id,
                                    err
                                );
                                None
                            }
                        },
                    };
                    match email {
                        Some(email) => {
                            // Preserve the prior tier so it can be reinstated if
                            // the chargeback is later won (charge.dispute.closed).
                            if let Err(err) = auth_service
                                .revoke_tier_preserving_restore(&email)
                                .await
                            {
                                tracing::error!(
                                    "dispute: tier downgrade failed for {} (dispute {}): {}",
                                    email,
                                    dispute.id,
                                    err
                                );
                                return Err(StatusCode::INTERNAL_SERVER_ERROR);
                            }
                            tracing::info!(
                                "dispute: downgraded {} to tier 0 (chargeback, dispute {})",
                                email,
                                dispute.id
                            );
                            if let Some(sync) = bot_user_sync.as_ref() {
                                if let Err(err) =
                                    sync.set_subscription_tier_by_email(&email, 0).await
                                {
                                    tracing::error!(
                                        "dispute: bot tier downgrade failed for {} (dispute {}): {}",
                                        email,
                                        dispute.id,
                                        err
                                    );
                                    return Err(StatusCode::INTERNAL_SERVER_ERROR);
                                }
                            }
                        }
                        None => tracing::warn!(
                            "dispute: chargeback on dispute {} but no email found to downgrade; manual review needed",
                            dispute.id
                        ),
                    }
                }
            }
            EventType::ChargeDisputeClosed => {
                if let EventObject::Dispute(dispute) = event.data.object {
                    // Reinstate access only when the chargeback was WON — undo
                    // the revoke from dispute.created. A lost dispute leaves the
                    // user at tier 0.
                    if matches!(dispute.status, DisputeStatus::Won) {
                        let charge_id = dispute.charge.id();
                        let email = match dispute
                            .metadata
                            .get("user_email")
                            .filter(|v| !v.is_empty())
                            .cloned()
                        {
                            Some(e) => Some(e),
                            None => match Charge::retrieve(&stripe_service.client, &charge_id, &[])
                                .await
                            {
                                Ok(charge) => charge
                                    .metadata
                                    .get("user_email")
                                    .filter(|v| !v.is_empty())
                                    .cloned()
                                    .or_else(|| charge.receipt_email.clone())
                                    .or_else(|| charge.billing_details.email.clone())
                                    .filter(|v| !v.is_empty()),
                                Err(err) => {
                                    tracing::error!(
                                        "dispute won: failed to retrieve charge {} (dispute {}): {}",
                                        charge_id,
                                        dispute.id,
                                        err
                                    );
                                    None
                                }
                            },
                        };
                        match email {
                            Some(email) => match auth_service
                                .restore_tier_after_dispute(&email)
                                .await
                            {
                                Ok(Some(tier)) => {
                                    tracing::info!(
                                        "dispute won: restored {} to tier {} (dispute {})",
                                        email,
                                        tier,
                                        dispute.id
                                    );
                                    if let Some(sync) = bot_user_sync.as_ref() {
                                        if let Err(err) =
                                            sync.set_subscription_tier_by_email(&email, tier).await
                                        {
                                            tracing::error!(
                                                "dispute won: bot tier restore failed for {} (dispute {}): {}",
                                                email,
                                                dispute.id,
                                                err
                                            );
                                            return Err(StatusCode::INTERNAL_SERVER_ERROR);
                                        }
                                    }
                                }
                                Ok(None) => tracing::info!(
                                    "dispute won: nothing pending to restore for {} (dispute {})",
                                    email,
                                    dispute.id
                                ),
                                Err(err) => {
                                    tracing::error!(
                                        "dispute won: tier restore failed for {} (dispute {}): {}",
                                        email,
                                        dispute.id,
                                        err
                                    );
                                    return Err(StatusCode::INTERNAL_SERVER_ERROR);
                                }
                            },
                            None => tracing::warn!(
                                "dispute won: dispute {} but no email found to restore; manual review needed",
                                dispute.id
                            ),
                        }
                    } else {
                        tracing::info!(
                            "dispute closed (status {:?}) for dispute {}; access stays revoked",
                            dispute.status,
                            dispute.id
                        );
                    }
                }
            }
            _ => {
                tracing::info!("Unhandled event type: {:?}", event.type_);
            }
        }

        Ok(StatusCode::OK)
    }
    .await;

    if outcome.is_err() {
        // Release the claim so Stripe's retry can re-process the event.
        if let Err(err) = business_metrics.release_webhook_event(&event_id).await {
            tracing::error!(
                "Failed to release Stripe webhook event {} after processing error: {}",
                event_id,
                err
            );
        }
    }

    outcome
}

fn month_from_unix(timestamp: i64) -> String {
    let dt = chrono::DateTime::<chrono::Utc>::from_timestamp(timestamp, 0)
        .unwrap_or_else(chrono::Utc::now);
    format!("{:04}-{:02}", dt.year(), dt.month())
}

fn tier_key_from_number(tier: i32) -> Option<&'static str> {
    match tier {
        0 => Some("starter"),
        1 => Some("basic"),
        2 => Some("pro"),
        3 => Some("advanced"),
        4 => Some("vip"),
        5 => Some("enterprise"),
        _ => None,
    }
}

fn monthly_amount_from_metadata(metadata: &HashMap<String, String>) -> Option<f64> {
    if let Some(value) = metadata.get("monthly_amount_decimal") {
        if let Ok(parsed) = value.parse::<f64>() {
            if parsed > 0.0 {
                return Some(parsed);
            }
        }
    }
    let billing_period = metadata.get("billing_period")?.as_str();
    let tier_number = metadata.get("tier")?.parse::<i32>().ok()?;
    let tier_key = tier_key_from_number(tier_number)?;
    let (amount_cents, _, _) = get_tier_price(tier_key, billing_period);
    if amount_cents <= 0 {
        return None;
    }
    let amount_dollars = amount_cents as f64 / 100.0;
    let monthly = if billing_period == "annual" || billing_period == "annual_installments" {
        amount_dollars / 12.0
    } else {
        amount_dollars
    };
    Some(monthly)
}

pub async fn create_crypto_invoice(
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Extension(crypto_service): Extension<Arc<CryptoPaymentService>>,
    Extension(base_url): Extension<String>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, CryptoGatewayError> {
    let identity = require_user_identity(&auth_service, &headers, &request)
        .await
        .map_err(|_| CryptoGatewayError::bad_request("Authentication required"))?;
    let reseller_checkout = resolve_reseller_checkout(
        Some(reseller_service.as_ref()),
        Some(auth_service.as_ref()),
        Some(&identity),
        Some(&request),
        request.reseller_token.as_deref(),
    )
    .await
    .map_err(|_| CryptoGatewayError::bad_request("Invalid reseller link"))?;
    let invoice = crypto_create_invoice(
        &coupon_service,
        &request,
        &crypto_service,
        &base_url,
        Some(&identity),
        reseller_checkout.as_ref(),
    )
    .await?;

    Ok(Json(invoice))
}

pub async fn create_payment(
    Extension(stripe_service): Extension<Option<Arc<StripeService>>>,
    Extension(coupon_service): Extension<Arc<CouponService>>,
    Extension(crypto_service): Extension<Arc<CryptoPaymentService>>,
    Extension(base_url): Extension<String>,
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(bot_user_sync): Extension<Option<Arc<BotUserSyncService>>>,
    Extension(reseller_service): Extension<Arc<ResellerService>>,
    headers: HeaderMap,
    Json(request): Json<CreateCheckoutRequest>,
) -> Result<impl IntoResponse, CryptoGatewayError> {
    let identity = require_user_identity(&auth_service, &headers, &request)
        .await
        .map_err(|_| CryptoGatewayError::bad_request("Authentication required"))?;
    let pricing_region = detect_pricing_region(&headers, Some(&request));
    let reseller_checkout = resolve_reseller_checkout(
        Some(reseller_service.as_ref()),
        Some(auth_service.as_ref()),
        Some(&identity),
        Some(&request),
        request.reseller_token.as_deref(),
    )
    .await
    .map_err(|_| CryptoGatewayError::bad_request("Invalid reseller link"))?;
    let gateway = resolve_gateway(request.payment_method.as_deref());
    let response = match gateway {
        GatewayKind::Stripe => {
            let stripe_service = stripe_service
                .ok_or_else(|| CryptoGatewayError::service_unavailable("Stripe not configured"))?;
            let resolved_checkout = resolve_stripe_checkout(
                stripe_service.as_ref(),
                coupon_service.as_ref(),
                &request,
                pricing_region,
                reseller_checkout.as_ref(),
            )
            .await
            .map_err(|status| match status {
                StatusCode::BAD_REQUEST => {
                    CryptoGatewayError::bad_request("Invalid Stripe price or promotion code")
                }
                StatusCode::SERVICE_UNAVAILABLE => CryptoGatewayError::service_unavailable(
                    "Card payments are temporarily unavailable for this plan. Please use crypto, choose performance billing, or contact support.",
                ),
                _ => CryptoGatewayError::internal("Failed to prepare Stripe checkout"),
            })?;
            if resolved_checkout.discount.fully_discounted {
                let response = complete_zero_amount_checkout(
                    &stripe_service.success_url,
                    auth_service.as_ref(),
                    bot_user_sync.as_deref(),
                    &request,
                    &identity,
                    reseller_checkout.as_ref(),
                )
                .await
                .map_err(CryptoGatewayError::internal)?;
                return Ok(Json(response));
            }
            let gateway = StripeGateway::new(stripe_service);
            let (session_id, url) = stripe_create_checkout(
                &gateway.stripe_service,
                coupon_service.as_ref(),
                &request,
                pricing_region,
                Some(&identity),
                reseller_checkout.as_ref(),
            )
            .await
            .map_err(|_| CryptoGatewayError::internal("Stripe checkout failed"))?;
            PaymentResponse {
                id: session_id,
                url,
                gateway: "stripe".to_string(),
                crypto_invoice: None,
            }
        }
        GatewayKind::Crypto => {
            let gateway = CryptoGatewayService {
                crypto_service,
                base_url,
            };
            gateway
                .create_payment_with_identity(
                    &request,
                    &coupon_service,
                    Some(&identity),
                    reseller_checkout.as_ref(),
                )
                .await?
        }
        GatewayKind::Performance => build_performance_setup_response(&base_url, &request)?,
    };

    Ok(Json(response))
}

fn build_performance_setup_response(
    base_url: &str,
    request: &CreateCheckoutRequest,
) -> Result<PaymentResponse, CryptoGatewayError> {
    let tier = request.tier.trim();
    if tier.is_empty() {
        return Err(CryptoGatewayError::bad_request(
            "Tier is required for performance billing",
        ));
    }
    let billing = if request.billing_period.trim().is_empty() {
        "monthly"
    } else {
        request.billing_period.trim()
    };
    let trimmed_base = base_url.trim_end_matches('/');
    let url = format!(
        "{}/business/request?topic=performance-billing&tier={}&billing={}",
        trimmed_base,
        urlencoding::encode(tier),
        urlencoding::encode(billing),
    );
    Ok(PaymentResponse {
        id: format!("performance-{}", Uuid::new_v4()),
        url,
        gateway: "performance".to_string(),
        crypto_invoice: None,
    })
}

#[derive(Debug, Serialize)]
pub struct PaymentSuccessResponse {
    pub success: bool,
    pub message: String,
}

pub async fn payment_success() -> impl IntoResponse {
    Json(PaymentSuccessResponse {
        success: true,
        message: "Payment successful! Your account has been upgraded.".to_string(),
    })
}

pub async fn payment_cancel() -> impl IntoResponse {
    Json(PaymentSuccessResponse {
        success: false,
        message: "Payment cancelled. You can try again anytime.".to_string(),
    })
}

fn normalize_coupon_code(code: &str) -> Option<String> {
    let trimmed = code.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_ascii_uppercase())
}

fn map_coupon_error(err: crate::coupons::CouponError) -> StatusCode {
    match err {
        crate::coupons::CouponError::Validation(_)
        | crate::coupons::CouponError::Expired
        | crate::coupons::CouponError::RedemptionLimitReached
        | crate::coupons::CouponError::TierNotAllowed => StatusCode::BAD_REQUEST,
        crate::coupons::CouponError::NotFound => StatusCode::NOT_FOUND,
        crate::coupons::CouponError::Database(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Resolves a tier slug → Stripe product id via env vars
/// (`STRIPE_PRODUCT_BASIC`, `STRIPE_PRODUCT_PRO`, ...). Returns `None` if no
/// product is configured for that tier — callers should treat that as
/// "skip applies_to for this tier".
fn stripe_product_id_for_tier(tier: &str) -> Option<String> {
    let key = format!("STRIPE_PRODUCT_{}", tier.trim().to_ascii_uppercase());
    let value = std::env::var(&key).ok()?;
    let trimmed = value.trim();
    if trimmed.is_empty() || !trimmed.starts_with("prod_") {
        return None;
    }
    Some(trimmed.to_string())
}

async fn stripe_api_get(
    path: &str,
    query: &[(&str, String)],
) -> Result<serde_json::Value, StatusCode> {
    let secret = std::env::var("STRIPE_SECRET_KEY").map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let client = reqwest::Client::new();
    let response = client
        .get(format!("https://api.stripe.com/v1/{path}"))
        .bearer_auth(secret)
        .query(query)
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let status = response.status();
    let body = response
        .json::<serde_json::Value>()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    if !status.is_success() {
        tracing::error!("Stripe GET {} failed: {}", path, body);
        return Err(StatusCode::BAD_GATEWAY);
    }
    Ok(body)
}

async fn stripe_api_post(
    path: &str,
    form: &[(&str, String)],
) -> Result<serde_json::Value, StatusCode> {
    let secret = std::env::var("STRIPE_SECRET_KEY").map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let client = reqwest::Client::new();
    let response = client
        .post(format!("https://api.stripe.com/v1/{path}"))
        .bearer_auth(secret)
        .form(form)
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    let status = response.status();
    let body = response
        .json::<serde_json::Value>()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    if !status.is_success() {
        tracing::error!("Stripe POST {} failed: {}", path, body);
        return Err(StatusCode::BAD_GATEWAY);
    }
    Ok(body)
}

async fn stripe_api_delete(path: &str) -> Result<(), StatusCode> {
    let secret = std::env::var("STRIPE_SECRET_KEY").map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let client = reqwest::Client::new();
    let response = client
        .delete(format!("https://api.stripe.com/v1/{path}"))
        .bearer_auth(secret)
        .send()
        .await
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    if response.status().as_u16() == 404 {
        return Ok(());
    }
    let status = response.status();
    if !status.is_success() {
        let body = response
            .json::<serde_json::Value>()
            .await
            .unwrap_or_else(|_| serde_json::json!({ "error": "delete failed" }));
        tracing::error!("Stripe DELETE {} failed: {}", path, body);
        return Err(StatusCode::BAD_GATEWAY);
    }
    Ok(())
}

async fn deactivate_stripe_promotion_codes(code: &str) -> Result<(), StatusCode> {
    let response = stripe_api_get(
        "promotion_codes",
        &[("code", code.to_string()), ("limit", "100".to_string())],
    )
    .await?;
    let data = response
        .get("data")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    for item in data {
        let Some(id) = item.get("id").and_then(|value| value.as_str()) else {
            continue;
        };
        let active = item
            .get("active")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);
        if active {
            stripe_api_post(
                &format!("promotion_codes/{id}"),
                &[("active", "false".to_string())],
            )
            .await?;
        }
    }
    Ok(())
}

async fn sync_deleted_coupon_to_stripe(
    stripe_service: Option<&StripeService>,
    code: &str,
) -> Result<(), StatusCode> {
    if stripe_service.is_none() {
        return Ok(());
    }
    deactivate_stripe_promotion_codes(code).await?;
    stripe_api_delete(&format!("coupons/{code}")).await?;
    Ok(())
}

async fn sync_coupon_to_stripe(
    stripe_service: Option<&StripeService>,
    coupon: &Coupon,
) -> Result<(), StatusCode> {
    if stripe_service.is_none() {
        return Ok(());
    }

    let code = coupon.code.trim().to_uppercase();
    deactivate_stripe_promotion_codes(&code).await?;
    stripe_api_delete(&format!("coupons/{code}")).await?;

    if !coupon.active {
        return Ok(());
    }

    let mut coupon_form: Vec<(&'static str, String)> = vec![
        ("id", code.clone()),
        ("name", code.clone()),
        ("duration", "forever".to_string()),
        ("percent_off", coupon.discount_percent.to_string()),
        ("metadata[source]", "epochalquant_admin".to_string()),
    ];
    if let Some(max) = coupon.max_redemptions {
        coupon_form.push(("max_redemptions", max.to_string()));
    }
    if let Some(valid_until) = coupon.valid_until {
        coupon_form.push(("redeem_by", valid_until.timestamp().to_string()));
    }

    // applies_to[products][] is the Stripe-facing realization of allowed_tiers.
    // Tiers without a configured STRIPE_PRODUCT_<TIER> env var are silently
    // skipped — Stripe rejects coupons created with applies_to=[] (different
    // shape than "applies to everything"), so if no tier resolves we omit the
    // field entirely and fall back to local enforcement only.
    let mut applies_to: Vec<String> = Vec::new();
    for tier in &coupon.allowed_tiers {
        if let Some(product_id) = stripe_product_id_for_tier(tier) {
            applies_to.push(product_id);
        } else {
            tracing::warn!(
                "coupon {code} allows tier {tier} but STRIPE_PRODUCT_{} is not configured; \
                 Stripe will not restrict by product, local enforcement will still apply",
                tier.to_ascii_uppercase()
            );
        }
    }
    let applies_to_form: Vec<(String, String)> = applies_to
        .into_iter()
        .map(|product_id| ("applies_to[products][]".to_string(), product_id))
        .collect();

    let mut owned_form: Vec<(String, String)> = coupon_form
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    owned_form.extend(applies_to_form);

    let form_refs: Vec<(&str, String)> = owned_form
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();

    stripe_api_post("coupons", &form_refs).await?;

    let mut promo_form: Vec<(&str, String)> =
        vec![("coupon", code.clone()), ("code", code.clone())];
    // redeem_by on the promotion_code mirrors the coupon's redeem_by so the
    // promotion code itself stops working after the cutoff (Stripe checks both).
    if let Some(valid_until) = coupon.valid_until {
        promo_form.push(("expires_at", valid_until.timestamp().to_string()));
    }
    if let Some(max) = coupon.max_redemptions {
        promo_form.push(("max_redemptions", max.to_string()));
    }
    stripe_api_post("promotion_codes", &promo_form).await?;

    Ok(())
}

async fn stripe_create_checkout(
    stripe_service: &StripeService,
    coupon_service: &CouponService,
    request: &CreateCheckoutRequest,
    pricing_region: PricingRegion,
    identity: Option<&UserIdentity>,
    reseller_checkout: Option<&ResellerCheckout>,
) -> Result<(String, String), StatusCode> {
    let (price_amount, tier_name, tier_number, billing_period) =
        if let Some(reseller) = reseller_checkout {
            (
                reseller.price_cents,
                reseller.tier.as_str(),
                get_tier_price(&reseller.tier, &reseller.billing_period).2,
                reseller.billing_period.as_str(),
            )
        } else {
            let (amount, name, tier_number) =
                regional_price_cents(pricing_region, &request.tier, &request.billing_period);
            (amount, name, tier_number, request.billing_period.as_str())
        };

    if price_amount == 0 {
        return Err(StatusCode::BAD_REQUEST);
    }

    let resolved_checkout = resolve_stripe_checkout(
        stripe_service,
        coupon_service,
        request,
        pricing_region,
        reseller_checkout,
    )
    .await?;

    let mut params = CreateCheckoutSession::new();
    params.mode = Some(CheckoutSessionMode::Subscription);
    params.success_url = Some(&stripe_service.success_url);
    params.cancel_url = Some(&stripe_service.cancel_url);
    params.payment_method_types = None;
    params.allow_promotion_codes = Some(request.coupon_code.is_none());
    apply_stripe_tax(&mut params);
    let is_annual_installment_plan = billing_period == "annual_installments";
    params.line_items = Some(vec![if is_annual_installment_plan {
        let monthly_installment_cents =
            Decimal::from(resolved_checkout.price_amount_cents) / Decimal::from(12i32);
        let price_data = CreateCheckoutSessionLineItemsPriceData {
            currency: resolved_checkout.currency,
            product: resolved_checkout.product_id.clone(),
            product_data: None,
            recurring: Some(CreateCheckoutSessionLineItemsPriceDataRecurring {
                interval: CreateCheckoutSessionLineItemsPriceDataRecurringInterval::Month,
                ..Default::default()
            }),
            unit_amount: None,
            unit_amount_decimal: Some(monthly_installment_cents.normalize().to_string()),
            tax_behavior: Some(CreateCheckoutSessionLineItemsPriceDataTaxBehavior::Exclusive),
            ..Default::default()
        };
        CreateCheckoutSessionLineItems {
            price: None,
            price_data: Some(price_data),
            quantity: Some(1),
            ..Default::default()
        }
    } else {
        CreateCheckoutSessionLineItems {
            price: Some(resolved_checkout.price_id),
            quantity: Some(1),
            ..Default::default()
        }
    }]);

    let mut metadata = vec![
        ("tier".to_string(), tier_number.to_string()),
        ("tier_name".to_string(), tier_name.to_string()),
        ("billing_period".to_string(), billing_period.to_string()),
        (
            "price_currency".to_string(),
            format!("{:?}", resolved_checkout.currency).to_lowercase(),
        ),
        (
            "annual_installment_plan".to_string(),
            is_annual_installment_plan.to_string(),
        ),
        (
            "payment_method".to_string(),
            request
                .payment_method
                .clone()
                .unwrap_or_else(|| "card".to_string()),
        ),
        (
            "affiliate_address".to_string(),
            request.affiliate_address.clone().unwrap_or_default(),
        ),
    ];
    let monthly_amount_decimal =
        if billing_period == "annual" || billing_period == "annual_installments" {
            Decimal::from(resolved_checkout.price_amount_cents) / Decimal::from(1200i32)
        } else {
            Decimal::from(resolved_checkout.price_amount_cents) / Decimal::from(100i32)
        };
    metadata.push((
        "monthly_amount_decimal".to_string(),
        monthly_amount_decimal.normalize().to_string(),
    ));

    if let Some(identity) = identity {
        metadata.push(("user_id".to_string(), identity.user_id.to_string()));
        metadata.push(("user_email".to_string(), identity.email.clone()));
        metadata.push(("user_username".to_string(), identity.username.clone()));
    }

    if let Some(reseller) = reseller_checkout {
        metadata.push(("reseller_id".to_string(), reseller.reseller_id.clone()));
        metadata.push(("reseller_link_id".to_string(), reseller.link_id.clone()));
        metadata.push((
            "reseller_price_cents".to_string(),
            reseller.price_cents.to_string(),
        ));
    }

    if let Some(code) = resolved_checkout.discount.code {
        metadata.push(("coupon_code".to_string(), code));
    }
    if let Some(percent_off) = resolved_checkout.discount.percent_off {
        metadata.push((
            "coupon_discount_percent".to_string(),
            percent_off.to_string(),
        ));
    }
    if is_annual_installment_plan {
        metadata.push((
            "contract_total_cents".to_string(),
            resolved_checkout.price_amount_cents.to_string(),
        ));
    }

    let metadata_map: std::collections::HashMap<String, String> = metadata.into_iter().collect();
    let client_reference_id = identity.map(|identity| identity.user_id.to_string());
    params.metadata = Some(metadata_map.clone());
    params.subscription_data = Some(CreateCheckoutSessionSubscriptionData {
        metadata: Some(metadata_map),
        ..Default::default()
    });
    if let Some(promotion_code_id) = resolved_checkout.discount.promotion_code_id {
        params.discounts = Some(vec![CreateCheckoutSessionDiscounts {
            coupon: None,
            promotion_code: Some(promotion_code_id),
        }]);
    }
    if let Some(identity) = identity {
        params.customer_email = Some(&identity.email);
        if let Some(reference_id) = client_reference_id.as_deref() {
            params.client_reference_id = Some(reference_id);
        }
    } else if let Some(email) = request
        .user_email
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        params.customer_email = Some(email);
    }

    let session = CheckoutSession::create(&stripe_service.client, params)
        .await
        .map_err(|e| {
            tracing::error!("Stripe checkout error: {:?}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

    Ok((session.id.to_string(), session.url.unwrap_or_default()))
}

async fn crypto_create_invoice(
    coupon_service: &CouponService,
    request: &CreateCheckoutRequest,
    crypto_service: &CryptoPaymentService,
    base_url: &str,
    identity: Option<&UserIdentity>,
    reseller_checkout: Option<&ResellerCheckout>,
) -> Result<CryptoInvoiceResponse, CryptoGatewayError> {
    let price_amount = if let Some(reseller) = reseller_checkout {
        reseller.price_cents
    } else {
        let (amount, _, _) = get_tier_price(&request.tier, &request.billing_period);
        amount
    };
    if price_amount == 0 {
        return Err(CryptoGatewayError::bad_request("Invalid amount"));
    }

    let tier_name = if let Some(reseller) = reseller_checkout {
        reseller.tier.clone()
    } else {
        request.tier.clone()
    };
    let billing_period = if let Some(reseller) = reseller_checkout {
        reseller.billing_period.clone()
    } else {
        request.billing_period.clone()
    };

    let (final_amount, applied_coupon) = if reseller_checkout.is_some() {
        (price_amount, None)
    } else {
        apply_coupon_discount(
            coupon_service,
            request.coupon_code.as_deref(),
            price_amount,
            &tier_name,
        )
        .await
        .map_err(|_| CryptoGatewayError::bad_request("Invalid coupon"))?
    };

    crypto_service
        .create_intent(
            final_amount,
            request.crypto_chain.as_deref(),
            request.crypto_token.as_deref(),
            base_url,
            None,
            identity,
            request.user_id.as_deref(),
            request.user_email.as_deref(),
            request.user_username.as_deref(),
            reseller_checkout.map(|r| r.reseller_id.clone()),
            reseller_checkout.map(|r| r.link_id.clone()),
            reseller_checkout.map(|r| r.price_cents),
            Some(tier_name),
            Some(billing_period),
            applied_coupon.map(|c| c.code),
        )
        .await
}

async fn apply_coupon_discount(
    coupon_service: &CouponService,
    coupon_code: Option<&str>,
    price_amount: i64,
    tier: &str,
) -> Result<(i64, Option<Coupon>), StatusCode> {
    let mut final_amount = price_amount;
    let mut applied_coupon: Option<Coupon> = None;

    if let Some(code) = coupon_code.and_then(normalize_coupon_code) {
        let coupon = coupon_service
            .get_coupon(&code)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            .ok_or(StatusCode::BAD_REQUEST)?;

        crate::coupons::validate_coupon_usage(&coupon, tier).map_err(map_coupon_error)?;

        let discount = (price_amount * coupon.discount_percent as i64) / 100;
        final_amount = price_amount.saturating_sub(discount);
        applied_coupon = Some(coupon);
    }

    Ok((final_amount, applied_coupon))
}
