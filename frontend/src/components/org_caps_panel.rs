// Read-only seat / sub-account cap panel.
//
// Surfaces what `GET /api/orgs/{org_id}/limits/users` returns:
//   - The configured maximum number of active members (sub-accounts /
//     end users), or "unlimited" when no cap is set.
//   - How many active members the org currently holds.
//   - A simple usage bar so a customer admin can see at a glance how
//     close they are to the ceiling.
//
// Writes go through `/api/internal/orgs/{org_id}/limits/users` (admin
// only). This panel is intentionally read-only — buying more seats is
// a billing conversation, not a self-serve toggle.

use dioxus::prelude::*;
use serde::Deserialize;

use crate::i18n::{t, Language};
#[cfg(target_arch = "wasm32")]
use crate::utils::http::rest_json;

#[derive(Debug, Clone, Deserialize, PartialEq)]
struct UserCapStatus {
    #[allow(dead_code)]
    org_id: String,
    /// `None` means no cap configured (unlimited).
    cap: Option<u32>,
    in_use: u32,
}

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Idle,
    Loading,
    Loaded(UserCapStatus),
    Error(String),
}

#[component]
pub fn OrgCapsPanel(lang: Language, org_id: String) -> Element {
    let language = lang;
    let mut state = use_signal(|| LoadState::Idle);

    {
        let org_id = org_id.clone();
        use_effect(move || {
            let org_id = org_id.clone();
            let mut state = state;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    state.set(LoadState::Loading);
                    match fetch_cap(&org_id).await {
                        Ok(status) => state.set(LoadState::Loaded(status)),
                        Err(e) => state.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (org_id, &mut state);
        });
    }

    let reload = {
        let org_id = org_id.clone();
        move |_| {
            let org_id = org_id.clone();
            let mut state = state;
            #[cfg(target_arch = "wasm32")]
            {
                use wasm_bindgen_futures::spawn_local;
                spawn_local(async move {
                    state.set(LoadState::Loading);
                    match fetch_cap(&org_id).await {
                        Ok(status) => state.set(LoadState::Loaded(status)),
                        Err(e) => state.set(LoadState::Error(e)),
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            let _ = (org_id, &mut state);
        }
    };

    rsx! {
        section { class: "agon-panel agon-panel--tight",
            style: "display: flex; flex-direction: column; gap: 0.85rem;",
            div { style: "display: flex; align-items: baseline; justify-content: space-between; gap: 1rem;",
                h3 { style: "margin: 0;", { t(language, "caps.title") } }
                button {
                    class: "btn btn-outline-custom",
                    style: "padding: 0.35rem 0.8rem; font-size: 0.85rem;",
                    onclick: reload,
                    { t(language, "caps.reload") }
                }
            }
            p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65)); font-size: 0.9rem;",
                { t(language, "caps.help") }
            }
            match state.read().clone() {
                LoadState::Idle | LoadState::Loading => rsx! {
                    p { style: "margin: 0; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                        { t(language, "caps.loading") }
                    }
                },
                LoadState::Error(message) => rsx! {
                    div { class: "agon-form-error", "{message}" }
                },
                LoadState::Loaded(status) => {
                    let (in_use, cap_display, pct, near_limit) = format_cap(&status, language);
                    rsx! {
                        div { style: "display: grid; grid-template-columns: max-content 1fr; gap: 0.3rem 0.7rem; font-size: 0.9rem;",
                            span { style: "color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                                { t(language, "caps.in_use") }
                            }
                            strong { "{in_use}" }
                            span { style: "color: var(--agon-muted-ink, rgba(244, 241, 234, 0.65));",
                                { t(language, "caps.ceiling") }
                            }
                            strong { "{cap_display}" }
                        }
                        if let Some(p) = pct {
                            div { style: "display: flex; flex-direction: column; gap: 0.3rem;",
                                div { style: "height: 0.5rem; width: 100%; background: rgba(255,255,255,0.08); border-radius: 999px; overflow: hidden;",
                                    div {
                                        style: format!(
                                            "height: 100%; width: {p}%; background: {color}; border-radius: 999px;",
                                            p = p,
                                            color = if near_limit {
                                                "rgba(229, 138, 91, 0.85)"
                                            } else {
                                                "rgba(120, 198, 162, 0.85)"
                                            },
                                        ),
                                    }
                                }
                                span { style: "font-size: 0.8rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                                    "{p}%"
                                }
                            }
                        }
                        p { style: "margin: 0; font-size: 0.78rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55));",
                            { t(language, "caps.write_note") }
                        }
                    }
                }
            }
        }
    }
}

/// Returns (in_use_display, ceiling_display, percent_filled, near_limit_flag).
/// `percent_filled` is `None` when there is no cap (so we hide the bar).
/// `near_limit_flag` is true when usage is at or above 80% of the cap.
fn format_cap(
    status: &UserCapStatus,
    language: Language,
) -> (String, String, Option<u32>, bool) {
    let in_use = status.in_use.to_string();
    match status.cap {
        Some(cap) if cap > 0 => {
            let pct = ((status.in_use as f64 / cap as f64) * 100.0).round() as u32;
            let clamped = pct.min(100);
            (in_use, cap.to_string(), Some(clamped), pct >= 80)
        }
        Some(_) => (in_use, "0".to_string(), Some(0), false),
        None => (in_use, t(language, "caps.unlimited").to_string(), None, false),
    }
}

#[cfg(target_arch = "wasm32")]
async fn fetch_cap(org_id: &str) -> Result<UserCapStatus, String> {
    rest_json::<UserCapStatus>(
        "GET",
        &format!("/api/orgs/{}/limits/users", org_id),
        None,
    )
    .await
}

#[cfg(not(target_arch = "wasm32"))]
async fn fetch_cap(_org_id: &str) -> Result<UserCapStatus, String> {
    Err("REST requests are only supported in web builds.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(cap: Option<u32>, in_use: u32) -> UserCapStatus {
        UserCapStatus {
            org_id: "00000000-0000-0000-0000-000000000000".into(),
            cap,
            in_use,
        }
    }

    #[test]
    fn format_cap_unlimited_when_none() {
        let (in_use, ceiling, pct, near) =
            format_cap(&status(None, 5), Language::EnUs);
        assert_eq!(in_use, "5");
        assert_eq!(ceiling, t(Language::EnUs, "caps.unlimited"));
        assert!(pct.is_none());
        assert!(!near);
    }

    #[test]
    fn format_cap_computes_percentage() {
        let (_, _, pct, near) = format_cap(&status(Some(10), 3), Language::EnUs);
        assert_eq!(pct, Some(30));
        assert!(!near);
    }

    #[test]
    fn format_cap_flags_near_limit_at_80_percent() {
        let (_, _, pct, near) = format_cap(&status(Some(10), 8), Language::EnUs);
        assert_eq!(pct, Some(80));
        assert!(near);
    }

    #[test]
    fn format_cap_clamps_overage_to_one_hundred() {
        // The user is OVER the cap — bar shows 100%, near_limit is true.
        let (_, _, pct, near) = format_cap(&status(Some(10), 15), Language::EnUs);
        assert_eq!(pct, Some(100));
        assert!(near);
    }

    #[test]
    fn format_cap_handles_zero_cap_as_no_division() {
        let (_, ceiling, pct, near) = format_cap(&status(Some(0), 0), Language::EnUs);
        assert_eq!(ceiling, "0");
        assert_eq!(pct, Some(0));
        assert!(!near);
    }
}
