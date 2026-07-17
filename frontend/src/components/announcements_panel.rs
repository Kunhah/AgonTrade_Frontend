// The signal writes all live in wasm-only blocks, so the `mut` bindings and helpers read as
// unused on the ssg/desktop builds.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code, unused_mut))]

//! Vault admin: write news, and optionally promote a news item to the public site banner.
//!
//! Saving always sends the whole row to `POST /announcements`, which upserts on `slug` — so
//! "create" and "edit" are the same request and editing is just loading a row back into the form.
//!
//! Date fields are UTC. The browser's `datetime-local` input has no timezone, and the frontend
//! has no timezone library, so rather than guess at the admin's offset the labels say UTC and the
//! value is sent as typed.

use dioxus::prelude::*;
use serde_json::json;

use crate::i18n::{t, Language};

#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::{grpc_json, grpc_text};

/// Only the wasm build talks to the admin API; the ssg/desktop builds render the form inert.
#[cfg(target_arch = "wasm32")]
use crate::app::VAULT_API_PREFIX;

#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct AdminAnnouncement {
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub banner_text: Option<String>,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub published: bool,
    #[serde(default)]
    pub starts_at: Option<String>,
    #[serde(default)]
    pub ends_at: Option<String>,
    /// Set once the inbox fan-out has fired; the server refuses to send twice.
    #[serde(default)]
    pub notified_at: Option<String>,
}

#[component]
pub fn AnnouncementsPanel(lang: Language) -> Element {
    let mut items = use_signal(Vec::<AdminAnnouncement>::new);
    let mut status = use_signal(|| Option::<String>::None);
    let mut error = use_signal(|| Option::<String>::None);
    let mut saving = use_signal(|| false);
    let mut reload = use_signal(|| 0u32);

    // Form fields.
    let mut slug = use_signal(String::new);
    let mut title = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut banner_text = use_signal(String::new);
    let mut image_url = use_signal(String::new);
    let mut published = use_signal(|| false);
    let mut starts_at = use_signal(String::new);
    let mut ends_at = use_signal(String::new);
    let mut notify_inbox = use_signal(|| false);
    // Tracks the loaded row's notified_at so the form can say the send already happened.
    let mut already_notified = use_signal(|| false);

    use_effect(move || {
        // Re-runs whenever `reload` changes, i.e. after every save/delete.
        let _ = reload.read();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = (&mut items, &mut error);
        }
        #[cfg(target_arch = "wasm32")]
        {
            wasm_bindgen_futures::spawn_local(async move {
                let url = format!("{}/announcements", VAULT_API_PREFIX);
                match grpc_json::<Vec<AdminAnnouncement>>("GET", &url, None).await {
                    Ok(list) => {
                        items.set(list);
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
            });
        }
    });

    let mut reset_form = move || {
        slug.set(String::new());
        title.set(String::new());
        body.set(String::new());
        banner_text.set(String::new());
        image_url.set(String::new());
        published.set(false);
        starts_at.set(String::new());
        ends_at.set(String::new());
        notify_inbox.set(false);
        already_notified.set(false);
    };

    let save = move |_| {
        let slug_v = slug.read().trim().to_string();
        let title_v = title.read().trim().to_string();
        if slug_v.is_empty() || title_v.is_empty() {
            error.set(Some(t(lang, "announcements.err_required").to_string()));
            return;
        }
        let start_v = to_utc_rfc3339(&starts_at.read());
        let end_v = to_utc_rfc3339(&ends_at.read());
        // Mirrors the server-side window check so the admin gets the error without a round trip.
        if let (Some(s), Some(e)) = (start_v.as_deref(), end_v.as_deref()) {
            if e <= s {
                error.set(Some(t(lang, "announcements.err_window").to_string()));
                return;
            }
        }
        // Mirrors validate_notify server-side: the fan-out fires at save time and nothing
        // re-checks it later, so a draft or a future-dated item cannot notify.
        let notify_v = *notify_inbox.read() && !*already_notified.read();
        if notify_v {
            if !*published.read() {
                error.set(Some(t(lang, "announcements.err_notify_draft").to_string()));
                return;
            }
            if start_v.is_some() && !starts_at.read().trim().is_empty() {
                // Cheap client-side read of "is this scheduled ahead?" — the server is the
                // authority and re-checks against its own clock.
                if is_future_utc(&starts_at.read()) {
                    error.set(Some(t(lang, "announcements.err_notify_scheduled").to_string()));
                    return;
                }
            }
        }

        let banner_v = banner_text.read().trim().to_string();
        let image_v = image_url.read().trim().to_string();
        let payload = json!({
            "slug": slug_v,
            "title": title_v,
            "body": body.read().clone(),
            "banner_text": if banner_v.is_empty() { None } else { Some(banner_v) },
            "image_url": if image_v.is_empty() { None } else { Some(image_v) },
            "published": *published.read(),
            "starts_at": start_v,
            "ends_at": end_v,
            "notify_inbox": notify_v,
        });

        error.set(None);
        status.set(None);
        saving.set(true);

        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let url = format!("{}/announcements", VAULT_API_PREFIX);
            match grpc_json::<AdminAnnouncement>("POST", &url, Some(payload.to_string())).await {
                Ok(saved) => {
                    status.set(Some(format!(
                        "{} {}",
                        t(lang, "announcements.saved"),
                        saved.slug
                    )));
                    reset_form();
                    reload.with_mut(|n| *n += 1);
                }
                Err(e) => error.set(Some(e)),
            }
            saving.set(false);
        });
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = payload;
            saving.set(false);
        }
    };

    let list = items.read().clone();
    let is_saving = *saving.read();
    let status_msg = status.read().clone();
    let error_msg = error.read().clone();

    rsx! {
        div {
            class: "card vault-section-card",
            id: "announcements",
            div {
                class: "card-body",
                h5 {
                    class: "card-title",
                    { t(lang, "announcements.title") }
                }
                p {
                    class: "text-muted",
                    style: "font-size: 0.85rem;",
                    { t(lang, "announcements.help") }
                }

                if let Some(msg) = status_msg {
                    div { class: "alert alert-success", style: "font-size: 0.85rem;", "{msg}" }
                }
                if let Some(msg) = error_msg {
                    div { class: "alert alert-danger", style: "font-size: 0.85rem;", "{msg}" }
                }

                div {
                    class: "row g-2",
                    div {
                        class: "col-md-4",
                        label { class: "form-label", { t(lang, "announcements.slug") } }
                        input {
                            class: "form-control",
                            value: "{slug}",
                            placeholder: "launch-2026-q3",
                            oninput: move |e| slug.set(e.value()),
                        }
                        div {
                            class: "form-text",
                            style: "font-size: 0.75rem;",
                            { t(lang, "announcements.slug_help") }
                        }
                    }
                    div {
                        class: "col-md-8",
                        label { class: "form-label", { t(lang, "announcements.headline") } }
                        input {
                            class: "form-control",
                            value: "{title}",
                            oninput: move |e| title.set(e.value()),
                        }
                    }
                    div {
                        class: "col-12",
                        label { class: "form-label", { t(lang, "announcements.body") } }
                        textarea {
                            class: "form-control",
                            rows: "5",
                            value: "{body}",
                            oninput: move |e| body.set(e.value()),
                        }
                        div {
                            class: "form-text",
                            style: "font-size: 0.75rem;",
                            { t(lang, "announcements.body_help") }
                        }
                    }
                    div {
                        class: "col-12",
                        label { class: "form-label", { t(lang, "announcements.banner_text") } }
                        input {
                            class: "form-control",
                            value: "{banner_text}",
                            maxlength: "240",
                            oninput: move |e| banner_text.set(e.value()),
                        }
                        div {
                            class: "form-text",
                            style: "font-size: 0.75rem;",
                            { t(lang, "announcements.banner_help") }
                        }
                    }
                    div {
                        class: "col-12",
                        label { class: "form-label", { t(lang, "announcements.image_url") } }
                        input {
                            class: "form-control",
                            r#type: "url",
                            placeholder: "https://…",
                            value: "{image_url}",
                            maxlength: "600",
                            oninput: move |e| image_url.set(e.value()),
                        }
                        div {
                            class: "form-text",
                            style: "font-size: 0.75rem;",
                            { t(lang, "announcements.image_help") }
                        }
                    }
                    div {
                        class: "col-md-6",
                        label { class: "form-label", { t(lang, "announcements.starts_at") } }
                        input {
                            class: "form-control",
                            r#type: "datetime-local",
                            value: "{starts_at}",
                            oninput: move |e| starts_at.set(e.value()),
                        }
                        div {
                            class: "form-text",
                            style: "font-size: 0.75rem;",
                            { t(lang, "announcements.starts_help") }
                        }
                    }
                    div {
                        class: "col-md-6",
                        label { class: "form-label", { t(lang, "announcements.ends_at") } }
                        input {
                            class: "form-control",
                            r#type: "datetime-local",
                            value: "{ends_at}",
                            oninput: move |e| ends_at.set(e.value()),
                        }
                        div {
                            class: "form-text",
                            style: "font-size: 0.75rem;",
                            { t(lang, "announcements.ends_help") }
                        }
                    }
                    div {
                        class: "col-12",
                        div {
                            class: "form-check",
                            input {
                                class: "form-check-input",
                                r#type: "checkbox",
                                id: "announcement-notify",
                                checked: "{notify_inbox}",
                                disabled: *already_notified.read(),
                                onchange: move |e| notify_inbox.set(e.checked()),
                            }
                            label {
                                class: "form-check-label",
                                r#for: "announcement-notify",
                                { t(lang, "announcements.notify") }
                            }
                        }
                        div {
                            class: "form-text",
                            style: "font-size: 0.75rem;",
                            if *already_notified.read() {
                                { t(lang, "announcements.notify_done") }
                            } else {
                                { t(lang, "announcements.notify_help") }
                            }
                        }
                    }
                    div {
                        class: "col-12 d-flex align-items-center gap-3",
                        div {
                            class: "form-check",
                            input {
                                class: "form-check-input",
                                r#type: "checkbox",
                                id: "announcement-published",
                                checked: "{published}",
                                onchange: move |e| published.set(e.checked()),
                            }
                            label {
                                class: "form-check-label",
                                r#for: "announcement-published",
                                { t(lang, "announcements.published") }
                            }
                        }
                        button {
                            class: "btn btn-primary-custom btn-sm",
                            disabled: is_saving,
                            onclick: save,
                            if is_saving {
                                { t(lang, "announcements.saving") }
                            } else {
                                { t(lang, "announcements.save") }
                            }
                        }
                        button {
                            class: "btn btn-outline-secondary btn-sm",
                            onclick: move |_| {
                                reset_form();
                                status.set(None);
                                error.set(None);
                            },
                            { t(lang, "announcements.new") }
                        }
                    }
                }

                hr { style: "margin: 1.25rem 0; opacity: 0.2;" }

                if list.is_empty() {
                    p {
                        class: "text-muted",
                        style: "font-size: 0.85rem;",
                        { t(lang, "announcements.none") }
                    }
                } else {
                    div {
                        class: "table-responsive",
                        table {
                            class: "table table-sm align-middle",
                            thead {
                                tr {
                                    th { { t(lang, "announcements.col_headline") } }
                                    th { { t(lang, "announcements.col_state") } }
                                    th { { t(lang, "announcements.col_window") } }
                                    th {}
                                }
                            }
                            tbody {
                                for item in list {
                                    tr {
                                        key: "{item.slug}",
                                        td {
                                            div { style: "font-weight: 600;", "{item.title}" }
                                            div {
                                                style: "font-size: 0.75rem; opacity: 0.6;",
                                                "{item.slug}"
                                            }
                                        }
                                        td {
                                            span {
                                                class: if item.published { "badge bg-success" } else { "badge bg-secondary" },
                                                if item.published {
                                                    { t(lang, "announcements.state_live") }
                                                } else {
                                                    { t(lang, "announcements.state_draft") }
                                                }
                                            }
                                            if item.banner_text.is_some() {
                                                span {
                                                    class: "badge bg-info",
                                                    style: "margin-left: 0.3rem;",
                                                    { t(lang, "announcements.state_banner") }
                                                }
                                            }
                                            if item.notified_at.is_some() {
                                                span {
                                                    class: "badge bg-dark",
                                                    style: "margin-left: 0.3rem;",
                                                    { t(lang, "announcements.state_notified") }
                                                }
                                            }
                                        }
                                        td {
                                            style: "font-size: 0.75rem; opacity: 0.75;",
                                            "{window_label(&item)}"
                                        }
                                        td {
                                            style: "text-align: right; white-space: nowrap;",
                                            button {
                                                class: "btn btn-outline-light btn-sm",
                                                onclick: {
                                                    let row = item.clone();
                                                    move |_| {
                                                        slug.set(row.slug.clone());
                                                        title.set(row.title.clone());
                                                        body.set(row.body.clone());
                                                        banner_text.set(row.banner_text.clone().unwrap_or_default());
                                                        image_url.set(row.image_url.clone().unwrap_or_default());
                                                        published.set(row.published);
                                                        starts_at.set(to_input_value(row.starts_at.as_deref()));
                                                        ends_at.set(to_input_value(row.ends_at.as_deref()));
                                                        already_notified.set(row.notified_at.is_some());
                                                        notify_inbox.set(false);
                                                        status.set(None);
                                                        error.set(None);
                                                    }
                                                },
                                                { t(lang, "announcements.edit") }
                                            }
                                            button {
                                                class: "btn btn-outline-danger btn-sm",
                                                style: "margin-left: 0.3rem;",
                                                onclick: {
                                                    let row_slug = item.slug.clone();
                                                    move |_| {
                                                        let row_slug = row_slug.clone();
                                                        #[cfg(target_arch = "wasm32")]
                                                        wasm_bindgen_futures::spawn_local(async move {
                                                            let url = format!(
                                                                "{}/announcements/{}",
                                                                VAULT_API_PREFIX, row_slug
                                                            );
                                                            // grpc_text, not grpc_json: delete answers
                                                            // 204 with an empty body, which json
                                                            // deserialization would reject as EOF.
                                                            match grpc_text("DELETE", &url, None).await {
                                                                Ok(_) => reload.with_mut(|n| *n += 1),
                                                                Err(e) => error.set(Some(e)),
                                                            }
                                                        });
                                                        #[cfg(not(target_arch = "wasm32"))]
                                                        let _ = row_slug;
                                                    }
                                                },
                                                { t(lang, "announcements.delete") }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// `datetime-local` yields `YYYY-MM-DDTHH:MM` (sometimes with seconds) and carries no timezone.
/// The form labels the fields UTC, so the value is stamped as UTC rather than shifted.
fn to_utc_rfc3339(raw: &str) -> Option<String> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    let with_seconds = if value.matches(':').count() == 1 {
        format!("{value}:00")
    } else {
        value.to_string()
    };
    Some(format!("{with_seconds}Z"))
}

/// Inverse of `to_utc_rfc3339`: RFC3339 back to what the input expects.
fn to_input_value(raw: Option<&str>) -> String {
    raw.map(|v| v.chars().take(16).collect())
        .unwrap_or_default()
}

/// Compare two `YYYY-MM-DDTHH:MM` UTC strings.
///
/// ISO-8601 is fixed-width and big-endian, so lexicographic order is chronological order — which
/// is why this needs no date library. Both sides are truncated to the minute first; a value that
/// isn't a full minute stamp is treated as "not future" and left for the server to judge.
fn is_future_against(value: &str, now_utc: &str) -> bool {
    let value: String = value.trim().chars().take(16).collect();
    if value.len() < 16 {
        return false;
    }
    value.as_str() > now_utc
}

/// Current UTC truncated to the minute, in the same shape as `datetime-local`.
#[cfg(target_arch = "wasm32")]
fn now_utc_minute() -> String {
    let iso: String = js_sys::Date::new_0().to_iso_string().into();
    iso.chars().take(16).collect()
}

fn is_future_utc(value: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        is_future_against(value, &now_utc_minute())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        // No clock outside the browser build; the server re-checks regardless.
        let _ = value;
        false
    }
}

fn window_label(item: &AdminAnnouncement) -> String {
    let start = item.starts_at.as_deref().unwrap_or("—");
    let end = item.ends_at.as_deref().unwrap_or("—");
    format!(
        "{} → {}",
        start.chars().take(16).collect::<String>(),
        end.chars().take(16).collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn datetime_local_gets_seconds_and_utc_marker() {
        assert_eq!(
            to_utc_rfc3339("2026-07-15T14:30").as_deref(),
            Some("2026-07-15T14:30:00Z")
        );
    }

    #[test]
    fn datetime_local_with_seconds_is_not_double_padded() {
        assert_eq!(
            to_utc_rfc3339("2026-07-15T14:30:45").as_deref(),
            Some("2026-07-15T14:30:45Z")
        );
    }

    #[test]
    fn empty_datetime_is_none() {
        assert_eq!(to_utc_rfc3339("   "), None);
        assert_eq!(to_utc_rfc3339(""), None);
    }

    #[test]
    fn iso_minute_strings_compare_chronologically() {
        let now = "2026-07-15T14:30";
        assert!(is_future_against("2026-07-15T14:31", now));
        assert!(is_future_against("2026-07-16T00:00", now));
        assert!(is_future_against("2027-01-01T00:00", now));
        assert!(!is_future_against("2026-07-15T14:29", now));
        assert!(!is_future_against("2026-07-15T14:30", now), "same minute is not future");
        assert!(!is_future_against("2025-12-31T23:59", now));
    }

    #[test]
    fn year_rollover_and_month_padding_order_correctly() {
        // The cases a naive numeric parse would get wrong but fixed-width ISO gets right.
        assert!(is_future_against("2026-10-01T00:00", "2026-09-30T23:59"));
        assert!(!is_future_against("2026-09-30T23:59", "2026-10-01T00:00"));
    }

    #[test]
    fn incomplete_stamps_are_not_treated_as_future() {
        assert!(!is_future_against("", "2026-07-15T14:30"));
        assert!(!is_future_against("2026-07-15", "2026-07-15T14:30"));
    }

    #[test]
    fn seconds_are_truncated_before_comparing() {
        // to_utc_rfc3339 may carry seconds; comparison is minute-resolution.
        assert!(!is_future_against("2026-07-15T14:30:59", "2026-07-15T14:30"));
    }

    #[test]
    fn rfc3339_round_trips_back_into_the_input() {
        let stored = to_utc_rfc3339("2026-07-15T14:30").unwrap();
        assert_eq!(to_input_value(Some(&stored)), "2026-07-15T14:30");
        assert_eq!(to_input_value(None), "");
    }
}
