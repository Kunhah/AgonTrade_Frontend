// Org audit & tamper-evidence panel (Enterprise).
//
// Three capabilities on top of the org's compliance log:
//   * CSV / JSON export (SIEM ingestion, retention snapshots) — the export
//     includes the hash-chain columns so a snapshot stays verifiable offline.
//   * Live SIEM stream: point a webhook (webhooks panel above) at your
//     collector and subscribe it to `audit.event_recorded` — deliveries are
//     HMAC-signed with the per-webhook secret.
//   * Hash-chain verification: recomputes the whole chain server-side and
//     reports the first break, so tamper-evidence is provable on demand.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::Language;
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct ChainVerification {
    chaining_enabled: bool,
    total_rows: i64,
    chained_rows: i64,
    valid: bool,
    first_break_seq: Option<i64>,
    head_hash: Option<String>,
}

#[component]
pub fn OrgAuditPanel(lang: Language, org_id: String) -> Element {
    let _ = lang;
    let verification = use_signal(|| Option::<ChainVerification>::None);
    let status = use_signal(|| Option::<String>::None);

    let verify = {
        let org_id = org_id.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut verification = verification;
            let mut status = status;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    status.set(Some("Recomputing the chain server-side...".to_string()));
                    match rest_json::<ChainVerification>(
                        "GET",
                        &format!("/api/orgs/{}/audit/verify-chain", org_id),
                        None,
                    )
                    .await
                    {
                        Ok(result) => {
                            status.set(None);
                            verification.set(Some(result));
                        }
                        Err(e) => status.set(Some(format!("Verification failed: {e}"))),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (org_id, &mut verification, &mut status);
        }
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 0.85rem;",
            h3 { style: "margin: 0;", "Audit export & tamper-evidence" }
            p { style: "color: var(--text-muted); margin: 0;",
                "Download the workspace audit trail for SIEM ingestion or retention, and prove on demand that no recorded event has been altered. For a live stream, add a webhook above and subscribe it to the audit.event_recorded event — deliveries are HMAC-signed."
            }
            div { style: "display: flex; gap: 0.5rem; flex-wrap: wrap;",
                a {
                    class: "btn btn-outline-custom",
                    href: "/api/orgs/{org_id}/audit/export?format=csv",
                    target: "_blank",
                    "Export CSV"
                }
                a {
                    class: "btn btn-outline-custom",
                    href: "/api/orgs/{org_id}/audit/export?format=json",
                    target: "_blank",
                    "Export JSON"
                }
                button { class: "btn btn-primary-custom", onclick: verify, "Verify hash chain" }
            }
            if let Some(message) = status.read().clone() {
                p { style: "color: var(--text-muted); margin: 0;", "{message}" }
            }
            if let Some(result) = verification.read().clone() {
                div { class: "dashboard-panel-copy",
                    strong {
                        if result.valid { "Chain intact" } else { "CHAIN BREAK DETECTED" }
                    }
                    span {
                        {
                            let mut text = format!(
                                "{} of {} events carry chain hashes; ",
                                result.chained_rows, result.total_rows
                            );
                            if let Some(seq) = result.first_break_seq {
                                text.push_str(&format!(
                                    "first break at sequence {seq} — the event at (or before) that position was altered or removed."
                                ));
                            } else {
                                text.push_str(
                                    "every hash recomputes correctly and links to its predecessor.",
                                );
                            }
                            if !result.chaining_enabled {
                                text.push_str(
                                    " Note: chained writes are currently OFF (ORG_AUDIT_HASH_CHAIN); new events are not being chained.",
                                );
                            }
                            text
                        }
                    }
                    if let Some(head) = result.head_hash.clone() {
                        span { style: "font-size: 0.78rem; word-break: break-all;",
                            "Chain head: {head} — archive this value externally to anchor the chain."
                        }
                    }
                }
            }
        }
    }
}
