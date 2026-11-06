//! Self-reported discovery: the optional "How did you hear about us?" answer
//! given on the register form.
//!
//! This is the *self-reported* attribution signal (AEO course, 4.4). It is kept
//! apart from the tracked-link and `?origin=` attribution in `marketing_links`
//! on purpose: an answer is what the person remembers, not what a referrer
//! proved, and AI assistants often send no referrer at all. Report the two side
//! by side; never merge them into one channel number.
//!
//! Privacy: the question is optional, the answer is one value from a fixed list
//! plus an optional short note, and nothing else (no email, IP or user agent) is
//! stored with it. Deleting the user deletes the answer (`ON DELETE CASCADE`).

use sqlx::PgPool;
use uuid::Uuid;

/// Allowed answers. The register form offers exactly these values; anything
/// else is dropped rather than stored.
pub const SOURCES: &[&str] = &[
    "chatgpt",
    "other_ai",
    "google",
    "youtube",
    "x_twitter",
    "community",
    "friend",
    "other",
];

/// Longest optional note kept, in characters.
pub const DETAIL_MAX_CHARS: usize = 120;

pub const SCHEMA: [&str; 2] = [
    r#"
    CREATE TABLE IF NOT EXISTS signup_discovery_reports (
        user_id UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
        source TEXT NOT NULL,
        detail TEXT,
        reported_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
    )
    "#,
    "CREATE INDEX IF NOT EXISTS signup_discovery_reports_source_idx ON signup_discovery_reports(source, reported_at DESC)",
];

/// Returns the canonical source value, or `None` when the visitor skipped the
/// question or sent something that is not on the list.
pub fn sanitize_source(raw: Option<&str>) -> Option<&'static str> {
    let value = raw?.trim().to_ascii_lowercase();
    SOURCES.iter().copied().find(|allowed| *allowed == value)
}

/// Trims, collapses whitespace, strips control characters and caps the note.
pub fn sanitize_detail(raw: Option<&str>) -> Option<String> {
    let cleaned: String = raw?
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|ch| !ch.is_control())
        .take(DETAIL_MAX_CHARS)
        .collect();
    let cleaned = cleaned.trim().to_string();
    (!cleaned.is_empty()).then_some(cleaned)
}

/// Stores the answer for a newly created account. Best effort: a failure here
/// must never block the signup, so it is logged and swallowed.
pub async fn record(pool: &PgPool, user_id: Uuid, source: Option<&str>, detail: Option<&str>) {
    let Some(source) = sanitize_source(source) else {
        return;
    };
    let detail = sanitize_detail(detail);
    if let Err(err) = sqlx::query(
        "INSERT INTO signup_discovery_reports (user_id, source, detail, reported_at) \
         VALUES ($1, $2, $3, NOW()) ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(user_id)
    .bind(source)
    .bind(detail)
    .execute(pool)
    .await
    {
        tracing::warn!("signup discovery insert failed: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_listed_sources() {
        assert_eq!(sanitize_source(Some(" ChatGPT ")), Some("chatgpt"));
        assert_eq!(sanitize_source(Some("other_ai")), Some("other_ai"));
        assert_eq!(sanitize_source(Some("tiktok")), None);
        assert_eq!(sanitize_source(Some("")), None);
        assert_eq!(sanitize_source(None), None);
    }

    #[test]
    fn detail_is_cleaned_and_capped() {
        assert_eq!(sanitize_detail(Some("  Perplexity \n answer ")), Some("Perplexity answer".into()));
        assert_eq!(sanitize_detail(Some("   ")), None);
        let long = "x".repeat(500);
        assert_eq!(sanitize_detail(Some(&long)).unwrap().chars().count(), DETAIL_MAX_CHARS);
    }
}
