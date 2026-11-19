//! HTTP status for the SPA fallback, plus a hand-maintained redirect map.
//!
//! `ServeDir` answers every path it has no file for with `index.html` and a
//! **200**. That shell is `noindex` with a canonical pointing home, so a crawler
//! sees an empty success page for any typo, removed page or URL an AI assistant
//! invented ("soft 404"). This layer fixes the status without changing what a
//! person sees:
//!
//! 1. **Redirects** — `redirects.json` (exact path → target) is checked first and
//!    answered with a 301. Use it when a missing URL clearly maps to a live page:
//!    a moved page, or a path AI assistants keep linking to. Do not point every
//!    missing path at the homepage.
//! 2. **Language aliases** — `/en/…`, `/pt/…`, `/es-es/…` are accepted by the
//!    client router but duplicate the canonical `/en-us/`, `/pt-br/`, `/es/` URLs,
//!    so they get a 301 to the canonical prefix.
//! 3. **404** — when the fallback served `index.html` for a path with no
//!    prerendered file, and the path is not a client-rendered app view, the
//!    status becomes 404. The body is still the app shell, so the visitor gets
//!    the client-side NotFound page with navigation.
//!
//! Every 404 is logged with the marker `spa_404`, its referer and user agent.
//! Grep those lines (or point aeo-monitor `analyze_bot_log` at the proxy log)
//! to find the missing URLs AI assistants send people to, then either add a
//! redirect, build the page if it deserves to exist, or leave the 404.

use std::{
    collections::HashMap,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderValue, Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Redirect, Response},
};

/// Canonical language prefixes (`Language::as_path`).
const LANGS: &[&str] = &["en-us", "pt-br", "es"];

/// Alias → canonical prefix, mirroring `match_supported_language` in
/// `frontend/src/i18n.rs`.
const LANG_ALIASES: &[(&str, &str)] = &[
    ("en", "en-us"),
    ("en_gb", "en-us"),
    ("en-au", "en-us"),
    ("pt", "pt-br"),
    ("pt_pt", "pt-br"),
    ("es-es", "es"),
    ("es_mx", "es"),
];

/// First path segments (after an optional language prefix) that are rendered
/// client-side and are not all prerendered: account and app views. A missing
/// file under one of these stays a 200 because the client router owns it.
/// Public content (blog, trade, compare, tools, guides…) is fully prerendered,
/// so a missing file there is a real 404.
const APP_SEGMENTS: &[&str] = &[
    "affiliate",
    "agent",
    "analytics",
    "arbitrage",
    "automation",
    "bots",
    "business",
    "dashboard",
    "evm",
    "funds",
    "login",
    "marketplace",
    "markets",
    "options",
    "portfolio",
    "profile",
    "register",
    "reseller",
    "reset-password",
    "scanner",
    "solana",
    "vault-9f3c7b",
];

/// Every first segment the client router knows (from `#[route]` in
/// `frontend/src/app.rs`). A bare path like `/tools` is an "Auto" route that
/// redirects client-side to the visitor's language, so it keeps its 200. The
/// test below fails if `app.rs` gains a segment missing from this list.
const ROUTE_SEGMENTS: &[&str] = &[
    "affiliate", "agent", "analytics", "arbitrage", "arbitrage-terminal", "automation",
    "backtest", "beginner-guide", "blog", "bot-json-guide", "bots", "broker-api-guide",
    "business", "compare", "copy-trading", "copyright", "dashboard", "download", "evm",
    "freebies", "funds", "login", "marketplace", "markets", "news", "options", "portfolio",
    "privacy", "profile", "register", "reseller", "reset-password", "scanner", "solana",
    "support", "terms", "tools", "trade", "trade-on", "trading-presets", "vault-9f3c7b",
];

#[derive(Clone)]
pub struct SpaStatus {
    web_dist: PathBuf,
    redirects: Arc<HashMap<String, String>>,
}

impl SpaStatus {
    /// Loads `REDIRECTS_FILE`, else `<web_dist>/redirects.json`. A missing or
    /// invalid file means "no redirects" (logged), never a startup failure.
    pub fn new(web_dist: impl Into<PathBuf>) -> Self {
        let web_dist = web_dist.into();
        let file = std::env::var("REDIRECTS_FILE")
            .map(PathBuf::from)
            .unwrap_or_else(|_| web_dist.join("redirects.json"));
        let redirects = load_redirects(&file);
        tracing::info!(count = redirects.len(), file = %file.display(), "spa redirects loaded");
        Self {
            web_dist,
            redirects: Arc::new(redirects),
        }
    }
}

fn load_redirects(file: &Path) -> HashMap<String, String> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return HashMap::new();
    };
    match serde_json::from_str::<HashMap<String, String>>(&text) {
        Ok(map) => map
            .into_iter()
            .filter(|(from, to)| from.starts_with('/') && !from.starts_with("/_") && !to.is_empty())
            .map(|(from, to)| (normalize(&from), to))
            .collect(),
        Err(err) => {
            tracing::warn!("redirects file {} is not a JSON object of strings: {err}", file.display());
            HashMap::new()
        }
    }
}

/// Lowercase-insensitive is deliberately NOT applied: paths are case-sensitive.
/// Only the trailing slash is normalised so `/a` and `/a/` share one entry.
fn normalize(path: &str) -> String {
    if path.len() > 1 {
        path.trim_end_matches('/').to_string()
    } else {
        path.to_string()
    }
}

fn segments(path: &str) -> Vec<&str> {
    path.split('/').filter(|s| !s.is_empty()).collect()
}

/// `/pt/blog/x?y` → `/pt-br/blog/x?y` when the first segment is an alias.
fn canonical_language_path(path: &str) -> Option<String> {
    let first = segments(path).into_iter().next()?;
    let (_, canonical) = LANG_ALIASES
        .iter()
        .find(|(alias, _)| alias.eq_ignore_ascii_case(first))?;
    Some(format!("/{canonical}{}", &path[1 + first.len()..]))
}

/// Does the build output hold a file for this path (as `ServeDir` resolves it)?
fn has_file(web_dist: &Path, path: &str) -> bool {
    let mut full = web_dist.to_path_buf();
    for component in Path::new(path.trim_start_matches('/')).components() {
        match component {
            Component::Normal(part) => full.push(part),
            Component::CurDir => {}
            // `..` or a root/prefix: never resolve outside web-dist.
            _ => return false,
        }
    }
    full.is_file() || full.join("index.html").is_file()
}

/// Is `path` (without its trailing slash) a prerendered page directory, i.e. does
/// `<web_dist>/<path>/index.html` exist? Same traversal rules as `has_file`.
fn has_index_dir(web_dist: &Path, path: &str) -> bool {
    let mut full = web_dist.to_path_buf();
    for component in Path::new(path.trim_start_matches('/')).components() {
        match component {
            Component::Normal(part) => full.push(part),
            Component::CurDir => {}
            _ => return false,
        }
    }
    full != web_dist && full.join("index.html").is_file()
}

/// Should a path with no prerendered file keep the SPA's 200?
fn is_client_route(path: &str) -> bool {
    let segs = segments(path);
    match segs.first() {
        None => true,
        Some(first) if LANGS.contains(first) => match segs.get(1) {
            None => true,
            Some(second) => APP_SEGMENTS.contains(second),
        },
        Some(first) => segs.len() == 1 && ROUTE_SEGMENTS.contains(first) || APP_SEGMENTS.contains(first),
    }
}

pub async fn spa_status(
    State(state): State<SpaStatus>,
    request: Request<Body>,
    next: Next,
) -> Response {
    if request.method() != Method::GET && request.method() != Method::HEAD {
        return next.run(request).await;
    }
    let path = request.uri().path().to_string();
    let query = request.uri().query().map(|q| format!("?{q}")).unwrap_or_default();

    if let Some(target) = state.redirects.get(&normalize(&path)) {
        return Redirect::permanent(&format!("{target}{query}")).into_response();
    }
    if let Some(canonical) = canonical_language_path(&path) {
        return Redirect::permanent(&format!("{canonical}{query}")).into_response();
    }
    // `/en-us/blog` -> `/en-us/blog/` when that page is prerendered. ServeDir would do this
    // itself, but with a 307 (temporary), which tells crawlers the slash-less URL may come back
    // and splits link signals between two forms (audit AG-042). 308 is permanent, keeps the method.
    if !path.ends_with('/') && has_index_dir(&state.web_dist, &path) {
        return Redirect::permanent(&format!("{path}/{query}")).into_response();
    }

    let referer = request
        .headers()
        .get(header::REFERER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let user_agent = request
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    let mut response = next.run(request).await;
    let is_html_200 = response.status() == StatusCode::OK
        && response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|ct| ct.starts_with("text/html"));
    if is_html_200 && !has_file(&state.web_dist, &path) && !is_client_route(&path) {
        *response.status_mut() = StatusCode::NOT_FOUND;
        response
            .headers_mut()
            .insert("x-robots-tag", HeaderValue::from_static("noindex"));
        // Default target (agontrade_backend::spa_status) so the production
        // RUST_LOG filter `warn,agontrade_backend=info` keeps it. Grep "spa_404".
        tracing::info!(path = %path, referer = %referer, user_agent = %user_agent, "spa_404: missing page served as 404");
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_paths_without_files_are_not_client_routes() {
        assert!(!is_client_route("/en-us/made-up"));
        assert!(!is_client_route("/en-us/blog/not-a-post"));
        assert!(!is_client_route("/pt-br/compare/nobody/"));
        assert!(!is_client_route("/made-up/page"));
        assert!(!is_client_route("/en-us/pricing/"));
    }

    #[test]
    fn app_views_and_auto_routes_keep_200() {
        assert!(is_client_route("/"));
        assert!(is_client_route("/en-us/"));
        assert!(is_client_route("/en-us/dashboard/bots/123"));
        assert!(is_client_route("/es/profile"));
        assert!(is_client_route("/tools"));
        assert!(is_client_route("/dashboard/x"));
    }

    #[test]
    fn language_aliases_redirect_to_canonical() {
        assert_eq!(canonical_language_path("/pt/blog/x").as_deref(), Some("/pt-br/blog/x"));
        assert_eq!(canonical_language_path("/en").as_deref(), Some("/en-us"));
        assert_eq!(canonical_language_path("/en-us/blog").as_deref(), None);
        assert_eq!(canonical_language_path("/energy").as_deref(), None);
    }

    #[test]
    fn prerendered_directories_get_a_slash() {
        let dir = std::env::temp_dir().join(format!("spa-slash-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("en-us/blog")).unwrap();
        std::fs::write(dir.join("en-us/blog/index.html"), "x").unwrap();
        assert!(has_index_dir(&dir, "/en-us/blog"));
        assert!(!has_index_dir(&dir, "/en-us/login"));
        assert!(!has_index_dir(&dir, "/../etc"));
        assert!(!has_index_dir(&dir, "/"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn file_lookup_never_escapes_web_dist() {
        assert!(!has_file(Path::new("/tmp/nonexistent-web-dist"), "/../etc/passwd"));
    }

    /// Keeps the segment lists honest: every first segment the client router
    /// declares must be known here, or a new public section would 404.
    #[test]
    fn route_segments_match_frontend_router() {
        let app = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../frontend/src/app.rs"))
            .expect("frontend/src/app.rs");
        for line in app.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("#[route(\"") else { continue };
            let route = rest.split('"').next().unwrap_or("");
            let segs: Vec<&str> = route.split('/').filter(|s| !s.is_empty()).collect();
            let first = match segs.first() {
                Some(&":lang") => segs.get(1).copied(),
                other => other.copied(),
            };
            let Some(first) = first else { continue };
            if first.starts_with(':') {
                continue;
            }
            let first = first.split('?').next().unwrap_or(first);
            assert!(
                ROUTE_SEGMENTS.contains(&first),
                "app.rs route {route} has segment `{first}` missing from spa_status::ROUTE_SEGMENTS"
            );
        }
    }
}
