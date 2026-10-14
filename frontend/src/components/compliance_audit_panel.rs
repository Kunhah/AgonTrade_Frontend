// Compliance audit viewer (lives on the Vault page, admin-only).
//
// Reads the cross-service `compliance_audit_view` (Frontend `audit_log` UNION the
// Bot's `event_audit_log`) via the admin endpoints added in the compliance work:
//   - GET /compliance/audit         — filtered JSON list
//   - GET /compliance/audit/export  — same filters as a CSV download
//   - GET /compliance/audit/verify  — recompute the tamper-evidence hash chain
//
// Filters by category / event type / source service / row limit so an operator
// can answer "who revealed credentials last week" or "show admin deletions"
// without leaving the dashboard. English-only admin surface.

use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use crate::app::VAULT_API_PREFIX;
use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_json;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct ComplianceRow {
    #[serde(default)]
    source_service: Option<String>,
    #[serde(default)]
    occurred_at: Option<String>,
    #[serde(default)]
    actor_user_id: Option<String>,
    #[serde(default)]
    actor_username: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    event_type: Option<String>,
    #[serde(default)]
    severity: Option<String>,
    #[serde(default)]
    target_user_id: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    metadata: Option<Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct ComplianceResponse {
    #[serde(default)]
    count: i64,
    #[serde(default)]
    events: Vec<ComplianceRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct ChainVerification {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    checked: i64,
    #[serde(default)]
    ok: bool,
    #[serde(default)]
    first_bad_id: Option<i64>,
}

/// Flattened, render-ready row (every cell a plain `String`) so the rsx `for`
/// loop stays free of method calls.
#[derive(Clone, PartialEq)]
struct RowView {
    occurred: String,
    source: String,
    severity: String,
    category: String,
    event_type: String,
    actor: String,
    target: String,
    description: String,
}

impl RowView {
    fn from_row(row: &ComplianceRow) -> Self {
        let actor = row
            .actor_username
            .clone()
            .or_else(|| row.actor_user_id.clone())
            .unwrap_or_else(|| "—".to_string());
        // Prefer a short, readable description, falling back to compact metadata.
        let description = row.description.clone().unwrap_or_else(|| {
            row.metadata
                .as_ref()
                .filter(|m| !m.is_null())
                .map(|m| m.to_string())
                .unwrap_or_default()
        });
        Self {
            occurred: row.occurred_at.clone().unwrap_or_default(),
            source: row.source_service.clone().unwrap_or_default(),
            severity: row.severity.clone().unwrap_or_default(),
            category: row.category.clone().unwrap_or_default(),
            event_type: row.event_type.clone().unwrap_or_default(),
            actor,
            target: row.target_user_id.clone().unwrap_or_else(|| "—".to_string()),
            description,
        }
    }
}

/// Build the `?key=value&...` query string shared by the list and CSV-export
/// URLs. Empty/`all` filters are omitted; `limit` is clamped to the server range.
fn build_query(category: &str, event_type: &str, source: &str, limit: &str) -> String {
    let enc = |v: &str| v.trim().replace(' ', "%20");
    let mut parts: Vec<String> = Vec::new();
    if !category.is_empty() && category != "all" {
        parts.push(format!("category={}", enc(category)));
    }
    if !event_type.trim().is_empty() {
        parts.push(format!("event_type={}", enc(event_type)));
    }
    if !source.is_empty() && source != "all" {
        parts.push(format!("source_service={}", enc(source)));
    }
    let lim = limit.trim().parse::<i64>().unwrap_or(200).clamp(1, 10_000);
    parts.push(format!("limit={}", lim));
    format!("?{}", parts.join("&"))
}

fn severity_style(severity: &str) -> &'static str {
    match severity {
        "critical" => "color: #ff7b8a; font-weight: 600;",
        "warning" => "color: #ffce6b;",
        _ => "color: var(--text-muted);",
    }
}

#[component]
pub fn ComplianceAuditPanel(lang: Language) -> Element {
    let mut f_category = use_signal(|| "all".to_string());
    let mut f_event_type = use_signal(String::new);
    let mut f_source = use_signal(|| "all".to_string());
    let mut f_limit = use_signal(|| "200".to_string());

    let rows = use_signal(Vec::<ComplianceRow>::new);
    let count = use_signal(|| 0_i64);
    let loading = use_signal(|| false);
    let error = use_signal(|| Option::<String>::None);
    let verify_status = use_signal(|| Option::<String>::None);

    let load = move |_| {
        if *loading.read() {
            return;
        }
        let query = build_query(
            &f_category.read(),
            &f_event_type.read(),
            &f_source.read(),
            &f_limit.read(),
        );
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen_futures::spawn_local;
            let mut rows = rows;
            let mut count = count;
            let mut loading = loading;
            let mut error = error;
            spawn_local(async move {
                loading.set(true);
                error.set(None);
                let url = format!("{}/compliance/audit{}", VAULT_API_PREFIX, query);
                match grpc_json::<ComplianceResponse>("GET", &url, None).await {
                    Ok(resp) => {
                        count.set(resp.count);
                        rows.set(resp.events);
                    }
                    Err(e) => error.set(Some(e)),
                }
                loading.set(false);
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = query;
        }
    };

    let verify = move |_| {
        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen_futures::spawn_local;
            let mut verify_status = verify_status;
            spawn_local(async move {
                verify_status.set(Some(t(lang, "compliance_audit.verifying").to_string()));
                let url = format!("{}/compliance/audit/verify", VAULT_API_PREFIX);
                match grpc_json::<ChainVerification>("GET", &url, None).await {
                    Ok(v) => {
                        let msg = if !v.enabled {
                            t(lang, "compliance_audit.chain_disabled").to_string()
                        } else if v.ok {
                            format!(
                                "{} {} {}",
                                t(lang, "compliance_audit.chain_intact_prefix"),
                                v.checked,
                                t(lang, "compliance_audit.chain_intact_suffix")
                            )
                        } else {
                            format!(
                                "{} {} {} {} {}",
                                t(lang, "compliance_audit.chain_broken_prefix"),
                                v.first_bad_id.unwrap_or(-1),
                                t(lang, "compliance_audit.chain_broken_mid"),
                                v.checked,
                                t(lang, "compliance_audit.chain_broken_suffix")
                            )
                        };
                        verify_status.set(Some(msg));
                    }
                    Err(e) => verify_status.set(Some(format!(
                        "{} {e}",
                        t(lang, "compliance_audit.verify_failed")
                    ))),
                }
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            // No-op on the server-rendered build; the live data loads in wasm.
        }
    };

    let export_href = format!(
        "{}/compliance/audit/export{}",
        VAULT_API_PREFIX,
        build_query(
            &f_category.read(),
            &f_event_type.read(),
            &f_source.read(),
            &f_limit.read(),
        )
    );

    let view_rows: Vec<RowView> = rows.read().iter().map(RowView::from_row).collect();
    let count_val = *count.read();

    rsx! {
        div {
            class: "card vault-section-card",
            id: "compliance-audit",
            style: "background: linear-gradient(160deg, rgba(7,16,24,0.98), rgba(16,24,34,0.95)); padding: 1.1rem; border: 1px solid rgba(0, 178, 252, 0.098); margin-top: 1rem; box-shadow: 0 18px 40px rgba(0,0,0,0.18);",

            h3 { style: "color: var(--accent-brand); margin: 0 0 0.35rem;", { t(lang, "compliance_audit.heading") } }
            p { style: "color: var(--text-muted); margin: 0 0 1rem; font-size: 0.9rem;",
                { t(lang, "compliance_audit.intro") }
            }

            // Filters
            div { style: "display: grid; grid-template-columns: repeat(4, 1fr); gap: 0.75rem; margin-bottom: 0.85rem;",
                label { style: "font-size: 0.85rem; color: var(--text-muted);",
                    { t(lang, "compliance_audit.category") }
                    select {
                        class: "form-control", style: "margin-top: 0.3rem;",
                        value: "{f_category}",
                        onchange: move |e| f_category.set(e.value()),
                        option { value: "all", { t(lang, "compliance_audit.opt_all") } }
                        option { value: "auth", { t(lang, "compliance_audit.cat_auth") } }
                        option { value: "admin", { t(lang, "compliance_audit.cat_admin") } }
                        option { value: "payment", { t(lang, "compliance_audit.cat_payment") } }
                        option { value: "subscription", { t(lang, "compliance_audit.cat_subscription") } }
                        option { value: "credential", { t(lang, "compliance_audit.cat_credential") } }
                        option { value: "gdpr", { t(lang, "compliance_audit.cat_gdpr") } }
                        option { value: "financial", { t(lang, "compliance_audit.cat_financial") } }
                    }
                }
                label { style: "font-size: 0.85rem; color: var(--text-muted);",
                    { t(lang, "compliance_audit.source") }
                    select {
                        class: "form-control", style: "margin-top: 0.3rem;",
                        value: "{f_source}",
                        onchange: move |e| f_source.set(e.value()),
                        option { value: "all", { t(lang, "compliance_audit.opt_all") } }
                        option { value: "frontend", { t(lang, "compliance_audit.src_frontend") } }
                        option { value: "bot", { t(lang, "compliance_audit.src_bot") } }
                    }
                }
                label { style: "font-size: 0.85rem; color: var(--text-muted);",
                    { t(lang, "compliance_audit.event_type") }
                    input {
                        r#type: "text", class: "form-control", style: "margin-top: 0.3rem;",
                        placeholder: "credential_revealed",
                        value: "{f_event_type}",
                        oninput: move |e| f_event_type.set(e.value()),
                    }
                }
                label { style: "font-size: 0.85rem; color: var(--text-muted);",
                    { t(lang, "compliance_audit.limit") }
                    input {
                        r#type: "number", min: "1", max: "10000",
                        class: "form-control", style: "margin-top: 0.3rem;",
                        value: "{f_limit}",
                        oninput: move |e| f_limit.set(e.value()),
                    }
                }
            }

            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap; margin-bottom: 0.9rem; align-items: center;",
                button {
                    class: "btn btn-primary-custom",
                    style: "padding: 0.5rem 1.2rem;",
                    disabled: *loading.read(),
                    onclick: load,
                    if *loading.read() { { t(lang, "compliance_audit.loading") } } else { { t(lang, "compliance_audit.load_events") } }
                }
                a {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.5rem 1.2rem;",
                    href: "{export_href}",
                    { t(lang, "compliance_audit.export_csv") }
                }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.5rem 1.2rem;",
                    onclick: verify,
                    { t(lang, "compliance_audit.verify_btn") }
                }
                if count_val > 0 {
                    span { style: "color: var(--text-muted); font-size: 0.85rem;",
                        { format!("{} {}", count_val, t(lang, "compliance_audit.events_suffix")) }
                    }
                }
            }

            if let Some(msg) = verify_status.read().clone() {
                div { style: "margin-bottom: 0.8rem; color: var(--accent-brand); font-size: 0.88rem;", "{msg}" }
            }
            if let Some(err) = error.read().clone() {
                div { class: "alert alert-warning", style: "margin-bottom: 0.75rem;", "{err}" }
            }

            if view_rows.is_empty() {
                p { style: "color: var(--text-muted); margin: 0;", { t(lang, "compliance_audit.empty") } }
            } else {
                div { style: "overflow-x: auto;",
                    table { class: "table table-dark table-striped", style: "margin: 0; font-size: 0.82rem;",
                        thead {
                            tr {
                                th { { t(lang, "compliance_audit.th_time") } }
                                th { { t(lang, "compliance_audit.th_source") } }
                                th { { t(lang, "compliance_audit.th_severity") } }
                                th { { t(lang, "compliance_audit.th_category") } }
                                th { { t(lang, "compliance_audit.th_event") } }
                                th { { t(lang, "compliance_audit.th_actor") } }
                                th { { t(lang, "compliance_audit.th_target") } }
                                th { { t(lang, "compliance_audit.th_detail") } }
                            }
                        }
                        tbody {
                            for r in view_rows.iter().cloned() {
                                tr {
                                    td { "{r.occurred}" }
                                    td { "{r.source}" }
                                    td { style: severity_style(&r.severity), "{r.severity}" }
                                    td { "{r.category}" }
                                    td { "{r.event_type}" }
                                    td { "{r.actor}" }
                                    td { "{r.target}" }
                                    td { style: "max-width: 360px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;", "{r.description}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
