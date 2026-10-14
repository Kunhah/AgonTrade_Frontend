// "Login with SSO" button rendered on the login page.
//
// The user-facing surface that completes SAML. Two render modes:
//   - When the active tenant is already known (white-label deployment
//     under a custom domain, or `?tenant=<uuid>` query param): we
//     render a single big "Continue with SSO" button that hits the
//     org's SP-initiated login URL directly.
//   - Otherwise: a small disclosure section invites the user to enter
//     their org ID. We don't have email→org mapping yet; that's a
//     follow-up for a polished "Sign in with your work email" flow.

use dioxus::prelude::*;

use crate::branding::Branding;
use crate::i18n::{t, Language};

#[component]
pub fn SsoLoginButton(lang: Language) -> Element {
    let language = lang;
    let branding = use_context::<Signal<Branding>>();
    let known_tenant = branding.read().org_id.clone();
    let mut manual_org_id = use_signal(String::new);
    let mut show_manual = use_signal(|| false);
    let mut error_message = use_signal(|| Option::<String>::None);

    // The action is small and repeats in two onclick handlers; inline
    // it as an `Fn` we can clone freely. Dioxus's signals are `Copy`
    // (small wrappers around Rc), so capturing them by value into the
    // closure is cheap.
    let go_to_sso = std::rc::Rc::new(move |raw_org_id: String| {
        let mut error_message = error_message;
        let trimmed = raw_org_id.trim();
        if trimmed.is_empty() {
            error_message.set(Some(
                t(language, "login.sso.error.empty_org").to_string(),
            ));
            return;
        }
        if !looks_like_uuid(trimmed) {
            error_message.set(Some(
                t(language, "login.sso.error.invalid_org").to_string(),
            ));
            return;
        }
        error_message.set(None);
        // Server-side handler decodes `relay_state` and refuses any
        // off-domain redirect. Hard-coding `/dashboard` here keeps the
        // happy path the same regardless of the customer's deployment.
        let url = format!(
            "/api/orgs/{}/sso/saml/login?relay_state=/dashboard",
            trimmed
        );
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(window) = web_sys::window() {
                let _ = window.location().set_href(&url);
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = url;
    });

    // Three render states with deliberately asymmetric prominence:
    //
    //   1. `known_tenant` is Some (branded subdomain or `?tenant=…`) —
    //      a customer landing here is *expected* to use SSO; show the
    //      big primary-style button.
    //   2. `show_manual` is true — the user clicked the discreet link
    //      below and we need a real form for the org-ID input.
    //   3. Neither — render only a small text link tucked under the
    //      password form. The vast majority of the userbase is retail
    //      and would never click an SSO control; making it prominent
    //      adds visual noise without paying for itself.
    rsx! {
        if let Some(org_id) = known_tenant.clone() {
            div { class: "agon-panel agon-panel--tight",
                style: "margin-bottom: 1rem; display: flex; flex-direction: column; gap: 0.6rem;",
                {
                    let go = go_to_sso.clone();
                    rsx! {
                        button {
                            class: "btn btn-primary-custom",
                            style: "width: 100%; padding: 0.7rem 1rem;",
                            onclick: move |_| go(org_id.clone()),
                            { t(language, "login.sso.button_branded") }
                        }
                    }
                }
                p {
                    style: "margin: 0; font-size: 0.85rem; color: var(--agon-muted-ink, rgba(244, 241, 234, 0.6));",
                    { t(language, "login.sso.hint_branded") }
                }
            }
        } else if *show_manual.read() {
            // Manual org-ID flow — same panel chrome so the form fields
            // sit in a clear container while they are active.
            div { class: "agon-panel agon-panel--tight",
                style: "margin-bottom: 1rem; display: flex; flex-direction: column; gap: 0.6rem;",
                label {
                    style: "display: flex; flex-direction: column; gap: 0.3rem; font-size: 0.85rem;",
                    span { { t(language, "login.sso.org_id_label") } }
                    input {
                        r#type: "text",
                        class: "form-control",
                        placeholder: t(language, "login.sso.org_id_placeholder"),
                        value: "{manual_org_id}",
                        oninput: move |evt| manual_org_id.set(evt.value()),
                    }
                }
                if let Some(err) = error_message.read().clone() {
                    div { class: "agon-form-error", style: "font-size: 0.85rem;", "{err}" }
                }
                div { style: "display: flex; gap: 0.5rem;",
                    {
                        let go = go_to_sso.clone();
                        rsx! {
                            button {
                                class: "btn btn-primary-custom",
                                style: "flex: 1; padding: 0.6rem 1rem;",
                                onclick: move |_| {
                                    let value = manual_org_id.read().clone();
                                    go(value);
                                },
                                { t(language, "login.sso.button_continue") }
                            }
                        }
                    }
                    button {
                        class: "btn btn-outline-custom",
                        style: "padding: 0.6rem 1rem;",
                        onclick: move |_| {
                            show_manual.set(false);
                            error_message.set(None);
                        },
                        { t(language, "login.sso.cancel") }
                    }
                }
            }
        } else {
            // Unbranded fallback — a single discreet link. No panel,
            // no full-width button, no hint paragraph.
            div {
                style: "margin: 0.5rem 0 0.75rem; text-align: center; font-size: 0.82rem;",
                a {
                    href: "#",
                    style: "color: var(--agon-muted-ink, rgba(244, 241, 234, 0.55)); text-decoration: underline; cursor: pointer;",
                    onclick: move |evt| {
                        evt.prevent_default();
                        show_manual.set(true);
                    },
                    { t(language, "login.sso.link_unbranded") }
                }
            }
        }
    }
}

/// Accepts a standard 8-4-4-4-12 hex UUID. We deliberately don't
/// validate the version/variant bits — that's the server's job.
fn looks_like_uuid(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, b) in bytes.iter().enumerate() {
        let expect_dash = matches!(i, 8 | 13 | 18 | 23);
        if expect_dash {
            if *b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_like_uuid_accepts_valid_format() {
        assert!(looks_like_uuid("11111111-2222-3333-4444-555555555555"));
        assert!(looks_like_uuid("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"));
        assert!(looks_like_uuid("ABCDEFAB-CDEF-ABCD-EFAB-CDEFABCDEFAB"));
    }

    #[test]
    fn looks_like_uuid_rejects_invalid() {
        assert!(!looks_like_uuid(""));
        assert!(!looks_like_uuid("not-a-uuid"));
        assert!(!looks_like_uuid("11111111222233334444555555555555")); // no dashes
        assert!(!looks_like_uuid("11111111-2222-3333-4444-55555555555")); // 35 chars
        assert!(!looks_like_uuid("11111111-2222-3333-4444-5555555555555")); // 37 chars
        assert!(!looks_like_uuid("ggggggggg-2222-3333-4444-555555555555")); // non-hex
    }
}
