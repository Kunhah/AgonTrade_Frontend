//! The meter on the free online tools.
//!
//! Every tool under `/tools/...` runs without an account and is counted per
//! day (see the Frontend backend's `free_tools` module for how a visitor is
//! identified). This module is the client half: it reads the standing, spends
//! a run, and renders the two things a metered tool owes its user — how much
//! is left, and what happens when it runs out.
//!
//! # The wall is an invitation, not a paywall
//!
//! Running out asks for a free account, which is why `AccountWall` names what
//! the free tier includes and links straight to registration. A visitor who
//! signs up is unmetered here — the tools stop counting entirely rather than
//! moving to a bigger number.
//!
//! # Fail-open on a network error
//!
//! If the quota call itself fails the tool runs anyway. The server is the
//! meter of record; refusing to compute a position size because a counter was
//! unreachable would break the tool for someone on a flaky connection to save
//! a run that costs us nothing. The chart reader is the exception by
//! construction: its meter and its work are the same request, so a blocked
//! quota call blocks the reading too.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::Link;
use serde::Deserialize;

use crate::app::Route;
use crate::i18n::Language;

#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_text;

/// One tool's standing with this visitor, as the backend reports it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ToolQuota {
    #[serde(default)]
    pub tool: String,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub used: u32,
    #[serde(default)]
    pub remaining: u32,
    #[serde(default)]
    pub requires_account: bool,
    /// False for a signed-in visitor. Nothing is counted, so nothing is shown.
    #[serde(default)]
    pub metered: bool,
}

impl ToolQuota {
    /// What the client assumes when it could not reach the meter.
    pub fn unmetered(tool: &str) -> Self {
        Self {
            tool: tool.to_string(),
            metered: false,
            ..Self::default()
        }
    }
}

#[derive(Deserialize)]
struct QuotaListResponse {
    #[serde(default)]
    quotas: Vec<ToolQuota>,
}

#[derive(Deserialize)]
struct QuotaResponse {
    quota: Option<ToolQuota>,
}

/// Read the standing without spending a run.
pub async fn fetch_quota(tool: &str) -> ToolQuota {
    #[cfg(target_arch = "wasm32")]
    {
        let url = format!("/api/free-tools/quota?tool={tool}");
        if let Ok(body) = rest_text("GET", &url, None).await {
            if let Ok(parsed) = serde_json::from_str::<QuotaListResponse>(&body) {
                if let Some(quota) = parsed.quotas.into_iter().next() {
                    return quota;
                }
            }
        }
    }
    ToolQuota::unmetered(tool)
}

/// Read every tool's standing in one call — what the tools hub renders from.
pub async fn fetch_all_quotas() -> Vec<ToolQuota> {
    #[cfg(target_arch = "wasm32")]
    {
        if let Ok(body) = rest_text("GET", "/api/free-tools/quota", None).await {
            if let Ok(parsed) = serde_json::from_str::<QuotaListResponse>(&body) {
                return parsed.quotas;
            }
        }
    }
    Vec::new()
}

/// What happened when a tool asked to spend a run.
pub enum Spend {
    /// Go ahead; here is the standing after this run.
    Allowed(ToolQuota),
    /// The allowance is gone. Render the wall from this.
    Exhausted(ToolQuota),
}

/// Spend one run of a tool that computes in the browser.
///
/// The exhausted case comes back as a `402` whose body is still a quota, so
/// both outcomes render from the same shape.
pub async fn spend(tool: &str) -> Spend {
    #[cfg(target_arch = "wasm32")]
    {
        let body = serde_json::json!({ "tool": tool }).to_string();
        match rest_text("POST", "/api/free-tools/consume", Some(body)).await {
            Ok(text) => {
                if let Ok(parsed) = serde_json::from_str::<QuotaResponse>(&text) {
                    if let Some(quota) = parsed.quota {
                        return Spend::Allowed(quota);
                    }
                }
                Spend::Allowed(ToolQuota::unmetered(tool))
            }
            // A refusal arrives as an error carrying the response body. Only a
            // body that parses as a spent quota is a wall; anything else is a
            // transport problem, and those fail open.
            Err(detail) => match serde_json::from_str::<QuotaResponse>(&detail) {
                Ok(QuotaResponse { quota: Some(quota) }) if quota.requires_account => {
                    Spend::Exhausted(quota)
                }
                _ => Spend::Allowed(ToolQuota::unmetered(tool)),
            },
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Spend::Allowed(ToolQuota::unmetered(tool))
    }
}

fn gate_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "badge.remaining" => "free runs left today",
            "badge.last" => "last free run today",
            "badge.spent" => "no free runs left today",
            "wall.title" => "That is today's free allowance.",
            "wall.body" => "Create a free account to keep going. The free tier does not expire and does not ask for a card: 3 bots, 10 backtests a day, paper trading, and these tools without a daily cap.",
            "wall.cta" => "Create a free account",
            "wall.login" => "Already have one? Log in",
            "wall.reset" => "Or come back tomorrow — the counter resets at midnight UTC.",
            _ => key,
        },
        Language::PtBr => match key {
            "badge.remaining" => "usos gratuitos restantes hoje",
            "badge.last" => "ultimo uso gratuito de hoje",
            "badge.spent" => "sem usos gratuitos hoje",
            "wall.title" => "Esse era o limite gratuito de hoje.",
            "wall.body" => "Crie uma conta gratuita para continuar. O plano gratuito nao expira e nao pede cartao: 3 bots, 10 backtests por dia, paper trading e estas ferramentas sem limite diario.",
            "wall.cta" => "Criar conta gratuita",
            "wall.login" => "Ja tem uma? Entrar",
            "wall.reset" => "Ou volte amanha — o contador zera a meia-noite UTC.",
            _ => gate_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "badge.remaining" => "usos gratuitos restantes hoy",
            "badge.last" => "ultimo uso gratuito de hoy",
            "badge.spent" => "sin usos gratuitos hoy",
            "wall.title" => "Ese era el limite gratuito de hoy.",
            "wall.body" => "Crea una cuenta gratuita para seguir. El plan gratuito no caduca y no pide tarjeta: 3 bots, 10 backtests al dia, paper trading y estas herramientas sin limite diario.",
            "wall.cta" => "Crear cuenta gratuita",
            "wall.login" => "Ya tienes una? Inicia sesion",
            "wall.reset" => "O vuelve manana — el contador se reinicia a medianoche UTC.",
            _ => gate_text(Language::EnUs, key),
        },
    }
}

/// The remaining-runs chip. Renders nothing for an unmetered visitor: a badge
/// that never moves is noise, and a signed-in user has no counter to watch.
#[component]
pub fn QuotaBadge(lang: Language, quota: ToolQuota) -> Element {
    if !quota.metered {
        return rsx!();
    }
    let remaining = quota.remaining;
    let (class, label) = match remaining {
        0 => ("tool-quota-badge tool-quota-badge--spent", gate_text(lang, "badge.spent").to_string()),
        1 => ("tool-quota-badge tool-quota-badge--low", gate_text(lang, "badge.last").to_string()),
        _ => (
            "tool-quota-badge",
            format!("{remaining} {}", gate_text(lang, "badge.remaining")),
        ),
    };
    rsx! {
        span { class: "{class}",
            i { class: "fas fa-bolt", style: "margin-right:0.35rem; opacity:0.8;" }
            "{label}"
        }
    }
}

/// What a spent tool shows instead of its result.
#[component]
pub fn AccountWall(lang: Language) -> Element {
    rsx! {
        div { class: "tool-wall agon-panel",
            h3 { class: "tool-wall-title", { gate_text(lang, "wall.title") } }
            p { class: "tool-wall-body", { gate_text(lang, "wall.body") } }
            div { class: "tool-wall-actions",
                Link {
                    class: "btn btn-primary-custom",
                    to: Route::RegisterRoute { lang },
                    { gate_text(lang, "wall.cta") }
                }
                Link {
                    class: "tool-wall-login",
                    to: Route::LoginRoute { lang },
                    { gate_text(lang, "wall.login") }
                }
            }
            p { class: "tool-wall-reset", { gate_text(lang, "wall.reset") } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unmetered_quota_is_never_a_wall() {
        let quota = ToolQuota::unmetered("risk-card");
        assert!(!quota.metered);
        assert!(!quota.requires_account);
    }

    #[test]
    fn a_quota_body_parses_out_of_a_refusal() {
        let body = r#"{"quota":{"tool":"risk-card","limit":15,"used":15,"remaining":0,"requires_account":true,"metered":true}}"#;
        let parsed: QuotaResponse = serde_json::from_str(body).expect("refusal body is a quota");
        let quota = parsed.quota.expect("quota present");
        assert!(quota.requires_account);
        assert_eq!(quota.remaining, 0);
    }
}
