use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use sha2::{Digest, Sha256};

use dioxus::prelude::*;
use epochalquant_frontend::{
    app::{AppWithHistory, CRITICAL_BOOT_CSS, MOBILE_FIXES_CSS},
    i18n::{available_languages, t, Language},
    pages::blog::get_blog_posts,
    seo::{
        affiliate_seo, analytics_seo, beginner_guide_seo, blog_seo, broker_api_guide_seo,
        console_seo, copy_trading_seo, dashboard_seo, download_seo, home_seo, login_seo,
        profile_seo, register_seo, reset_password_seo, SeoContent,
    },
};
use serde_json::json;

const SITE_NAME: &str = "EpochalQuant Trading";
const OG_IMAGE: &str = "/images/TradingUpscaled.jpeg";
const DEFAULT_SITE_URL: &str = "https://epochalquant.trading";
// Used only when the WASM bundle isn't on disk yet (rare: SSG run before
// `dx build` / `wasm-pack`). Real prod runs always derive the version from
// the WASM bytes via `frontend_asset_version()` so the cache-bust string is
// guaranteed to change whenever the WASM changes — preventing the JS/WASM
// mismatch that breaks `WebAssembly.instantiate()` on stale CDN cache pairs.
const FRONTEND_ASSET_VERSION_FALLBACK: &str = "2026-05-12-wasm-mismatch-fix-v1";

static FRONTEND_ASSET_VERSION: OnceLock<String> = OnceLock::new();

fn frontend_asset_version() -> &'static str {
    FRONTEND_ASSET_VERSION
        .get_or_init(|| {
            let candidate_paths = [
                std::env::var("FRONTEND_WASM_PATH").ok().map(PathBuf::from),
                std::env::var("SSG_OUT_DIR")
                    .ok()
                    .map(|d| PathBuf::from(d).join("epochalquant_frontend_bg.wasm")),
                Some(PathBuf::from("../web-dist/epochalquant_frontend_bg.wasm")),
                Some(PathBuf::from("web-dist/epochalquant_frontend_bg.wasm")),
            ];
            for path in candidate_paths.into_iter().flatten() {
                if let Ok(bytes) = fs::read(&path) {
                    let mut hasher = Sha256::new();
                    hasher.update(&bytes);
                    let digest = hasher.finalize();
                    let hex_digest = hex::encode(digest);
                    let version = format!("wasm-{}", &hex_digest[..16]);
                    eprintln!(
                        "[ssg] derived FRONTEND_ASSET_VERSION={} from {} ({} bytes)",
                        version,
                        path.display(),
                        bytes.len()
                    );
                    return version;
                }
            }
            eprintln!(
                "[ssg] WARN: WASM bundle not found; using fallback FRONTEND_ASSET_VERSION={}",
                FRONTEND_ASSET_VERSION_FALLBACK
            );
            FRONTEND_ASSET_VERSION_FALLBACK.to_string()
        })
        .as_str()
}

fn site_url() -> String {
    std::env::var("EPOCHALQUANT_SITE_URL")
        .or_else(|_| std::env::var("SITE_URL"))
        .unwrap_or_else(|_| DEFAULT_SITE_URL.to_string())
}

fn absolute_url(base: &str, path: &str) -> String {
    if path.starts_with("http://") || path.starts_with("https://") {
        return path.to_string();
    }

    let trimmed_base = base.trim_end_matches('/');
    let trimmed_path = path.trim_start_matches('/');
    if trimmed_path.is_empty() {
        format!("{}/", trimmed_base)
    } else {
        format!("{}/{}", trimmed_base, trimmed_path)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();

    let out_dir = PathBuf::from(std::env::var("SSG_OUT_DIR").unwrap_or_else(|_| "../web-dist".into()));
    fs::create_dir_all(&out_dir)?;

    // Default root landing page (English) plus language-prefixed variants.
    let default_lang = available_languages().first().copied().unwrap_or(Language::EnUs);
    let blog_posts: Vec<_> = get_blog_posts()
        .into_iter()
        .filter(|post| post.published)
        .collect();

    render_root_redirect(&out_dir)?;
    render_blog(default_lang, "blog", &out_dir)?;
    for post in &blog_posts {
        render_blog_post(default_lang, &post.slug, &format!("blog/{}", post.slug), &out_dir)?;
    }
    render_dashboard(default_lang, "dashboard", &out_dir)?;
    render_analytics(default_lang, "analytics", &out_dir)?;
    render_login(default_lang, "login", &out_dir)?;
    render_reset_password(default_lang, "reset-password", &out_dir)?;
    render_register(default_lang, "register", &out_dir)?;
    render_register_success(default_lang, "register/success", &out_dir)?;
    render_affiliate(default_lang, "affiliate", &out_dir)?;
    render_profile(default_lang, "profile", &out_dir)?;
    // Without dedicated SSG output for these pages the SPA fallback served the
    // root redirect HTML, which has an inline script that bounces unknown
    // paths to "/{lang}/" — that's why /broker-api-guide briefly flashed and
    // then jumped back to the homepage.
    render_broker_api_guide(default_lang, "broker-api-guide", &out_dir)?;
    render_beginner_guide(default_lang, "beginner-guide", &out_dir)?;
    render_copy_trading(default_lang, "copy-trading", &out_dir)?;
    render_download(default_lang, "download", &out_dir)?;

    for lang in available_languages() {
        let lang_path = lang.as_path();
        render_home(*lang, lang_path, &out_dir)?;
        render_blog(*lang, &format!("{}/blog", lang_path), &out_dir)?;
        for post in &blog_posts {
            render_blog_post(
                *lang,
                &post.slug,
                &format!("{}/blog/{}", lang_path, post.slug),
                &out_dir,
            )?;
        }
        render_dashboard(*lang, &format!("{}/dashboard", lang_path), &out_dir)?;
        render_analytics(*lang, &format!("{}/analytics", lang_path), &out_dir)?;
        render_vault(*lang, &format!("{}/vault-9f3c7b", lang_path), &out_dir)?;
        render_login(*lang, &format!("{}/login", lang_path), &out_dir)?;
        render_reset_password(*lang, &format!("{}/reset-password", lang_path), &out_dir)?;
        render_register(*lang, &format!("{}/register", lang_path), &out_dir)?;
        render_register_success(*lang, &format!("{}/register/success", lang_path), &out_dir)?;
        render_affiliate(*lang, &format!("{}/affiliate", lang_path), &out_dir)?;
        render_profile(*lang, &format!("{}/profile", lang_path), &out_dir)?;
        render_broker_api_guide(*lang, &format!("{}/broker-api-guide", lang_path), &out_dir)?;
        render_beginner_guide(*lang, &format!("{}/beginner-guide", lang_path), &out_dir)?;
        render_copy_trading(*lang, &format!("{}/copy-trading", lang_path), &out_dir)?;
        render_download(*lang, &format!("{}/download", lang_path), &out_dir)?;
    }

    write_sitemap(&out_dir, &blog_posts)?;
    write_robots(&out_dir)?;

    Ok(())
}

fn render_home(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/", lang.as_path());
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = home_seo(lang);
    let doc = render_document(lang, &seo, &body, Some(organization_schema(lang)));
    write_page(out_dir, relative_path, &doc)
}

fn render_blog(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/blog", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = blog_seo(lang);
    let schema = blog_schema(lang);
    let doc = render_document(lang, &seo, &body, Some(schema));
    write_page(out_dir, relative_path, &doc)
}

fn render_blog_post(
    lang: Language,
    slug: &str,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/blog/{}", lang.as_path(), slug);
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = blog_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_dashboard(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/dashboard", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = dashboard_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_analytics(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/analytics", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = analytics_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_vault(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/vault-9f3c7b", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = console_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_login(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/login", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = login_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_reset_password(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/reset-password", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = reset_password_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_register(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/register", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = register_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_register_success(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/register/success", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = register_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_affiliate(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/affiliate", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = affiliate_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_profile(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/profile", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(AppWithHistory, epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() });
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = profile_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_broker_api_guide(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/broker-api-guide", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = broker_api_guide_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_download(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/download", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = download_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_beginner_guide(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/beginner-guide", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = beginner_guide_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_copy_trading(lang: Language, relative_path: &str, out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/copy-trading", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        epochalquant_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = copy_trading_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_ssg(dom: &mut VirtualDom) -> String {
    let mut renderer = dioxus_ssr::Renderer::new();
    renderer.pre_render = true;
    let html = renderer.render(dom);
    extract_last_app_root(&html).unwrap_or(html)
}

fn extract_last_app_root(html: &str) -> Option<String> {
    let start = html.rfind("<div class=\"app-root\"")?;
    let fragment = &html[start..];
    let mut depth: i32 = 0;
    let bytes = fragment.as_bytes();
    let mut idx = 0usize;

    while idx < bytes.len() {
        if bytes[idx..].starts_with(b"<div") {
            depth += 1;
            idx += 4;
            continue;
        }
        if bytes[idx..].starts_with(b"</div>") {
            depth -= 1;
            idx += 6;
            if depth == 0 {
                return Some(fragment[..idx].to_string());
            }
            continue;
        }
        idx += 1;
    }

    None
}

fn render_document(
    lang: Language,
    seo: &SeoContent,
    body: &str,
    schema: Option<String>,
) -> String {
    let site_root = site_url();
    let image = seo.image.clone().unwrap_or_else(|| OG_IMAGE.to_string());
    let schema_block = schema.unwrap_or_else(|| organization_schema(lang));
    // `CRITICAL_BOOT_CSS` and `MOBILE_FIXES_CSS` stay inline: they're small (~2 KB combined)
    // and load-bearing for the first paint (color scheme, body background, layout reset).
    // The five large stylesheets — bootstrap (192 KB), font-awesome (31 KB), style (25 KB),
    // responsive (2 KB), landing (93 KB) — together inlined ~340 KB into every page's HTML,
    // duplicated across 18 SSG outputs and re-downloaded on every navigation. Linking them
    // externally lets the browser cache them across the entire SPA and serve them
    // pre-compressed (Brotli-11) from disk via the backend's `precompressed_br()` config.
    let critical_boot_css = CRITICAL_BOOT_CSS;
    let mobile_fixes_css = MOBILE_FIXES_CSS;

    use std::fmt::Write;

    let mut doc = String::new();
    let _ = writeln!(&mut doc, "<!doctype html>");
    let _ = writeln!(&mut doc, "<html lang=\"{}\">", lang.hreflang());
    let _ = writeln!(&mut doc, "<head>");
    // Google Tag Manager. Placed first inside <head> per GTM install guidance so the
    // container loads before downstream tags. The matching <noscript> iframe lives
    // immediately after <body> below.
    let _ = writeln!(&mut doc, "    <!-- Google Tag Manager -->");
    let _ = writeln!(&mut doc, "    <script>(function(w,d,s,l,i){{w[l]=w[l]||[];w[l].push({{'gtm.start':");
    let _ = writeln!(&mut doc, "    new Date().getTime(),event:'gtm.js'}});var f=d.getElementsByTagName(s)[0],");
    let _ = writeln!(&mut doc, "    j=d.createElement(s),dl=l!='dataLayer'?'&l='+l:'';j.async=true;j.src=");
    let _ = writeln!(&mut doc, "    'https://www.googletagmanager.com/gtm.js?id='+i+dl;f.parentNode.insertBefore(j,f);");
    let _ = writeln!(&mut doc, "    }})(window,document,'script','dataLayer','GTM-NJ6DC968');</script>");
    let _ = writeln!(&mut doc, "    <!-- End Google Tag Manager -->");
    let _ = writeln!(&mut doc, "    <meta charset=\"UTF-8\">");
    let _ = writeln!(&mut doc, "    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">");
    let _ = writeln!(&mut doc, "    <title>{}</title>", escape_attr(&seo.title));
    let _ = writeln!(&mut doc, "    <meta name=\"description\" content=\"{}\">", escape_attr(&seo.description));
    let _ = writeln!(&mut doc, "    <meta name=\"robots\" content=\"index, follow\">");
    let _ = writeln!(&mut doc, "    <meta name=\"theme-color\" content=\"#00b685\">");
    let turnstile_site_key = std::env::var("EQ_TURNSTILE_SITE_KEY").unwrap_or_default();
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"eq-turnstile-site-key\" content=\"{}\">",
        escape_attr(&turnstile_site_key)
    );
    let canonical_url = absolute_url(&site_root, &seo.path);
    let _ = writeln!(&mut doc, "    <link rel=\"canonical\" href=\"{}\">", canonical_url);

    for alt in seo.alternates.iter() {
        let alt_url = absolute_url(&site_root, &alt.path);
        let _ = writeln!(
            &mut doc,
            "    <link rel=\"alternate\" hreflang=\"{}\" href=\"{}\">",
            alt.hreflang, alt_url
        );
    }

    let _ = writeln!(&mut doc, "    <meta property=\"og:type\" content=\"website\">");
    let _ = writeln!(&mut doc, "    <meta property=\"og:site_name\" content=\"{}\">", SITE_NAME);
    let _ = writeln!(&mut doc, "    <meta property=\"og:title\" content=\"{}\">", escape_attr(&seo.title));
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:description\" content=\"{}\">",
        escape_attr(&seo.description)
    );
    let _ = writeln!(&mut doc, "    <meta property=\"og:url\" content=\"{}\">", canonical_url);
    let _ = writeln!(&mut doc, "    <meta property=\"og:image\" content=\"{}\">", image);
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:locale\" content=\"{}\">",
        seo.locale.replace('-', "_")
    );
    let _ = writeln!(&mut doc, "    <meta name=\"twitter:card\" content=\"summary_large_image\">");
    let _ = writeln!(&mut doc, "    <meta name=\"twitter:title\" content=\"{}\">", escape_attr(&seo.title));
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"twitter:description\" content=\"{}\">",
        escape_attr(&seo.description)
    );
    let _ = writeln!(&mut doc, "    <meta name=\"twitter:image\" content=\"{}\">", image);
    // Asset-version is the single source of truth for cache-busting `/epochalquant_frontend.js`
    // and `/epochalquant_frontend_bg.wasm`. bootstrap.js reads this meta tag and uses the same
    // version for its dynamic `import()`, so the preloaded URLs below match the runtime fetch
    // exactly (otherwise the browser would download each asset twice).
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"eq-asset-version\" content=\"{}\">",
        frontend_asset_version()
    );
    // Kick off the WASM/JS fetch in parallel with bootstrap.js parsing instead of waiting for
    // the dynamic `import()` chain inside bootstrap.js to discover them. Saves ~1–2s on LCP.
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"modulepreload\" href=\"/epochalquant_frontend.js?v={}\">",
        frontend_asset_version()
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"preload\" as=\"fetch\" type=\"application/wasm\" href=\"/epochalquant_frontend_bg.wasm?v={}\" crossorigin>",
        frontend_asset_version()
    );
    // The hero `LiveCandleGraph` fetches Binance klines as soon as WASM hydrates; warming
    // the TLS connection while WASM downloads removes that handshake from the critical path.
    let _ = writeln!(&mut doc, "    <link rel=\"preconnect\" href=\"https://api.binance.com\" crossorigin>");
    let _ = writeln!(&mut doc, "    <link rel=\"dns-prefetch\" href=\"https://api.binance.com\">");
    let _ = writeln!(&mut doc, "    <script type=\"application/ld+json\">");
    let _ = writeln!(&mut doc, "{}", schema_block);
    let _ = writeln!(&mut doc, "    </script>");

    // Critical boot CSS stays inline so FCP doesn't wait on a network round-trip. It only
    // contains the body background + color scheme + a tiny layout reset (~600 bytes).
    let _ = writeln!(&mut doc, "    <style>{}</style>", critical_boot_css);

    // External stylesheets. Order matters: bootstrap is the base, then overrides cascade in.
    // The cache-bust query lets the backend serve them with `Cache-Control: immutable` so
    // repeat visits and intra-SPA navigations are zero-byte hits. `<link rel="stylesheet">`
    // is high-priority render-blocking by default, so the browser fetches all five in
    // parallel during HTML parsing — typically completing well before the WASM blob does.
    for href in [
        "bootstrap.css",
        "font-awesome.min.css",
        "style.css",
        "responsive.css",
        "landing.css",
    ] {
        let _ = writeln!(
            &mut doc,
            "    <link rel=\"stylesheet\" href=\"/css/{}?v={}\">",
            href, frontend_asset_version()
        );
    }

    // `MOBILE_FIXES_CSS` is the last cascade layer and lives as a string constant in
    // `app.rs` next to the components it overrides — easier to maintain inline than to
    // split into a tracked .css file. Stays inline.
    let _ = writeln!(&mut doc, "    <style>{}</style>", mobile_fixes_css);
    let _ = writeln!(&mut doc, "</head>");
    let _ = writeln!(&mut doc, "<body>");
    let _ = writeln!(&mut doc, "    <!-- Google Tag Manager (noscript) -->");
    let _ = writeln!(&mut doc, "    <noscript><iframe src=\"https://www.googletagmanager.com/ns.html?id=GTM-NJ6DC968\"");
    let _ = writeln!(&mut doc, "    height=\"0\" width=\"0\" style=\"display:none;visibility:hidden\"></iframe></noscript>");
    let _ = writeln!(&mut doc, "    <!-- End Google Tag Manager (noscript) -->");
    let _ = writeln!(&mut doc, "    <noscript>This application requires JavaScript to run.</noscript>");
    let _ = writeln!(&mut doc, "    <div id=\"main\" data-eq-ssr-root>{}</div>", body);
    let _ = writeln!(&mut doc, "    <div id=\"eq-client-root\" data-eq-client-root></div>");
    let _ = writeln!(
        &mut doc,
        "    <script src=\"/static/bootstrap_pre.js?v={}\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(
        &mut doc,
        "    <script type=\"module\" src=\"/static/bootstrap.js?v={}\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(&mut doc, "</body>");
    let _ = writeln!(&mut doc, "</html>");

    doc
}

fn render_root_redirect(out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write;

    let site_root = site_url();
    let canonical_url = absolute_url(&site_root, "/en-us/");
    let root_url = absolute_url(&site_root, "/");

    let mut doc = String::new();
    let _ = writeln!(&mut doc, "<!doctype html>");
    let _ = writeln!(&mut doc, "<html lang=\"en\">");
    let _ = writeln!(&mut doc, "<head>");
    let _ = writeln!(&mut doc, "    <!-- Google Tag Manager -->");
    let _ = writeln!(&mut doc, "    <script>(function(w,d,s,l,i){{w[l]=w[l]||[];w[l].push({{'gtm.start':");
    let _ = writeln!(&mut doc, "    new Date().getTime(),event:'gtm.js'}});var f=d.getElementsByTagName(s)[0],");
    let _ = writeln!(&mut doc, "    j=d.createElement(s),dl=l!='dataLayer'?'&l='+l:'';j.async=true;j.src=");
    let _ = writeln!(&mut doc, "    'https://www.googletagmanager.com/gtm.js?id='+i+dl;f.parentNode.insertBefore(j,f);");
    let _ = writeln!(&mut doc, "    }})(window,document,'script','dataLayer','GTM-NJ6DC968');</script>");
    let _ = writeln!(&mut doc, "    <!-- End Google Tag Manager -->");
    let _ = writeln!(&mut doc, "    <meta charset=\"UTF-8\">");
    let _ = writeln!(&mut doc, "    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">");
    let _ = writeln!(&mut doc, "    <title>EpochalQuant Trading</title>");
    let _ = writeln!(&mut doc, "    <meta name=\"robots\" content=\"index, follow\">");
    let _ = writeln!(&mut doc, "    <link rel=\"canonical\" href=\"{}\">", canonical_url);
    let _ = writeln!(&mut doc, "    <link rel=\"alternate\" hreflang=\"x-default\" href=\"{}\">", root_url);
    for lang in available_languages() {
        let alt_url = absolute_url(&site_root, &format!("/{}/", lang.as_path()));
        let _ = writeln!(
            &mut doc,
            "    <link rel=\"alternate\" hreflang=\"{}\" href=\"{}\">",
            lang.hreflang(),
            alt_url
        );
    }
    // Inline language-detection runs before <body> is parsed so the browser
    // never paints a wrong-language SSR or fires entrance animations on a
    // page that's about to be replaced.
    //
    // We rewrite the URL with `history.replaceState` instead of doing a full
    // `window.location.replace` — the latter triggers a second HTTP request
    // and that's what users were perceiving as a "double load". With
    // `replaceState` the browser keeps the current document; the WASM router
    // mounted by bootstrap.js below sees the localized URL on first read and
    // matches the right route directly.
    //
    // IMPORTANT: this file is also served as the SPA fallback for any path
    // that doesn't have a pre-rendered HTML file. The path guard makes us
    // only rewrite `/` here — bootstrap_pre.js handles any deeper
    // un-prefixed path, and the production backend already redirects them
    // server-side (see backend/src/lang_redirect.rs).
    let _ = writeln!(&mut doc, "    <script>");
    let _ = writeln!(&mut doc, "      (function() {{");
    let _ = writeln!(&mut doc, "        var pathname = (window.location && window.location.pathname) || '/';");
    let _ = writeln!(&mut doc, "        if (pathname !== '/' && pathname !== '/index.html') return;");
    let _ = writeln!(&mut doc, "        var langs = [];");
    let _ = writeln!(&mut doc, "        try {{ if (Array.isArray(navigator.languages)) langs = langs.concat(navigator.languages); }} catch (e) {{}}");
    let _ = writeln!(&mut doc, "        try {{ if (navigator.language) langs.push(navigator.language); }} catch (e) {{}}");
    let _ = writeln!(&mut doc, "        var target = '/en-us/';");
    let _ = writeln!(&mut doc, "        for (var i = 0; i < langs.length; i++) {{");
    let _ = writeln!(&mut doc, "          var l = String(langs[i] || '').toLowerCase();");
    let _ = writeln!(&mut doc, "          if (l === 'pt-br' || l === 'pt' || l === 'pt_pt') {{ target = '/pt-br/'; break; }}");
    let _ = writeln!(&mut doc, "          if (l === 'es' || l === 'es-es' || l === 'es_mx') {{ target = '/es/'; break; }}");
    let _ = writeln!(&mut doc, "          if (l === 'en-us' || l === 'en' || l === 'en_gb' || l === 'en-au') {{ target = '/en-us/'; break; }}");
    let _ = writeln!(&mut doc, "        }}");
    let _ = writeln!(&mut doc, "        if (target !== pathname) {{");
    let _ = writeln!(&mut doc, "          var next = target + (window.location.search || '') + (window.location.hash || '');");
    let _ = writeln!(&mut doc, "          try {{ window.history.replaceState(window.history.state, '', next); }} catch (e) {{ window.location.replace(next); }}");
    let _ = writeln!(&mut doc, "        }}");
    let _ = writeln!(&mut doc, "      }})();");
    let _ = writeln!(&mut doc, "    </script>");
    let _ = writeln!(&mut doc, "    <style>");
    let _ = writeln!(&mut doc, "      :root {{ color-scheme: dark; }}");
    let _ = writeln!(&mut doc, "      html, body {{ min-height: 100%; margin: 0; background: #030712; color: #edf7f4; font-family: Inter, ui-sans-serif, system-ui, -apple-system, sans-serif; }}");
    let _ = writeln!(&mut doc, "      .eq-redirect {{ position: fixed; inset: 0; display: flex; align-items: center; justify-content: center; padding: 1.5rem; text-align: center; }}");
    let _ = writeln!(&mut doc, "      .eq-redirect a {{ color: #00b685; }}");
    let _ = writeln!(&mut doc, "    </style>");
    let _ = writeln!(&mut doc, "</head>");
    let _ = writeln!(&mut doc, "<body>");
    let _ = writeln!(&mut doc, "    <!-- Google Tag Manager (noscript) -->");
    let _ = writeln!(&mut doc, "    <noscript><iframe src=\"https://www.googletagmanager.com/ns.html?id=GTM-NJ6DC968\"");
    let _ = writeln!(&mut doc, "    height=\"0\" width=\"0\" style=\"display:none;visibility:hidden\"></iframe></noscript>");
    let _ = writeln!(&mut doc, "    <!-- End Google Tag Manager (noscript) -->");
    let _ = writeln!(&mut doc, "    <noscript>");
    let _ = writeln!(&mut doc, "      <div class=\"eq-redirect\">");
    let _ = writeln!(&mut doc, "        <p>Choose a language: <a href=\"/en-us/\">English</a> &middot; <a href=\"/pt-br/\">Portugu&ecirc;s</a> &middot; <a href=\"/es/\">Espa&ntilde;ol</a></p>");
    let _ = writeln!(&mut doc, "      </div>");
    let _ = writeln!(&mut doc, "    </noscript>");
    // SPA bootstrap so any path that hits this file as fallback (i.e. paths
    // that don't have a pre-rendered HTML on disk) can still mount the
    // client-side router and render the requested route. The redirect script
    // above no-ops for non-root paths, so this only runs for those fallback
    // hits — at "/" the redirect fires before bootstrap matters.
    let _ = writeln!(&mut doc, "    <div id=\"main\" data-eq-ssr-root></div>");
    let _ = writeln!(&mut doc, "    <div id=\"eq-client-root\" data-eq-client-root></div>");
    let _ = writeln!(
        &mut doc,
        "    <script src=\"/static/bootstrap_pre.js?v={}\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(
        &mut doc,
        "    <script type=\"module\" src=\"/static/bootstrap.js?v={}\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(&mut doc, "</body>");
    let _ = writeln!(&mut doc, "</html>");

    write_page(out_dir, "", &doc)
}

fn write_page(out_dir: &Path, relative_path: &str, contents: &str) -> Result<(), Box<dyn std::error::Error>> {
    let target = if relative_path.is_empty() {
        out_dir.join("index.html")
    } else {
        out_dir.join(relative_path).join("index.html")
    };
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, contents)?;
    println!("wrote {}", target.display());
    Ok(())
}

fn write_sitemap(out_dir: &Path, posts: &[epochalquant_frontend::pages::blog::BlogPost]) -> Result<(), Box<dyn std::error::Error>> {
    let base = site_url();
    let slugs = [
        "",
        "blog",
        "dashboard",
        "analytics",
        "login",
        "register",
        "register/success",
        "freebies",
        "affiliate",
        "profile",
        "broker-api-guide",
        "beginner-guide",
        "copy-trading",
        "download",
    ];

    let mut body = String::new();
    for lang in available_languages() {
        for slug in slugs.iter() {
            let path = if slug.is_empty() {
                format!("/{}/", lang.as_path())
            } else {
                format!("/{}/{}/", lang.as_path(), slug)
            };
            let loc = absolute_url(&base, &path);
            body.push_str("  <url><loc>");
            body.push_str(&loc);
            body.push_str("</loc></url>\n");
        }
        for post in posts.iter().filter(|post| post.published) {
            let path = format!("/{}/blog/{}/", lang.as_path(), post.slug);
            let loc = absolute_url(&base, &path);
            body.push_str("  <url><loc>");
            body.push_str(&loc);
            body.push_str("</loc></url>\n");
        }
    }

    let sitemap = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{}</urlset>\n",
        body
    );
    fs::write(out_dir.join("sitemap.xml"), sitemap)?;
    Ok(())
}

fn write_robots(out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let base = site_url();
    let sitemap = absolute_url(&base, "/sitemap.xml");
    let robots = format!("User-agent: *\nAllow: /\nSitemap: {}\n", sitemap);
    fs::write(out_dir.join("robots.txt"), robots)?;
    Ok(())
}

fn organization_schema(lang: Language) -> String {
    let base = site_url();
    let schema = json!({
        "@context": "https://schema.org",
        "@type": "Organization",
        "name": SITE_NAME,
        "url": absolute_url(&base, "/"),
        "logo": absolute_url(&base, "/images/EpochalQuantLogoV2(nobg).svg"),
        "description": t(lang, "meta.home.description"),
    });
    serde_json::to_string_pretty(&schema).unwrap_or_default()
}

fn blog_schema(lang: Language) -> String {
    let base = site_url();
    let posts = get_blog_posts();
    let items: Vec<_> = posts
        .iter()
        .map(|post| {
            json!({
                "@type": "BlogPosting",
                "headline": post.title,
                "description": post.excerpt,
                "url": absolute_url(&base, &format!("/{}/blog/{}", lang.as_path(), post.slug)),
                "datePublished": post.date,
                "image": absolute_url(&base, OG_IMAGE),
                "author": {
                    "@type": "Organization",
                    "name": SITE_NAME,
                },
                "timeRequired": format!("PT{}M", post.read_time),
            })
        })
        .collect();

    let schema = json!({
        "@context": "https://schema.org",
        "@type": "Blog",
        "name": t(lang, "meta.blog.title"),
        "url": absolute_url(&base, &format!("/{}/blog/", lang.as_path())),
        "inLanguage": lang.hreflang(),
        "description": t(lang, "meta.blog.description"),
        "blogPost": items,
    });

    serde_json::to_string_pretty(&schema).unwrap_or_default()
}

fn escape_attr(value: &str) -> String {
    value.replace('"', "&quot;")
}
