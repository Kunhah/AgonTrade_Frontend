//! Server-side language redirect for un-prefixed SPA paths.
//!
//! Pre-WASM: when a visitor hits `/`, `/dashboard`, `/blog`, etc. (no
//! `/{lang}/` prefix), we used to fall back to a static HTML that ran an
//! inline script doing `window.location.replace('/en-us/...')`. That cost a
//! second full HTTP round trip on top of the WASM bundle download. This
//! middleware short-circuits that: it reads `Accept-Language` on the first
//! request and emits a 302 to the localized path, so the browser only ever
//! loads one HTML document.

use axum::{
    body::Body,
    http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};

/// First path segments that map to a language-aware SPA route. If a request's
/// first path segment is in this set and it's NOT one of our supported
/// language codes, we redirect to `/{lang}/<path>`.
const APP_ROUTE_FIRST_SEGMENTS: &[&str] = &[
    "blog",
    "answers",
    "dashboard",
    "analytics",
    "agent",
    "vault-9f3c7b",
    "register",
    "login",
    "reset-password",
    "freebies",
    // Covers "/tools" and every "/tools/<name>": the check is on the first
    // segment, so each tool inherits the redirect without its own entry.
    "tools",
    "affiliate",
    "reseller",
    "profile",
    "business",
    "privacy",
    "terms",
    "marketplace",
    "backtest",
    "copy-trading",
    "beginner-guide",
    "broker-api-guide",
    "bot-json-guide",
];

const SUPPORTED_LANGS: &[&str] = &["en-us", "pt-br", "es"];

/// Parse `Accept-Language` and pick one of our three supported codes.
/// Falls back to `en-us` when nothing matches or the header is missing.
pub fn detect_language(headers: &HeaderMap) -> &'static str {
    let Some(raw) = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
    else {
        return "en-us";
    };

    // Parse comma-separated entries with optional `;q=` quality. Sort by
    // quality desc, then by original order.
    let mut entries: Vec<(f32, usize, String)> = raw
        .split(',')
        .enumerate()
        .filter_map(|(idx, item)| {
            let item = item.trim();
            if item.is_empty() {
                return None;
            }
            let mut parts = item.split(';');
            let tag = parts.next()?.trim().to_ascii_lowercase();
            let mut quality: f32 = 1.0;
            for param in parts {
                let param = param.trim();
                if let Some(rest) = param.strip_prefix("q=") {
                    if let Ok(parsed) = rest.parse::<f32>() {
                        quality = parsed;
                    }
                }
            }
            Some((quality, idx, tag))
        })
        .collect();
    entries.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.1.cmp(&b.1))
    });

    for (_q, _idx, tag) in &entries {
        if let Some(matched) = match_lang(tag) {
            return matched;
        }
    }
    "en-us"
}

fn match_lang(tag: &str) -> Option<&'static str> {
    // Mirror the client-side rules in `frontend/src/i18n.rs::match_supported_language`.
    match tag {
        "pt-br" | "pt" | "pt_pt" => Some("pt-br"),
        "es" | "es-es" | "es_mx" => Some("es"),
        "en-us" | "en" | "en_gb" | "en-au" => Some("en-us"),
        _ => None,
    }
}

/// If `path` is an un-prefixed SPA route, return the localized target path
/// (without query/fragment — caller appends those).
pub fn redirect_target_path(path: &str, lang: &str) -> Option<String> {
    // Treat root as a special case: `/` → `/{lang}/`.
    if path == "/" || path.is_empty() {
        return Some(format!("/{}/", lang));
    }

    // Take the first path segment (between leading `/` and next `/`).
    let stripped = path.strip_prefix('/').unwrap_or(path);
    let first = stripped.split('/').next().unwrap_or("");

    // Already language-prefixed? Pass through.
    if SUPPORTED_LANGS.contains(&first) {
        return None;
    }

    if APP_ROUTE_FIRST_SEGMENTS.contains(&first) {
        return Some(format!("/{}{}", lang, path));
    }

    None
}

pub async fn middleware(req: Request<Body>, next: Next) -> Response {
    // Only intercept document navigations. POST/PUT/etc. and CORS preflight
    // OPTIONS requests must reach their real handlers.
    if !matches!(req.method(), &Method::GET | &Method::HEAD) {
        return next.run(req).await;
    }

    let path = req.uri().path().to_string();
    let lang = detect_language(req.headers());
    let Some(mut target) = redirect_target_path(&path, lang) else {
        return next.run(req).await;
    };

    if let Some(query) = req.uri().query() {
        target.push('?');
        target.push_str(query);
    }

    let mut response = (StatusCode::FOUND, [(header::LOCATION, target)]).into_response();
    let headers = response.headers_mut();
    // Different visitors get different redirects based on their language —
    // tell shared caches to vary on Accept-Language and not to store the
    // pre-redirect document.
    headers.insert(header::VARY, HeaderValue::from_static("Accept-Language"));
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store, max-age=0"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers_with(accept: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(
            header::ACCEPT_LANGUAGE,
            HeaderValue::from_str(accept).unwrap(),
        );
        h
    }

    #[test]
    fn detect_language_defaults_to_en_us() {
        let h = HeaderMap::new();
        assert_eq!(detect_language(&h), "en-us");
    }

    #[test]
    fn detect_language_picks_pt_br() {
        let h = headers_with("pt-BR,pt;q=0.9,en;q=0.5");
        assert_eq!(detect_language(&h), "pt-br");
    }

    #[test]
    fn detect_language_picks_es_from_es_mx() {
        let h = headers_with("es-MX,es;q=0.9");
        assert_eq!(detect_language(&h), "es");
    }

    #[test]
    fn detect_language_respects_quality_ordering() {
        // Browser sends en first but lower quality than pt.
        let h = headers_with("en;q=0.2, pt-BR;q=0.9");
        assert_eq!(detect_language(&h), "pt-br");
    }

    #[test]
    fn detect_language_falls_back_when_unsupported() {
        let h = headers_with("fr-FR,de;q=0.5");
        assert_eq!(detect_language(&h), "en-us");
    }

    #[test]
    fn redirect_target_root() {
        assert_eq!(
            redirect_target_path("/", "en-us").as_deref(),
            Some("/en-us/")
        );
        assert_eq!(
            redirect_target_path("/", "pt-br").as_deref(),
            Some("/pt-br/")
        );
    }

    #[test]
    fn redirect_target_known_un_prefixed_paths() {
        assert_eq!(
            redirect_target_path("/dashboard", "en-us").as_deref(),
            Some("/en-us/dashboard")
        );
        assert_eq!(
            redirect_target_path("/blog/some-post", "pt-br").as_deref(),
            Some("/pt-br/blog/some-post")
        );
        assert_eq!(
            redirect_target_path("/register/success", "es").as_deref(),
            Some("/es/register/success")
        );
        assert_eq!(
            redirect_target_path("/vault-9f3c7b", "en-us").as_deref(),
            Some("/en-us/vault-9f3c7b")
        );
    }

    #[test]
    fn redirect_target_passes_through_already_localized() {
        assert!(redirect_target_path("/en-us/dashboard", "pt-br").is_none());
        assert!(redirect_target_path("/pt-br", "pt-br").is_none());
        assert!(redirect_target_path("/es/blog/foo", "en-us").is_none());
    }

    #[test]
    fn redirect_target_passes_through_non_app_paths() {
        assert!(redirect_target_path("/api/users/me", "en-us").is_none());
        assert!(redirect_target_path("/static/bootstrap.js", "en-us").is_none());
        assert!(redirect_target_path("/images/logo.png", "en-us").is_none());
        assert!(redirect_target_path("/sitemap.xml", "en-us").is_none());
        assert!(redirect_target_path("/robots.txt", "en-us").is_none());
        assert!(redirect_target_path("/favicon.ico", "en-us").is_none());
        assert!(redirect_target_path("/agontrade_frontend.js", "en-us").is_none());
    }
}
