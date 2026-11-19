use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use sha2::{Digest, Sha256};

use dioxus::prelude::*;
use agontrade_frontend::{
    app::{AppWithHistory, CRITICAL_BOOT_CSS, MOBILE_FIXES_CSS},
    i18n::{available_languages, t, Language},
    pages::blog::get_blog_posts,
    pages::arbitrage_landing::{arbitrage_terminal_faqs, arbitrage_terminal_seo},
    pages::seo_landing::{
        asset_faqs, comparison_faqs, cross_faqs, cross_pairs, find_asset, find_competitor,
        find_venue, venue_faqs, Asset, Competitor, Venue, ASSETS, COMPARISONS, VENUES,
    },
    seo::{
        affiliate_seo, analytics_seo, backtest_seo, beginner_guide_seo, blog_seo,
        bot_json_guide_seo, broker_api_guide_seo, business_request_seo, business_seo,
        compare_hub_seo, comparison_seo,
        console_seo, copy_trading_seo, dashboard_seo, portfolio_seo, download_seo, freebies_seo, home_seo,
        chart_reader_tool_seo, journal_tool_seo, portfolio_tool_seo, risk_card_tool_seo, tools_seo,
        login_seo, news_seo, pricing_seo, privacy_seo, profile_seo, register_seo,
        reset_password_seo, robots_for_path, support_seo, terms_seo, trade_asset_seo, trade_hub_seo,
        trade_seo, trade_venue_seo, trading_presets_seo, SeoContent,
    },
};
use serde_json::json;

const SITE_NAME: &str = "AgonTrade";
const OG_IMAGE: &str = "/images/TradingUpscaled.jpeg";
const DEFAULT_SITE_URL: &str = "https://agontrade.cloud";
// Used only when the WASM bundle isn't on disk yet (rare: SSG run before
// `dx build` / `wasm-pack`). Real prod runs always derive the version from
// the WASM bytes via `frontend_asset_version()` so the cache-bust string is
// guaranteed to change whenever the WASM changes — preventing the JS/WASM
// mismatch that breaks `WebAssembly.instantiate()` on stale CDN cache pairs.
const FRONTEND_ASSET_VERSION_FALLBACK: &str = "2026-05-12-wasm-mismatch-fix-v1";

static FRONTEND_ASSET_VERSION: OnceLock<String> = OnceLock::new();

// --- Code-splitting (dx) vs monolith (wasm-pack) asset wiring ------------------------------
//
// `dx build --wasm-split` emits content-hashed assets under `web-dist/assets/`:
//   - glue:      agontrade_frontend-<hash>.js        (boots the app + lazy-loads route chunks)
//   - main wasm: agontrade_frontend_bg-<hash>.wasm   (loaded on every page)
//   - chunks:    module_<n>_route<Route><hash>.wasm     (one per route, fetched on demand)
// `wasm-pack` instead emits fixed names at the web root, cache-busted with `?v=<version>`.
//
// The SSG auto-detects which build produced the output by globbing `web-dist/assets/`, so the
// current wasm-pack pipeline is untouched until a dx build is actually run.
struct WebAssets {
    /// True when a `dx build --wasm-split` produced hashed assets under `/assets/`.
    is_split: bool,
    /// modulepreload / boot-script target for the JS glue.
    glue_href: String,
    /// preload-as-fetch target for the main wasm.
    main_wasm_href: String,
}

static WEB_ASSETS: OnceLock<WebAssets> = OnceLock::new();

/// Find the first file in `web-dist/assets/` whose name matches `prefix*suffix`.
fn find_hashed_asset(prefix: &str, suffix: &str) -> Option<String> {
    let out = std::env::var("SSG_OUT_DIR").unwrap_or_else(|_| "../web-dist".into());
    let dir = PathBuf::from(out).join("assets");
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .find(|n| n.starts_with(prefix) && n.ends_with(suffix))
}

/// The wasm-bindgen snippet modules the JS glue **actually imports**, as site-absolute URLs.
///
/// wasm-pack emits these for dependencies that use `#[wasm_bindgen(inline_js/module)]`
/// (dioxus-interpreter-js, dioxus-web), and the glue imports them **statically**:
///
///     import { RawInterpreter } from './snippets/dioxus-interpreter-js-<hash>/inline0.js';
///
/// so they are hard blockers between the glue arriving and the glue being able to evaluate.
/// Emitting `modulepreload` for them collapses that extra serial round-trip into the glue's
/// own fetch.
///
/// Parsed out of the glue rather than globbed off disk, deliberately: `web-dist/snippets/`
/// accumulates directories from earlier builds (each crate is content-hashed, so a rebuild
/// adds a new dir rather than replacing the old one). Globbing would preload every stale
/// generation too — wasting bandwidth on modules that are never requested and drawing
/// "preloaded but not used" warnings. Reading the glue's own import list preloads exactly
/// what the browser will ask for, and self-corrects on every rebuild.
///
/// Returns empty when the glue is absent (an SSG run before the wasm build), emitting no hints.
fn snippet_module_hrefs() -> Vec<String> {
    let out_dir = std::env::var("SSG_OUT_DIR").unwrap_or_else(|_| "../web-dist".into());
    let glue_path = PathBuf::from(&out_dir).join("agontrade_frontend.js");
    let Ok(glue) = fs::read_to_string(&glue_path) else {
        return Vec::new();
    };

    const MARKER: &str = "./snippets/";
    let mut hrefs = Vec::new();
    let mut rest = glue.as_str();
    while let Some(start) = rest.find(MARKER) {
        let after = &rest[start + MARKER.len()..];
        // The specifier runs to the closing quote of the import statement.
        if let Some(end) = after.find(['\'', '"']) {
            let spec = &after[..end];
            if spec.ends_with(".js") && !spec.is_empty() {
                hrefs.push(format!("/snippets/{spec}"));
            }
            rest = &after[end..];
        } else {
            break;
        }
    }
    hrefs.sort();
    hrefs.dedup();
    hrefs
}

fn dx_main_wasm_path() -> Option<PathBuf> {
    let name = find_hashed_asset("agontrade_frontend_bg-", ".wasm")?;
    let out = std::env::var("SSG_OUT_DIR").unwrap_or_else(|_| "../web-dist".into());
    Some(PathBuf::from(out).join("assets").join(name))
}

fn web_assets() -> &'static WebAssets {
    WEB_ASSETS.get_or_init(|| {
        // dx glue is `agontrade_frontend-<hash>.js` (note: NOT the `_bg` wasm).
        let glue = find_hashed_asset("agontrade_frontend-", ".js");
        let main = find_hashed_asset("agontrade_frontend_bg-", ".wasm");
        match (glue, main) {
            (Some(glue), Some(main)) => WebAssets {
                is_split: true,
                glue_href: format!("/assets/{glue}"),
                main_wasm_href: format!("/assets/{main}"),
            },
            // wasm-pack monolith: fixed names at the web root, cache-busted with the version.
            _ => WebAssets {
                is_split: false,
                glue_href: format!("/agontrade_frontend.js?v={}", frontend_asset_version()),
                main_wasm_href: format!(
                    "/agontrade_frontend_bg.wasm?v={}",
                    frontend_asset_version()
                ),
            },
        }
    })
}

fn frontend_asset_version() -> &'static str {
    FRONTEND_ASSET_VERSION
        .get_or_init(|| {
            let candidate_paths = [
                std::env::var("FRONTEND_WASM_PATH").ok().map(PathBuf::from),
                // dx split build: hashed main wasm under assets/ (used for css/static cache-bust).
                dx_main_wasm_path(),
                std::env::var("SSG_OUT_DIR")
                    .ok()
                    .map(|d| PathBuf::from(d).join("agontrade_frontend_bg.wasm")),
                Some(PathBuf::from("../web-dist/agontrade_frontend_bg.wasm")),
                Some(PathBuf::from("web-dist/agontrade_frontend_bg.wasm")),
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
            // A frozen fallback version defeats cache-busting: every deploy then
            // serves a fresh JS glue and a fresh WASM under the *same* `?v=` string,
            // so a CDN/browser can pair an old JS with a new WASM and hydration dies
            // with `wasm.__wasm_bindgen_func_elem_NNN is not a function`. In any real
            // build the WASM is on disk, so refuse to emit the frozen string when the
            // build explicitly demands a content-derived version (set in the Dockerfile).
            // The fallback survives only for local SSG runs that precede `dx build`.
            if std::env::var("SSG_REQUIRE_WASM_HASH").is_ok() {
                panic!(
                    "[ssg] FATAL: SSG_REQUIRE_WASM_HASH is set but no WASM bundle was found \
                     to hash (looked at FRONTEND_WASM_PATH, $SSG_OUT_DIR, ../web-dist, web-dist). \
                     Refusing to emit the frozen fallback version {FRONTEND_ASSET_VERSION_FALLBACK:?} \
                     because it would defeat cache-busting and cause JS/WASM mismatch on deploy."
                );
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
    std::env::var("agontrade_SITE_URL")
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

    let out_dir =
        PathBuf::from(std::env::var("SSG_OUT_DIR").unwrap_or_else(|_| "../web-dist".into()));
    fs::create_dir_all(&out_dir)?;

    // pt-br / es translations live in JSON (lazy-loaded out of the wasm). Embed them in THIS
    // native SSG binary (not the wasm) so localized pages render with real translations, and
    // also emit them to `web-dist/i18n/` so the running app can fetch the active language at
    // runtime. The SSG must render exactly what the client will hydrate to.
    const PT_BR_JSON: &str = include_str!("../i18n/pt-br.json");
    const ES_JSON: &str = include_str!("../i18n/es.json");
    agontrade_frontend::i18n::load_language_json(Language::PtBr, PT_BR_JSON);
    agontrade_frontend::i18n::load_language_json(Language::Es, ES_JSON);
    let i18n_out = out_dir.join("i18n");
    fs::create_dir_all(&i18n_out)?;
    fs::write(i18n_out.join("pt-br.json"), PT_BR_JSON)?;
    fs::write(i18n_out.join("es.json"), ES_JSON)?;
    println!("wrote {}/{{pt-br,es}}.json", i18n_out.display());

    // Default root landing page (English) plus language-prefixed variants.
    let default_lang = available_languages()
        .first()
        .copied()
        .unwrap_or(Language::EnUs);
    let blog_posts: Vec<_> = get_blog_posts()
        .into_iter()
        .filter(|post| post.published)
        .collect();

    render_root_redirect(&out_dir)?;
    render_blog(default_lang, "blog", &out_dir)?;
    render_news(default_lang, "news", &out_dir)?;
    for post in &blog_posts {
        render_blog_post(default_lang, post, &format!("blog/{}", post.slug), &out_dir)?;
    }
    render_dashboard(default_lang, "dashboard", &out_dir)?;
    render_analytics(default_lang, "analytics", &out_dir)?;
    render_portfolio(default_lang, "portfolio", &out_dir)?;
    render_arbitrage(default_lang, "arbitrage", &out_dir)?;
    render_login(default_lang, "login", &out_dir)?;
    render_reset_password(default_lang, "reset-password", &out_dir)?;
    render_register(default_lang, "register", &out_dir)?;
    render_register_success(default_lang, "register/success", &out_dir)?;
    render_affiliate(default_lang, "affiliate", &out_dir)?;
    render_public_page(
        default_lang,
        "freebies",
        "freebies",
        freebies_seo(default_lang),
        &out_dir,
    )?;
    // The free online tools. Prerendered like every other public page so a
    // crawler — and a visitor whose WASM has not booted yet — sees the tool's
    // copy rather than an empty shell.
    render_tool_page(
        default_lang,
        "tools",
        "tools",
        tools_seo(default_lang),
        &out_dir,
    )?;
    render_tool_page(
        default_lang,
        "tools/position-size",
        "tools/position-size",
        risk_card_tool_seo(default_lang),
        &out_dir,
    )?;
    render_tool_page(
        default_lang,
        "tools/trade-journal",
        "tools/trade-journal",
        journal_tool_seo(default_lang),
        &out_dir,
    )?;
    render_tool_page(
        default_lang,
        "tools/portfolio-backtest",
        "tools/portfolio-backtest",
        portfolio_tool_seo(default_lang),
        &out_dir,
    )?;
    render_tool_page(
        default_lang,
        "tools/chart-reader",
        "tools/chart-reader",
        chart_reader_tool_seo(default_lang),
        &out_dir,
    )?;
    render_landing(
        default_lang,
        format!("/{}/business", default_lang.as_path()),
        "business",
        business_seo(default_lang),
        business_schema(default_lang),
        &out_dir,
    )?;
    // The page that captures the enterprise lead. It was the one public route
    // missing from this list, so `/business/request` returned nothing to a
    // crawler and nothing to a visitor whose WASM bundle had not booted — on
    // the form the Business page's every call to action points at.
    render_public_page(
        default_lang,
        "business/request",
        "business/request",
        business_request_seo(default_lang),
        &out_dir,
    )?;
    // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
    // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
    // render_public_page(
        // default_lang,
        // "pricing",
        // "pricing",
        // pricing_seo(default_lang),
        // &out_dir,
    // )?;
    render_public_page(
        default_lang,
        "support",
        "support",
        support_seo(default_lang),
        &out_dir,
    )?;
    render_public_page(
        default_lang,
        "privacy",
        "privacy",
        privacy_seo(default_lang),
        &out_dir,
    )?;
    render_public_page(
        default_lang,
        "terms",
        "terms",
        terms_seo(default_lang),
        &out_dir,
    )?;
    render_public_page(
        default_lang,
        "bot-json-guide",
        "bot-json-guide",
        bot_json_guide_seo(default_lang),
        &out_dir,
    )?;
    render_public_page(
        default_lang,
        "backtest",
        "backtest",
        backtest_seo(default_lang),
        &out_dir,
    )?;
    render_profile(default_lang, "profile", &out_dir)?;
    // Without dedicated SSG output for these pages the SPA fallback served the
    // root redirect HTML, which has an inline script that bounces unknown
    // paths to "/{lang}/" — that's why /broker-api-guide briefly flashed and
    // then jumped back to the homepage.
    render_broker_api_guide(default_lang, "broker-api-guide", &out_dir)?;
    render_beginner_guide(default_lang, "beginner-guide", &out_dir)?;
    render_trading_presets(default_lang, "trading-presets", &out_dir)?;
    render_copy_trading(default_lang, "copy-trading", &out_dir)?;
    render_download(default_lang, "download", &out_dir)?;
    // English-only; see `comparison_seo`.
    render_comparison_landing_pages(default_lang, &out_dir)?;

    for lang in available_languages() {
        let lang_path = lang.as_path();
        render_home(*lang, lang_path, &out_dir)?;
        render_blog(*lang, &format!("{}/blog", lang_path), &out_dir)?;
        render_news(*lang, &format!("{}/news", lang_path), &out_dir)?;
        // Research articles are currently written in English. Publishing the
        // same copy under pt-BR and Spanish hreflang URLs creates duplicates
        // and falsely signals translated content.
        if *lang == default_lang {
            for post in &blog_posts {
                render_blog_post(
                    *lang,
                    post,
                    &format!("{}/blog/{}", lang_path, post.slug),
                    &out_dir,
                )?;
            }
        }
        render_dashboard(*lang, &format!("{}/dashboard", lang_path), &out_dir)?;
        render_analytics(*lang, &format!("{}/analytics", lang_path), &out_dir)?;
        render_portfolio(*lang, &format!("{}/portfolio", lang_path), &out_dir)?;
        render_arbitrage(*lang, &format!("{}/arbitrage", lang_path), &out_dir)?;
        render_vault(*lang, &format!("{}/vault-9f3c7b", lang_path), &out_dir)?;
        render_login(*lang, &format!("{}/login", lang_path), &out_dir)?;
        render_reset_password(*lang, &format!("{}/reset-password", lang_path), &out_dir)?;
        render_register(*lang, &format!("{}/register", lang_path), &out_dir)?;
        render_register_success(*lang, &format!("{}/register/success", lang_path), &out_dir)?;
        render_affiliate(*lang, &format!("{}/affiliate", lang_path), &out_dir)?;
        render_public_page(
            *lang,
            "freebies",
            &format!("{}/freebies", lang_path),
            freebies_seo(*lang),
            &out_dir,
        )?;
        render_tool_page(
            *lang,
            "tools",
            &format!("{}/tools", lang_path),
            tools_seo(*lang),
            &out_dir,
        )?;
        render_tool_page(
            *lang,
            "tools/position-size",
            &format!("{}/tools/position-size", lang_path),
            risk_card_tool_seo(*lang),
            &out_dir,
        )?;
        render_tool_page(
            *lang,
            "tools/trade-journal",
            &format!("{}/tools/trade-journal", lang_path),
            journal_tool_seo(*lang),
            &out_dir,
        )?;
        render_tool_page(
            *lang,
            "tools/portfolio-backtest",
            &format!("{}/tools/portfolio-backtest", lang_path),
            portfolio_tool_seo(*lang),
            &out_dir,
        )?;
        render_tool_page(
            *lang,
            "tools/chart-reader",
            &format!("{}/tools/chart-reader", lang_path),
            chart_reader_tool_seo(*lang),
            &out_dir,
        )?;
        render_landing(
            *lang,
            format!("/{lang_path}/business"),
            &format!("{}/business", lang_path),
            business_seo(*lang),
            business_schema(*lang),
            &out_dir,
        )?;
        render_public_page(
            *lang,
            "business/request",
            &format!("{}/business/request", lang_path),
            business_request_seo(*lang),
            &out_dir,
        )?;
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // render_public_page(
            // *lang,
            // "pricing",
            // &format!("{}/pricing", lang_path),
            // pricing_seo(*lang),
            // &out_dir,
        // )?;
        render_public_page(
            *lang,
            "support",
            &format!("{}/support", lang_path),
            support_seo(*lang),
            &out_dir,
        )?;
        render_public_page(
            *lang,
            "privacy",
            &format!("{}/privacy", lang_path),
            privacy_seo(*lang),
            &out_dir,
        )?;
        render_public_page(
            *lang,
            "terms",
            &format!("{}/terms", lang_path),
            terms_seo(*lang),
            &out_dir,
        )?;
        render_public_page(
            *lang,
            "bot-json-guide",
            &format!("{}/bot-json-guide", lang_path),
            bot_json_guide_seo(*lang),
            &out_dir,
        )?;
        render_public_page(
            *lang,
            "backtest",
            &format!("{}/backtest", lang_path),
            backtest_seo(*lang),
            &out_dir,
        )?;
        render_profile(*lang, &format!("{}/profile", lang_path), &out_dir)?;
        render_broker_api_guide(*lang, &format!("{}/broker-api-guide", lang_path), &out_dir)?;
        render_beginner_guide(*lang, &format!("{}/beginner-guide", lang_path), &out_dir)?;
        render_trading_presets(*lang, &format!("{}/trading-presets", lang_path), &out_dir)?;
        render_copy_trading(*lang, &format!("{}/copy-trading", lang_path), &out_dir)?;
        render_download(*lang, &format!("{}/download", lang_path), &out_dir)?;
        render_trade_landing_pages(*lang, &out_dir)?;
        {
            let seo = arbitrage_terminal_seo(*lang);
            let schema = arbitrage_terminal_schema(*lang, &seo);
            render_landing(
                *lang,
                format!("/{}/arbitrage-terminal", lang_path),
                &format!("{}/arbitrage-terminal", lang_path),
                seo,
                schema,
                &out_dir,
            )?;
        }
    }

    // Hand-maintained 301 map read by the backend's SPA status layer.
    fs::write(out_dir.join("redirects.json"), include_str!("../../redirects.json"))?;
    write_sitemap(&out_dir, &blog_posts)?;
    write_robots(&out_dir)?;
    write_ai_discovery_files(&out_dir, &blog_posts)?;
    canonicalize_internal_links(&out_dir)?;

    Ok(())
}

/// Rewrites internal `href="/<lang>/<path>"` links to the trailing-slash form when that
/// page is prerendered as `<path>/index.html`. The app's routes are declared without a
/// slash, so every nav link used to cost a 307 from ServeDir before reaching the page
/// whose canonical (and sitemap entry) is the slash form (audit AG-042). Query strings and
/// fragments are kept; asset, API and non-prerendered paths are left alone. Runs last, over
/// every written page, so the set of prerendered pages is complete.
fn canonicalize_internal_links(out_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut pages = Vec::new();
    collect_index_pages(out_dir, out_dir, &mut pages)?;
    let prerendered: std::collections::HashSet<String> = pages
        .iter()
        .map(|(rel, _)| rel.clone())
        .collect();
    let (mut files, mut links) = (0usize, 0usize);
    for (_, path) in &pages {
        let html = fs::read_to_string(path)?;
        let (out, n) = rewrite_hrefs_to_slash(&html, &prerendered);
        if n > 0 {
            fs::write(path, out)?;
            files += 1;
            links += n;
        }
    }
    println!("canonical links: rewrote {links} hrefs in {files} pages");
    Ok(())
}

/// Collects every `index.html` under `dir` as (`"/<rel>/"`, path); the root is `"/"`.
fn collect_index_pages(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), Box<dyn std::error::Error>> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect_index_pages(root, &path, out)?;
        } else if path.file_name().and_then(|n| n.to_str()) == Some("index.html") {
            let rel = path
                .parent()
                .and_then(|p| p.strip_prefix(root).ok())
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            let key = if rel.is_empty() { "/".to_string() } else { format!("/{rel}/") };
            out.push((key, path));
        }
    }
    Ok(())
}

/// Returns the HTML with `href="/x/y"` (and `?q` / `#f` variants) changed to `href="/x/y/"`
/// wherever `/x/y/` is in `prerendered`, plus the number of hrefs changed.
fn rewrite_hrefs_to_slash(
    html: &str,
    prerendered: &std::collections::HashSet<String>,
) -> (String, usize) {
    const SKIP: [&str; 7] = ["/api/", "/assets/", "/static/", "/css/", "/images/", "/fonts/", "/snippets/"];
    let mut out = String::with_capacity(html.len() + 256);
    let mut rest = html;
    let mut changed = 0;
    while let Some(i) = rest.find("href=\"/") {
        let start = i + "href=\"".len();
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find('"').unwrap_or(rest.len());
        let value = &rest[..end];
        let split_at = value.find(['?', '#']).unwrap_or(value.len());
        let (path, suffix) = value.split_at(split_at);
        let candidate = format!("{path}/");
        let eligible = path.len() > 1
            && !path.ends_with('/')
            && !path.starts_with("//")
            && !path.rsplit('/').next().unwrap_or("").contains('.')
            && !SKIP.iter().any(|p| path.starts_with(p))
            && prerendered.contains(&candidate);
        if eligible {
            out.push_str(&candidate);
            out.push_str(suffix);
            changed += 1;
        } else {
            out.push_str(value);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    (out, changed)
}

fn render_public_page(
    lang: Language,
    slug: &str,
    relative_path: &str,
    seo: SeoContent,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/{}", lang.as_path(), slug.trim_matches('/'));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    write_page(
        out_dir,
        relative_path,
        &render_document(lang, &seo, &body, None),
    )
}

/// Render one prerendered landing page: boot the router at `path`, capture the
/// SSR body, and wrap it with the page's own metadata and JSON-LD.
fn render_landing(
    lang: Language,
    path: String,
    relative_path: &str,
    seo: SeoContent,
    schema: String,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    write_page(
        out_dir,
        relative_path,
        &render_document(lang, &seo, &body, Some(schema)),
    )
}

/// The free tools hub and each tool page. They used to go through
/// `render_public_page`, which emits only the site-wide Organization graph, so
/// structured data said nothing about the page being a free tool. Now each is a
/// `WebPage` about a free `WebApplication`, under the Tools breadcrumb, and a
/// tool that renders a Q&A section (`ToolFaq`) also gets the same pairs as
/// `FAQPage`.
fn render_tool_page(
    lang: Language,
    slug: &str,
    relative_path: &str,
    seo: SeoContent,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let slug = slug.trim_matches('/');
    let schema = tool_schema(lang, &seo, slug);
    render_landing(lang, format!("/{}/{}", lang.as_path(), slug), relative_path, seo, schema, out_dir)
}

fn tool_schema(lang: Language, seo: &SeoContent, slug: &str) -> String {
    use agontrade_frontend::pages::tools::{self as tools, tools_text};
    let base = site_url();
    let app = |key: &'static str, tool_slug: &str| {
        json!({
            "@type": "WebApplication",
            "name": tools_text(lang, tools::leak_key(key, "name")),
            "description": tools_text(lang, tools::leak_key(key, "blurb")),
            "url": absolute_url(&base, &format!("/{}/tools/{}/", lang.as_path(), tool_slug)),
            "applicationCategory": "FinanceApplication",
            "operatingSystem": "Any (web browser)",
            "isAccessibleForFree": true,
            "offers": { "@type": "Offer", "price": "0", "priceCurrency": "USD" },
        })
    };
    let hub = ("Tools".to_string(), format!("/{}/tools/", lang.as_path()));
    let (key, faqs): (Option<&'static str>, Vec<(&'static str, &'static str)>) = match slug {
        "tools/position-size" => (Some("risk"), Vec::new()),
        "tools/trade-journal" => (Some("journal"), Vec::new()),
        "tools/portfolio-backtest" => (Some("portfolio"), tools::portfolio_backtest::faqs(lang)),
        "tools/chart-reader" => (Some("reader"), tools::chart_reader::faqs(lang)),
        _ => (None, Vec::new()),
    };
    let faqs = faqs
        .into_iter()
        .map(|(question, answer)| faq_entry(question.to_string(), answer.to_string()))
        .collect();
    match key {
        Some(key) => {
            let tool_slug = slug.trim_start_matches("tools/");
            landing_page_schema(
                lang,
                seo,
                vec![app(key, tool_slug)],
                &[
                    hub,
                    (
                        tools_text(lang, tools::leak_key(key, "name")).to_string(),
                        format!("/{}/{}/", lang.as_path(), slug),
                    ),
                ],
                faqs,
            )
        }
        // The hub: one page about all four.
        None => landing_page_schema(
            lang,
            seo,
            vec![
                app("risk", "position-size"),
                app("journal", "trade-journal"),
                app("portfolio", "portfolio-backtest"),
                app("reader", "chart-reader"),
            ],
            &[hub],
            faqs,
        ),
    }
}

/// The trade family (hub, per-asset, per-venue, asset×venue). Localized, so it
/// is rendered once per language.
///
/// This used to run only for the default language while `write_sitemap` still
/// advertised all three locales — so `/pt-br/trade/...` and `/es/trade/...`
/// were submitted to search engines while resolving to the SPA fallback shell
/// with no prerendered title, description or canonical. The prerender list and
/// the sitemap now walk the same inventory.
fn render_trade_landing_pages(
    lang: Language,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let lang_path = lang.as_path();

    render_landing(
        lang,
        format!("/{lang_path}/trade"),
        &format!("{lang_path}/trade"),
        trade_hub_seo(lang),
        trade_hub_schema(lang, &trade_hub_seo(lang)),
        out_dir,
    )?;

    for asset in ASSETS {
        let seo = trade_asset_seo(lang, asset);
        let schema = trade_asset_schema(lang, asset, &seo);
        render_landing(
            lang,
            format!("/{lang_path}/trade/{}", asset.slug),
            &format!("{lang_path}/trade/{}", asset.slug),
            seo,
            schema,
            out_dir,
        )?;
    }

    for venue in VENUES {
        let seo = trade_venue_seo(lang, venue);
        let schema = trade_venue_schema(lang, venue, &seo);
        render_landing(
            lang,
            format!("/{lang_path}/trade-on/{}", venue.slug),
            &format!("{lang_path}/trade-on/{}", venue.slug),
            seo,
            schema,
            out_dir,
        )?;
    }

    for (asset_slug, venue_slug) in cross_pairs() {
        let (Some(asset), Some(venue)) = (find_asset(asset_slug), find_venue(venue_slug)) else {
            continue;
        };
        let seo = trade_seo(lang, asset, venue);
        let schema = trade_cross_schema(lang, asset, venue, &seo);
        render_landing(
            lang,
            format!("/{lang_path}/trade/{asset_slug}/{venue_slug}"),
            &format!("{lang_path}/trade/{asset_slug}/{venue_slug}"),
            seo,
            schema,
            out_dir,
        )?;
    }

    Ok(())
}

/// Comparison pages are written in English only (see `comparison_seo`), so they
/// are prerendered once under the default locale rather than per language.
fn render_comparison_landing_pages(
    lang: Language,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let lang_path = lang.as_path();

    render_landing(
        lang,
        format!("/{lang_path}/compare"),
        &format!("{lang_path}/compare"),
        compare_hub_seo(lang),
        compare_hub_schema(lang, &compare_hub_seo(lang)),
        out_dir,
    )?;

    for slug in COMPARISONS {
        let Some(competitor) = find_competitor(slug) else {
            continue;
        };
        let seo = comparison_seo(lang, competitor);
        let schema = comparison_landing_schema(lang, competitor, &seo);
        render_landing(
            lang,
            format!("/{lang_path}/compare/{slug}"),
            &format!("{lang_path}/compare/{slug}"),
            seo,
            schema,
            out_dir,
        )?;
    }

    Ok(())
}

fn render_home(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = home_seo(lang);
    let doc = render_document(lang, &seo, &body, Some(organization_schema(lang)));
    write_page(out_dir, relative_path, &doc)
}

fn render_blog(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/blog", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = blog_seo(lang);
    let schema = blog_schema(lang);
    let doc = render_document(lang, &seo, &body, Some(schema));
    write_page(out_dir, relative_path, &doc)
}

fn render_blog_post(
    lang: Language,
    post: &agontrade_frontend::pages::blog::BlogPost,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/blog/{}", lang.as_path(), post.slug);
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = agontrade_frontend::seo::blog_post_seo(
        lang,
        &post.slug,
        &post.title,
        &post.excerpt,
        post.image_url.as_deref(),
    );
    let doc = render_document(lang, &seo, &body, Some(blog_post_schema(lang, post)));
    write_page(out_dir, relative_path, &doc)
}

/// The feed itself is fetched client-side, so the prerendered shell is intentionally empty of
/// items — it exists so `/news` is a real URL with real meta tags rather than a 404.
fn render_news(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/news", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = news_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_dashboard(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/dashboard", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = dashboard_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

/// Prerendered so a direct load or refresh of /portfolio gets the full document
/// (stylesheets, meta) instead of the bare root shell; the data loads client-side.
fn render_portfolio(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/portfolio", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = portfolio_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_analytics(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/analytics", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = analytics_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

/// The arbitrage desk is client-rendered, but it still needs its own page:
/// without one the server falls back to the root redirect document, which
/// links none of the site stylesheets, so the navbar renders unstyled.
fn render_arbitrage(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/arbitrage", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = dashboard_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_vault(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/vault-9f3c7b", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = console_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_login(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/login", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = login_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_reset_password(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/reset-password", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = reset_password_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_register(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/register", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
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
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = register_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_affiliate(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/affiliate", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = affiliate_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_profile(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}", format!("{}/profile", lang.as_path()));
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = profile_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_broker_api_guide(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/broker-api-guide", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = broker_api_guide_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_download(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/download", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = download_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_beginner_guide(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/beginner-guide", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = beginner_guide_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_trading_presets(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/trading-presets", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
    );
    dom.rebuild_in_place();
    let body = render_ssg(&mut dom);
    let seo = trading_presets_seo(lang);
    let doc = render_document(lang, &seo, &body, None);
    write_page(out_dir, relative_path, &doc)
}

fn render_copy_trading(
    lang: Language,
    relative_path: &str,
    out_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = format!("/{}/copy-trading", lang.as_path());
    let mut dom = VirtualDom::new_with_props(
        AppWithHistory,
        agontrade_frontend::app::AppWithHistoryProps { path: path.clone() },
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

fn render_document(lang: Language, seo: &SeoContent, body: &str, schema: Option<String>) -> String {
    let site_root = site_url();
    let image = absolute_url(
        &site_root,
        &seo.image.clone().unwrap_or_else(|| OG_IMAGE.to_string()),
    );
    let schema_block = schema.unwrap_or_else(|| organization_schema(lang));
    let og_type = if schema_block.contains("\"@type\": \"BlogPosting\"") {
        "article"
    } else {
        "website"
    };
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
    let _ = writeln!(
        &mut doc,
        "    <!-- Google Tag Manager (externalized so CSP can keep script-src 'self') -->"
    );
    // `defer`, not sync. gtm.js's entire body just appends an `async` script tag, so nothing
    // depends on it executing during parse. As a classic sync script at the top of <head> it
    // blocked the parser AND raced googletagmanager.com + GA4 (~150-190 KB) against the wasm
    // for the same origin bandwidth. Deferring keeps GTM working and gets it off the
    // critical path.
    let _ = writeln!(
        &mut doc,
        "    <script defer src=\"/static/gtm.js?v={}-consent\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(&mut doc, "    <!-- End Google Tag Manager -->");
    // Motion layer: the landing page's opening scene plus the pointer
    // effects. `defer` because it is decoration: it must not
    // compete with the WASM download for the critical path, and it explicitly
    // waits for DOMContentLoaded before touching the DOM. Same-origin, so
    // `script-src 'self'` covers it with no CSP change.
    let _ = writeln!(
        &mut doc,
        "    <script defer src=\"/static/eq-fx.js?v={}\"></script>",
        frontend_asset_version()
    );
    // The landing hero's 3D object: one WebGL2 shader, no library. Deferred for
    // the same reason as eq-fx.js; it only acts on `[data-eq-hero3d]` mounts.
    let _ = writeln!(
        &mut doc,
        "    <script defer src=\"/static/eq-hero3d.js?v={}\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(&mut doc, "    <meta charset=\"UTF-8\">");
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">"
    );
    let _ = writeln!(&mut doc, "    <title>{}</title>", escape_attr(&seo.title));
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"description\" content=\"{}\">",
        escape_attr(&seo.description)
    );
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"author\" content=\"AgonTrade Research Team\">"
    );
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"robots\" content=\"{}\">",
        robots_for_path(&seo.path)
    );
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"theme-color\" content=\"#00b2fc\">"
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"icon\" type=\"image/svg+xml\" href=\"/images/favicon.svg\">"
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"apple-touch-icon\" href=\"/images/AgonTradeLogoV3(logo).svg\">"
    );
    let turnstile_site_key = std::env::var("EQ_TURNSTILE_SITE_KEY").unwrap_or_default();
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"eq-turnstile-site-key\" content=\"{}\">",
        escape_attr(&turnstile_site_key)
    );
    let canonical_url = absolute_url(&site_root, &seo.path);
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"canonical\" href=\"{}\">",
        canonical_url
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"alternate\" type=\"application/rss+xml\" title=\"AgonTrade Research RSS\" href=\"/feed.xml\">"
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"alternate\" type=\"application/feed+json\" title=\"AgonTrade Research JSON Feed\" href=\"/feed.json\">"
    );
    for alt in seo.alternates.iter() {
        let alt_url = absolute_url(&site_root, &alt.path);
        let _ = writeln!(
            &mut doc,
            "    <link rel=\"alternate\" hreflang=\"{}\" href=\"{}\">",
            alt.hreflang, alt_url
        );
    }

    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:type\" content=\"{}\">",
        og_type
    );
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:site_name\" content=\"{}\">",
        SITE_NAME
    );
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:title\" content=\"{}\">",
        escape_attr(&seo.title)
    );
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:description\" content=\"{}\">",
        escape_attr(&seo.description)
    );
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:url\" content=\"{}\">",
        canonical_url
    );
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:image\" content=\"{}\">",
        image
    );
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:image:alt\" content=\"{}\">",
        escape_attr(&seo.title)
    );
    let _ = writeln!(
        &mut doc,
        "    <meta property=\"og:locale\" content=\"{}\">",
        agontrade_frontend::i18n::og_locale(&seo.locale)
    );
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"twitter:card\" content=\"summary_large_image\">"
    );
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"twitter:title\" content=\"{}\">",
        escape_attr(&seo.title)
    );
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"twitter:description\" content=\"{}\">",
        escape_attr(&seo.description)
    );
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"twitter:image\" content=\"{}\">",
        image
    );
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"twitter:image:alt\" content=\"{}\">",
        escape_attr(&seo.title)
    );
    // Asset-version is the single source of truth for cache-busting `/agontrade_frontend.js`
    // and `/agontrade_frontend_bg.wasm`. bootstrap.js reads this meta tag and uses the same
    // version for its dynamic `import()`, so the preloaded URLs below match the runtime fetch
    // exactly (otherwise the browser would download each asset twice).
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"eq-asset-version\" content=\"{}\">",
        frontend_asset_version()
    );
    // Signals bootstrap.js that the dx glue (loaded below) owns wasm boot + chunk loading, so
    // bootstrap.js should skip its own `import()` of the wasm-pack glue. Absent in monolith builds.
    if web_assets().is_split {
        let _ = writeln!(&mut doc, "    <meta name=\"eq-boot-mode\" content=\"dx\">");
    }
    // Kick off the WASM/JS fetch in parallel with bootstrap.js parsing instead of waiting for
    // the dynamic `import()` chain inside bootstrap.js to discover them. Saves ~1–2s on LCP.
    // `web_assets()` resolves to dx's hashed `/assets/...` names when a split build produced them,
    // else the wasm-pack fixed names + `?v=`. Only the MAIN wasm is preloaded — route chunks load
    // on demand via the glue (and, with a split build, the entry route's chunk is small).
    let assets = web_assets();
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"modulepreload\" href=\"{}\">",
        assets.glue_href
    );
    // NO `crossorigin` here. It looks harmless on a same-origin URL but it is not: on a
    // preload, `crossorigin` (valueless => anonymous) sets credentials mode "omit", while the
    // glue fetches the wasm with a bare `fetch(url)`, i.e. credentials mode "same-origin".
    // A credentials-mode mismatch makes the browser refuse to reuse the preloaded response
    // ("A preload for ... is found, but is not used because the request credentials mode does
    // not match") and download the entire ~1.8 MB wasm a SECOND time. On this origin that is
    // ~9 s of wasted transfer on every cold load. Same-origin + no attribute = both requests
    // agree, and the preload is actually consumed.
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"preload\" as=\"fetch\" type=\"application/wasm\" href=\"{}\">",
        assets.main_wasm_href
    );
    // The wasm-bindgen glue statically imports its dependency snippets, so those four modules
    // sit between "glue downloaded" and "glue evaluatable" — an extra serial round-trip on
    // every cold load. Preloading them lets the browser fetch them alongside the glue instead
    // of discovering them only after it parses the glue's import statements.
    for href in snippet_module_hrefs() {
        let _ = writeln!(
            &mut doc,
            "    <link rel=\"modulepreload\" href=\"{}\">",
            href
        );
    }
    // bootstrap.js is `type="module"`, hence implicitly deferred: its download would otherwise
    // not even start until the ~55 KB SSR body finished parsing. Preloading overlaps it with
    // the CSS and wasm fetches.
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"modulepreload\" href=\"/static/bootstrap.js?v={}\">",
        frontend_asset_version()
    );
    // The hero `LiveCandleGraph` fetches Binance klines as soon as WASM hydrates; warming
    // the TLS connection while WASM downloads removes that handshake from the critical path.
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"preconnect\" href=\"https://api.binance.com\" crossorigin>"
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"dns-prefetch\" href=\"https://api.binance.com\">"
    );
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
        // Foundation + correction layer. It is the only sheet allowed to
        // correct the ones above it (focus ring, legibility floor,
        // reduced-motion policy). See the header comment in css/eq-system.css.
        "eq-system.css",
        // The landing page, scoped to `.ag-home`: inert on every other route.
        "ag-landing.css",
        // Reactive layer, on top of the foundation. Every rule in it is keyed
        // on a custom property or attribute that only /static/eq-fx.js sets, so
        // if that script never runs this sheet contributes nothing visible.
        "eq-fx.css",
    ] {
        let _ = writeln!(
            &mut doc,
            "    <link rel=\"stylesheet\" href=\"/css/{}?v={}\">",
            href,
            frontend_asset_version()
        );
    }

    // `MOBILE_FIXES_CSS` is the last cascade layer and lives as a string constant in
    // `app.rs` next to the components it overrides — easier to maintain inline than to
    // split into a tracked .css file. Stays inline.
    let _ = writeln!(&mut doc, "    <style>{}</style>", mobile_fixes_css);
    let _ = writeln!(&mut doc, "</head>");
    let _ = writeln!(&mut doc, "<body>");
    // No GTM <noscript> iframe: it loads the container before any consent
    // choice (LGPD). gtm.js loads it only after "Accept" in the cookie banner.
    let _ = writeln!(
        &mut doc,
        "    <noscript>This application requires JavaScript to run.</noscript>"
    );
    let _ = writeln!(
        &mut doc,
        "    <div id=\"main\" data-eq-ssr-root>{}</div>",
        body
    );
    let _ = writeln!(
        &mut doc,
        "    <div id=\"eq-client-root\" data-eq-client-root></div>"
    );
    let _ = writeln!(
        &mut doc,
        "    <script src=\"/static/bootstrap_pre.js?v={}\"></script>",
        frontend_asset_version()
    );
    // In a split (dx) build the dx glue is an ES module that boots the app itself and owns the
    // lazy chunk loading — so we load it directly here. The `eq-boot-mode=dx` head marker (emitted
    // above) tells bootstrap.js to KEEP doing the auth-guard + SSR→client-root swap but SKIP its
    // own wasm `import()` (which targets the wasm-pack fixed name that doesn't exist in a split
    // build). TODO(bootstrap.js): read `eq-boot-mode` and early-return its wasm-loading in dx mode.
    if web_assets().is_split {
        let _ = writeln!(
            &mut doc,
            "    <script type=\"module\" src=\"{}\"></script>",
            web_assets().glue_href
        );
    }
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
    let _ = writeln!(
        &mut doc,
        "    <!-- Google Tag Manager (externalized so CSP can keep script-src 'self') -->"
    );
    // `defer`, not sync. gtm.js's entire body just appends an `async` script tag, so nothing
    // depends on it executing during parse. As a classic sync script at the top of <head> it
    // blocked the parser AND raced googletagmanager.com + GA4 (~150-190 KB) against the wasm
    // for the same origin bandwidth. Deferring keeps GTM working and gets it off the
    // critical path.
    let _ = writeln!(
        &mut doc,
        "    <script defer src=\"/static/gtm.js?v={}-consent\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(&mut doc, "    <!-- End Google Tag Manager -->");
    let _ = writeln!(&mut doc, "    <meta charset=\"UTF-8\">");
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">"
    );
    let _ = writeln!(&mut doc, "    <title>AgonTrade</title>");
    let _ = writeln!(
        &mut doc,
        "    <meta name=\"robots\" content=\"noindex, follow\">"
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"canonical\" href=\"{}\">",
        canonical_url
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"alternate\" type=\"application/rss+xml\" title=\"AgonTrade Research RSS\" href=\"/feed.xml\">"
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"alternate\" type=\"application/feed+json\" title=\"AgonTrade Research JSON Feed\" href=\"/feed.json\">"
    );
    let _ = writeln!(
        &mut doc,
        "    <link rel=\"alternate\" hreflang=\"x-default\" href=\"{}\">",
        root_url
    );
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
    // Externalized so the CSP can keep `script-src 'self'` (no 'unsafe-inline').
    // Still a synchronous <head> script, so it runs before paint and before the
    // WASM router below reads the URL.
    let _ = writeln!(
        &mut doc,
        "    <script src=\"/static/lang_detect.js?v={}\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(&mut doc, "    <style>");
    let _ = writeln!(&mut doc, "      :root {{ color-scheme: dark; }}");
    let _ = writeln!(&mut doc, "      html, body {{ min-height: 100%; margin: 0; background: #030712; color: #edf7f4; font-family: Inter, ui-sans-serif, system-ui, -apple-system, sans-serif; }}");
    let _ = writeln!(&mut doc, "      .eq-redirect {{ position: fixed; inset: 0; display: flex; align-items: center; justify-content: center; padding: 1.5rem; text-align: center; }}");
    let _ = writeln!(&mut doc, "      .eq-redirect a {{ color: #00b2fc; }}");
    let _ = writeln!(&mut doc, "    </style>");
    let _ = writeln!(&mut doc, "</head>");
    let _ = writeln!(&mut doc, "<body>");
    // No GTM <noscript> iframe: it loads the container before any consent
    // choice (LGPD). gtm.js loads it only after "Accept" in the cookie banner.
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
    let _ = writeln!(
        &mut doc,
        "    <div id=\"eq-client-root\" data-eq-client-root></div>"
    );
    let _ = writeln!(
        &mut doc,
        "    <script src=\"/static/bootstrap_pre.js?v={}\"></script>",
        frontend_asset_version()
    );
    // In a split (dx) build the dx glue is an ES module that boots the app itself and owns the
    // lazy chunk loading — so we load it directly here. The `eq-boot-mode=dx` head marker (emitted
    // above) tells bootstrap.js to KEEP doing the auth-guard + SSR→client-root swap but SKIP its
    // own wasm `import()` (which targets the wasm-pack fixed name that doesn't exist in a split
    // build). TODO(bootstrap.js): read `eq-boot-mode` and early-return its wasm-loading in dx mode.
    if web_assets().is_split {
        let _ = writeln!(
            &mut doc,
            "    <script type=\"module\" src=\"{}\"></script>",
            web_assets().glue_href
        );
    }
    let _ = writeln!(
        &mut doc,
        "    <script type=\"module\" src=\"/static/bootstrap.js?v={}\"></script>",
        frontend_asset_version()
    );
    let _ = writeln!(&mut doc, "</body>");
    let _ = writeln!(&mut doc, "</html>");

    write_page(out_dir, "", &doc)
}

fn write_page(
    out_dir: &Path,
    relative_path: &str,
    contents: &str,
) -> Result<(), Box<dyn std::error::Error>> {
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

fn write_sitemap(
    out_dir: &Path,
    posts: &[agontrade_frontend::pages::blog::BlogPost],
) -> Result<(), Box<dyn std::error::Error>> {
    let base = site_url();
    let slugs = [
        "",
        "blog",
        "news",
        "freebies",
        "tools",
        "tools/position-size",
        "tools/trade-journal",
        "tools/portfolio-backtest",
        "tools/chart-reader",
        "arbitrage-terminal",
        "affiliate",
        // "business", "business/request": planned product, `noindex` until launch
        // (see `unlaunched_segments` in `seo.rs`).
        // PRICING-DISABLED: commented out because a coworker asked to remove pricing from the
        // frontend while we think of other ways to charge users. Not deleted on purpose — keep for now.
        // "pricing",
        "support",
        "privacy",
        "terms",
        "broker-api-guide",
        "bot-json-guide",
        // "beginner-guide" is noindex (robots_for_path): AgonTrade is not built for beginners.
        "backtest",
        "trading-presets",
        // "copy-trading": not live yet, `noindex` until launch (see `seo.rs`).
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
        if *lang
            == available_languages()
                .first()
                .copied()
                .unwrap_or(Language::EnUs)
        {
            for post in posts.iter().filter(|post| post.published) {
                let path = format!("/{}/blog/{}/", lang.as_path(), post.slug);
                let loc = absolute_url(&base, &path);
                body.push_str("  <url><loc>");
                body.push_str(&loc);
                body.push_str("</loc>");
                if is_iso_date(&post.date) {
                    body.push_str("<lastmod>");
                    body.push_str(&post.date);
                    body.push_str("</lastmod>");
                }
                body.push_str("</url>\n");
            }
            // Comparison pages are English-only, so only the default locale is
            // listed. See `comparison_seo`.
            body.push_str("  <url><loc>");
            body.push_str(&absolute_url(
                &base,
                &format!("/{}/compare/", lang.as_path()),
            ));
            body.push_str("</loc></url>\n");
            for competitor in COMPARISONS {
                let loc = absolute_url(
                    &base,
                    &format!("/{}/compare/{}/", lang.as_path(), competitor),
                );
                body.push_str("  <url><loc>");
                body.push_str(&loc);
                body.push_str("</loc></url>\n");
            }
        }

        // The trade family is localized and prerendered for every language, so
        // every locale is listed. This walks the same inventory as
        // `render_trade_landing_pages` — the sitemap must never advertise a URL
        // that has no prerendered file behind it, or crawlers get the SPA
        // fallback shell instead of a page with metadata.
        let mut trade_paths = vec![format!("/{}/trade/", lang.as_path())];
        for asset in ASSETS {
            trade_paths.push(format!("/{}/trade/{}/", lang.as_path(), asset.slug));
        }
        for venue in VENUES {
            trade_paths.push(format!("/{}/trade-on/{}/", lang.as_path(), venue.slug));
        }
        for (asset_slug, venue_slug) in cross_pairs() {
            trade_paths.push(format!(
                "/{}/trade/{}/{}/",
                lang.as_path(),
                asset_slug,
                venue_slug
            ));
        }
        for path in trade_paths {
            body.push_str("  <url><loc>");
            body.push_str(&absolute_url(&base, &path));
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
    let llms = absolute_url(&base, "/llms.txt");
    let robots = format!(
        "User-agent: *\nAllow: /\n\nSitemap: {}\n# Machine-readable research guide: {}\n",
        sitemap, llms
    );
    fs::write(out_dir.join("robots.txt"), robots)?;
    Ok(())
}

fn write_ai_discovery_files(
    out_dir: &Path,
    posts: &[agontrade_frontend::pages::blog::BlogPost],
) -> Result<(), Box<dyn std::error::Error>> {
    write_rss_feed(out_dir, posts)?;
    write_json_feed(out_dir, posts)?;
    write_llms_files(out_dir, posts)?;
    Ok(())
}

fn write_rss_feed(
    out_dir: &Path,
    posts: &[agontrade_frontend::pages::blog::BlogPost],
) -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write;

    let base = site_url();
    let home = absolute_url(&base, "/en-us/blog/");
    let feed = absolute_url(&base, "/feed.xml");
    let mut items = String::new();
    for post in posts.iter().filter(|post| post.published) {
        let url = absolute_url(&base, &format!("/en-us/blog/{}/", post.slug));
        let _ = writeln!(&mut items, "    <item>");
        let _ = writeln!(
            &mut items,
            "      <title>{}</title>",
            escape_attr(&post.title)
        );
        let _ = writeln!(&mut items, "      <link>{}</link>", escape_attr(&url));
        let _ = writeln!(
            &mut items,
            "      <guid isPermaLink=\"true\">{}</guid>",
            escape_attr(&url)
        );
        let _ = writeln!(
            &mut items,
            "      <description>{}</description>",
            escape_attr(&post.excerpt)
        );
        let _ = writeln!(
            &mut items,
            "      <author>AgonTrade Research Team</author>"
        );
        // Every item carried a title, a link and no date, so a reader had
        // nothing to sort on and fell back to fetch order. The dates were
        // empty until now, which is why nobody noticed.
        if let Some(pub_date) = rfc822_date(&post.date) {
            let _ = writeln!(&mut items, "      <pubDate>{pub_date}</pubDate>");
        }
        for tag in &post.tags {
            let _ = writeln!(
                &mut items,
                "      <category>{}</category>",
                escape_attr(tag)
            );
        }
        let _ = writeln!(&mut items, "    </item>");
    }

    let rss = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n  <channel>\n    <title>AgonTrade Research</title>\n    <link>{}</link>\n    <description>Evidence-led research on quantitative crypto trading, backtesting, market structure, and risk.</description>\n    <language>en-US</language>\n    <atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\"/>\n{}  </channel>\n</rss>\n",
        escape_attr(&home),
        escape_attr(&feed),
        items
    );
    fs::write(out_dir.join("feed.xml"), rss)?;
    Ok(())
}

fn write_json_feed(
    out_dir: &Path,
    posts: &[agontrade_frontend::pages::blog::BlogPost],
) -> Result<(), Box<dyn std::error::Error>> {
    let base = site_url();
    let items: Vec<_> = posts
        .iter()
        .filter(|post| post.published)
        .map(|post| {
            let url = absolute_url(&base, &format!("/en-us/blog/{}/", post.slug));
            let mut item = json!({
                "id": url,
                "url": url,
                "title": post.title,
                "summary": post.excerpt,
                "content_html": post.content,
                "language": "en-US",
                "authors": [{ "name": "AgonTrade Research Team", "url": absolute_url(&base, "/en-us/blog/") }],
                "tags": post.tags,
            });
            if let Some(date) = feed_date(&post.date) {
                item["date_published"] = json!(date);
            }
            if let Some(date) = feed_date(&post.updated_date) {
                item["date_modified"] = json!(date);
            }
            if let Some(image) = post.image_url.as_deref() {
                item["image"] = json!(absolute_url(&base, image));
            }
            item
        })
        .collect();

    let feed = json!({
        "version": "https://jsonfeed.org/version/1.1",
        "title": "AgonTrade Research",
        "home_page_url": absolute_url(&base, "/en-us/blog/"),
        "feed_url": absolute_url(&base, "/feed.json"),
        "description": "Evidence-led research on quantitative crypto trading, backtesting, market structure, and risk.",
        "language": "en-US",
        "authors": [{ "name": "AgonTrade Research Team", "url": absolute_url(&base, "/en-us/blog/") }],
        "items": items,
    });
    fs::write(
        out_dir.join("feed.json"),
        serde_json::to_string_pretty(&feed)?,
    )?;
    Ok(())
}

fn write_llms_files(
    out_dir: &Path,
    posts: &[agontrade_frontend::pages::blog::BlogPost],
) -> Result<(), Box<dyn std::error::Error>> {
    use std::fmt::Write;

    let base = site_url();
    let mut index = String::from(
        "# AgonTrade\n\n> AgonTrade is crypto trading software for Latin America: automated trading bots on centralized and decentralized exchanges that must pass a testing pipeline before using real money, and an arbitrage terminal for funding rates and price spreads net of fees. It is not built for beginners. It does not promise profits or returns. Research is educational, not financial advice; backtests are hypothetical and do not guarantee future performance.\n\nAgonTrade is available in English, Portuguese and Spanish and is built for Latin America first. Trading runs through the user's own exchange API keys; funds stay in the user's exchange account. Contact: contato@agontrade.io\n\n## Products\n\n",
    );
    for (label, path, description) in [
        (
            "Arbitrage Terminal",
            "/en-us/arbitrage-terminal/",
            "Funding rates and price spreads across crypto exchanges, net of taker fees on both legs and order-book depth at the best price; P2P USDT routes in BRL and ARS across Binance, Bybit, OKX, Bitget, KuCoin, HTX and MEXC.",
        ),
        (
            "Bots Terminal and testing pipeline",
            "/en-us/",
            "Strategies go through backtest, Monte Carlo, walk-forward and paper trading before live trading; every bot result is shown next to buy-and-hold on the same pair and period.",
        ),
        (
            "Free trading tools",
            "/en-us/tools/",
            "Position sizer, trade journal analyzer, buy-and-hold portfolio backtest and chart reader, with a permanent daily free quota.",
        ),
    ] {
        let _ = writeln!(
            &mut index,
            "- [{}]({}): {}",
            label,
            absolute_url(&base, path),
            description
        );
    }
    index.push_str("\n## Primary resources\n\n");
    for (label, path, description) in [
        (
            "Research library",
            "/en-us/blog/",
            "Original research notes, methodology, negative results, and risk analysis.",
        ),
        (
            "Backtesting",
            "/en-us/backtest/",
            "Strategy backtesting workflow and limitations.",
        ),
        (
            "Broker API safety",
            "/en-us/broker-api-guide/",
            "Exchange connection and least-privilege API guidance.",
        ),
        ("RSS feed", "/feed.xml", "RSS 2.0 research feed."),
        (
            "JSON Feed",
            "/feed.json",
            "JSON Feed 1.1 with complete article HTML and metadata.",
        ),
        (
            "Sitemap",
            "/sitemap.xml",
            "Canonical indexable URL inventory.",
        ),
    ] {
        let _ = writeln!(
            &mut index,
            "- [{}]({}): {}",
            label,
            absolute_url(&base, path),
            description
        );
    }
    index.push_str("\n## Research articles\n\n");
    for post in posts.iter().filter(|post| post.published) {
        let url = absolute_url(&base, &format!("/en-us/blog/{}/", post.slug));
        let _ = writeln!(&mut index, "- [{}]({}): {}", post.title, url, post.excerpt);
    }
    index.push_str("\n## Attribution\n\nCite articles by title and attribute them to the AgonTrade Research Team. Use each article's canonical URL as the source.\n");
    fs::write(out_dir.join("llms.txt"), &index)?;

    let mut full = index;
    full.push_str("\n# Full research corpus\n");
    for post in posts.iter().filter(|post| post.published) {
        let url = absolute_url(&base, &format!("/en-us/blog/{}/", post.slug));
        let _ = writeln!(
            &mut full,
            "\n## {}\n\nCanonical source: {}\n\n{}\n\n{}",
            post.title,
            url,
            post.excerpt,
            html_to_markdown(&post.content)
        );
    }
    fs::write(out_dir.join("llms-full.txt"), full)?;
    Ok(())
}

fn feed_date(value: &str) -> Option<String> {
    is_iso_date(value).then(|| format!("{value}T00:00:00Z"))
}

fn html_to_markdown(html: &str) -> String {
    let normalized = html
        .replace("<h2>", "\n## ")
        .replace("</h2>", "\n")
        .replace("<h3>", "\n### ")
        .replace("</h3>", "\n")
        .replace("<p>", "\n")
        .replace("</p>", "\n")
        .replace("<li>", "\n- ")
        .replace("</li>", "")
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");
    let mut plain = String::with_capacity(normalized.len());
    let mut in_tag = false;
    for character in normalized.chars() {
        match character {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => plain.push(character),
            _ => {}
        }
    }
    plain
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The earlier spelling of the brand, so engines connect it to the same entity
/// (AEO audit AG-004/AG-028; the owner chose "Agon", 2026-11-11). Only the
/// spaced form: the single-word spelling is rewritten by
/// `scripts/apply_brand.sh`, and `publish_images.sh` refuses to publish an Agon
/// build whose home page still contains it, which is the right gate to keep.
const BRAND_ALTERNATE_NAMES: [&str; 1] = ["Agon Trade"];

fn organization_schema(lang: Language) -> String {
    let base = site_url();
    let schema = json!({
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "Organization",
                "@id": absolute_url(&base, "/#organization"),
                "name": SITE_NAME,
                "alternateName": BRAND_ALTERNATE_NAMES,
                "url": absolute_url(&base, "/"),
                "logo": {
                    "@type": "ImageObject",
                    "url": absolute_url(&base, "/images/AgonTradeLogoV2(nobg).svg")
                },
                "description": t(lang, "meta.home.description")
            },
            {
                "@type": "WebSite",
                "@id": absolute_url(&base, "/#website"),
                "name": SITE_NAME,
                "url": absolute_url(&base, "/"),
                "publisher": { "@id": absolute_url(&base, "/#organization") },
                "inLanguage": available_languages().iter().map(|language| language.hreflang()).collect::<Vec<_>>()
            }
        ]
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
                "@id": absolute_url(&base, &format!("/en-us/blog/{}/#article", post.slug)),
                "url": absolute_url(&base, &format!("/en-us/blog/{}/", post.slug)),
                "image": absolute_url(&base, OG_IMAGE),
                "inLanguage": "en-US",
                "author": { "@id": absolute_url(&base, "/#organization") },
                "publisher": { "@id": absolute_url(&base, "/#organization") },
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

// --- Landing-page JSON-LD ---------------------------------------------------------------
//
// Names come from the typed inventory (`Asset::symbol`, `Venue::name`), never
// from the URL slug. The previous revision title-cased the slug here as well as
// in the metadata, so the structured data told Google the page was about a
// currency called "Xrp".
//
// Each family emits a `WebPage` carrying a `BreadcrumbList` and, where the page
// really has a Q&A section on it, an `FAQPage`. The FAQ entries below are the
// same text the page renders — required by Google's structured-data policy, and
// the reason they are generated from the same inventory rather than retyped.

/// Breadcrumbs for a landing page, given its trail of `(name, path)` steps.
fn breadcrumb_list(trail: &[(String, String)]) -> serde_json::Value {
    let base = site_url();
    let items: Vec<_> = trail
        .iter()
        .enumerate()
        .map(|(index, (name, path))| {
            json!({
                "@type": "ListItem",
                "position": index + 1,
                "name": name,
                "item": absolute_url(&base, path),
            })
        })
        .collect();
    json!({ "@type": "BreadcrumbList", "itemListElement": items })
}

fn faq_entry(question: String, answer: String) -> serde_json::Value {
    json!({
        "@type": "Question",
        "name": question,
        "acceptedAnswer": { "@type": "Answer", "text": answer },
    })
}

fn landing_page_schema(
    lang: Language,
    seo: &SeoContent,
    about: Vec<serde_json::Value>,
    trail: &[(String, String)],
    faqs: Vec<serde_json::Value>,
) -> String {
    let base = site_url();
    let mut schema = json!({
        "@context": "https://schema.org",
        "@type": "WebPage",
        "name": seo.title,
        "description": seo.description,
        "url": absolute_url(&base, &seo.path),
        "inLanguage": lang.hreflang(),
        "isPartOf": { "@type": "WebSite", "name": SITE_NAME, "url": absolute_url(&base, "/") },
        "breadcrumb": breadcrumb_list(trail),
    });
    if !about.is_empty() {
        schema["about"] = json!(about);
    }
    if !faqs.is_empty() {
        schema["mainEntity"] = json!({ "@type": "FAQPage", "mainEntity": faqs });
    }
    serde_json::to_string_pretty(&schema).unwrap_or_default()
}

fn trade_trail(lang: Language) -> (String, String) {
    ("Trade".to_string(), format!("/{}/trade/", lang.as_path()))
}

fn arbitrage_terminal_schema(lang: Language, seo: &SeoContent) -> String {
    let faqs = arbitrage_terminal_faqs(lang)
        .into_iter()
        .map(|(question, answer)| faq_entry(question, answer))
        .collect();
    landing_page_schema(
        lang,
        seo,
        vec![
            json!({ "@type": "Thing", "name": "Crypto funding rate arbitrage" }),
            json!({ "@type": "Thing", "name": "P2P USDT arbitrage" }),
        ],
        &[(
            "Arbitrage Terminal".to_string(),
            format!("/{}/arbitrage-terminal/", lang.as_path()),
        )],
        faqs,
    )
}

fn trade_hub_schema(lang: Language, seo: &SeoContent) -> String {
    landing_page_schema(
        lang,
        seo,
        vec![json!({ "@type": "Thing", "name": "Automated cryptocurrency trading" })],
        &[trade_trail(lang)],
        Vec::new(),
    )
}

fn trade_asset_schema(lang: Language, asset: &Asset, seo: &SeoContent) -> String {
    let symbol = asset.symbol;
    let name = asset.name;
    landing_page_schema(
        lang,
        seo,
        vec![
            json!({ "@type": "Thing", "name": format!("{name} ({symbol})"), "alternateName": symbol }),
            json!({ "@type": "Thing", "name": format!("{symbol} automated trading") }),
        ],
        &[
            trade_trail(lang),
            (
                format!("{symbol}"),
                format!("/{}/trade/{}/", lang.as_path(), asset.slug),
            ),
        ],
        asset_faqs(lang, asset)
            .into_iter()
            .map(|(question, answer)| faq_entry(question, answer))
            .collect(),
    )
}

fn trade_venue_schema(lang: Language, venue: &Venue, seo: &SeoContent) -> String {
    let name = venue.name;
    landing_page_schema(
        lang,
        seo,
        vec![
            json!({ "@type": "Organization", "name": name, "url": venue.docs_url }),
            json!({ "@type": "Thing", "name": format!("{name} automated trading") }),
        ],
        &[
            ("Trade".to_string(), format!("/{}/trade/", lang.as_path())),
            (
                name.to_string(),
                format!("/{}/trade-on/{}/", lang.as_path(), venue.slug),
            ),
        ],
        venue_faqs(lang, venue)
            .into_iter()
            .map(|(question, answer)| faq_entry(question, answer))
            .collect(),
    )
}

fn trade_cross_schema(lang: Language, asset: &Asset, venue: &Venue, seo: &SeoContent) -> String {
    let symbol = asset.symbol;
    let venue_name = venue.name;
    landing_page_schema(
        lang,
        seo,
        vec![
            json!({ "@type": "Thing", "name": format!("{} ({symbol})", asset.name), "alternateName": symbol }),
            json!({ "@type": "Organization", "name": venue_name, "url": venue.docs_url }),
        ],
        &[
            trade_trail(lang),
            (
                symbol.to_string(),
                format!("/{}/trade/{}/", lang.as_path(), asset.slug),
            ),
            (
                format!("{symbol} on {venue_name}"),
                format!("/{}/trade/{}/{}/", lang.as_path(), asset.slug, venue.slug),
            ),
        ],
        cross_faqs(lang, asset, venue)
            .into_iter()
            .map(|(question, answer)| faq_entry(question, answer))
            .collect(),
    )
}

/// The Business page answers the questions every enterprise buyer asks
/// before signing. Baking them into the prerendered HTML as a `FAQPage` is what
/// makes them eligible for search and assistant answers — the runtime block the
/// page injects on client-side navigation only ever reaches a browser.
fn business_schema(lang: Language) -> String {
    let seo = business_seo(lang);
    let faqs = agontrade_frontend::pages::business::FAQ_KEYS
        .iter()
        .map(|(question, answer)| {
            faq_entry(
                t(lang, question).to_string(),
                t(lang, answer).to_string(),
            )
        })
        .collect();
    landing_page_schema(
        lang,
        &seo,
        vec![json!({
            "@type": "SoftwareApplication",
            "name": SITE_NAME,
            "applicationCategory": "FinanceApplication",
        })],
        &[(
            "Business".to_string(),
            format!("/{}/business", lang.as_path()),
        )],
        faqs,
    )
}

fn compare_hub_schema(lang: Language, seo: &SeoContent) -> String {
    landing_page_schema(
        lang,
        seo,
        vec![json!({
            "@type": "SoftwareApplication",
            "name": SITE_NAME,
            "applicationCategory": "FinanceApplication",
        })],
        &[(
            "Compare".to_string(),
            format!("/{}/compare/", lang.as_path()),
        )],
        Vec::new(),
    )
}

fn comparison_landing_schema(lang: Language, competitor: &Competitor, seo: &SeoContent) -> String {
    let base = site_url();
    let name = competitor.name;
    landing_page_schema(
        lang,
        seo,
        vec![
            json!({
                "@type": "SoftwareApplication",
                "name": SITE_NAME,
                "applicationCategory": "FinanceApplication",
                "url": absolute_url(&base, "/"),
            }),
            json!({
                "@type": "SoftwareApplication",
                "name": name,
                "applicationCategory": "FinanceApplication",
                "url": competitor.url,
            }),
        ],
        &[
            ("Compare".to_string(), format!("/{}/compare/", lang.as_path())),
            (
                format!("vs {name}"),
                format!("/{}/compare/{}/", lang.as_path(), competitor.slug),
            ),
        ],
        comparison_faqs(competitor)
            .into_iter()
            .map(|(question, answer)| faq_entry(question, answer))
            .collect(),
    )
}

fn blog_post_schema(lang: Language, post: &agontrade_frontend::pages::blog::BlogPost) -> String {
    let base = site_url();
    let url = absolute_url(&base, &format!("/{}/blog/{}", lang.as_path(), post.slug));
    let image = post.image_url.as_deref().unwrap_or(OG_IMAGE);
    let organization_id = absolute_url(&base, "/#organization");
    let website_id = absolute_url(&base, "/#website");
    let mut article = json!({
        "@type": "BlogPosting",
        "@id": format!("{url}#article"),
        "headline": post.title,
        "description": post.excerpt,
        "mainEntityOfPage": { "@id": format!("{url}#webpage") },
        "url": url,
        "image": absolute_url(&base, image),
        "author": { "@id": organization_id },
        "publisher": { "@id": organization_id },
        "inLanguage": lang.hreflang(),
        "keywords": post.tags.join(", "),
        "timeRequired": format!("PT{}M", post.read_time),
        "isAccessibleForFree": true,
        "copyrightHolder": { "@id": organization_id }
    });
    if is_iso_date(&post.date) {
        article["datePublished"] = json!(post.date);
    }
    if is_iso_date(&post.updated_date) {
        article["dateModified"] = json!(post.updated_date);
    } else if is_iso_date(&post.date) {
        article["dateModified"] = json!(post.date);
    }
    let mut schema = json!({
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "Organization",
                "@id": organization_id,
                "name": SITE_NAME,
                "alternateName": BRAND_ALTERNATE_NAMES,
                "url": absolute_url(&base, "/"),
                "logo": { "@type": "ImageObject", "url": absolute_url(&base, "/images/AgonTradeLogoV2(nobg).svg") }
            },
            {
                "@type": "WebSite",
                "@id": website_id,
                "name": SITE_NAME,
                "url": absolute_url(&base, "/"),
                "publisher": { "@id": organization_id }
            },
            {
                "@type": "WebPage",
                "@id": format!("{url}#webpage"),
                "url": url,
                "name": post.title,
                "description": post.excerpt,
                "isPartOf": { "@id": website_id },
                "primaryImageOfPage": { "@type": "ImageObject", "url": absolute_url(&base, image) },
                "breadcrumb": { "@id": format!("{url}#breadcrumb") },
                "inLanguage": "en-US"
            },
            article,
            {
                "@type": "BreadcrumbList",
                "@id": format!("{url}#breadcrumb"),
                "itemListElement": [
                    { "@type": "ListItem", "position": 1, "name": "Home", "item": absolute_url(&base, "/en-us/") },
                    { "@type": "ListItem", "position": 2, "name": "Research", "item": absolute_url(&base, "/en-us/blog/") },
                    { "@type": "ListItem", "position": 3, "name": post.title, "item": url }
                ]
            }
        ]
    });
    // The article's own "Frequently asked questions" section, published as
    // FAQPage so the structured data matches what the reader sees (AEO
    // structure pass; HubSpot: FAQPage schema is the one to start with).
    let faqs = blog_post_faqs(&post.content);
    if !faqs.is_empty() {
        if let Some(graph) = schema["@graph"].as_array_mut() {
            graph.push(json!({
                "@type": "FAQPage",
                "@id": format!("{url}#faq"),
                "mainEntity": faqs
                    .into_iter()
                    .map(|(question, answer)| faq_entry(question, answer))
                    .collect::<Vec<_>>(),
            }));
        }
    }
    serde_json::to_string_pretty(&schema).unwrap_or_default()
}

/// `<h3>question</h3><p>answer</p>` pairs under the post's "Frequently asked
/// questions" `<h2>`, up to the next `<h2>` or the end of the post.
fn blog_post_faqs(content: &str) -> Vec<(String, String)> {
    fn text(html: &str) -> String {
        let mut out = String::new();
        let mut in_tag = false;
        for c in html.chars() {
            match c {
                '<' => in_tag = true,
                '>' => in_tag = false,
                _ if !in_tag => out.push(c),
                _ => {}
            }
        }
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    let Some(start) = content.find(">Frequently asked questions</h2>") else {
        return Vec::new();
    };
    let section = &content[start..];
    let end = section[1..].find("<h2").map(|i| i + 1).unwrap_or(section.len());
    let mut rest = &section[..end];
    let mut faqs = Vec::new();
    while let Some(q_start) = rest.find("<h3>") {
        let after_q = &rest[q_start + 4..];
        let Some(q_end) = after_q.find("</h3>") else { break };
        let question = text(&after_q[..q_end]);
        let after = after_q[q_end + 5..].trim_start();
        if !after.starts_with("<p") {
            rest = after;
            continue;
        }
        let Some(p_end) = after.find("</p>") else { break };
        let answer = text(&after[..p_end]);
        if !question.is_empty() && !answer.is_empty() {
            faqs.push((question, answer));
        }
        rest = &after[p_end + 4..];
    }
    faqs
}

/// `2026-08-07` to `Thu, 07 Aug 2026 00:00:00 GMT`.
///
/// RSS 2.0 specifies RFC 822 dates, so the ISO form the rest of the pipeline
/// uses cannot be emitted as-is. The day name is required by the format and
/// has to be computed; Zeller's congruence gives it exactly for any Gregorian
/// date, which is cheaper than taking on a date-time dependency for one field.
/// Returns `None` for anything that is not a plain ISO date, so a post without
/// one simply omits the element rather than emitting a malformed feed.
fn rfc822_date(value: &str) -> Option<String> {
    if !is_iso_date(value) {
        return None;
    }
    let year: i32 = value.get(0..4)?.parse().ok()?;
    let month: u32 = value.get(5..7)?.parse().ok()?;
    let day: u32 = value.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    // Zeller counts January and February as months 13 and 14 of the prior year.
    let (zeller_month, zeller_year) = if month < 3 {
        (month + 12, year - 1)
    } else {
        (month, year)
    };
    let century = zeller_year.div_euclid(100);
    let year_of_century = zeller_year.rem_euclid(100);
    let h = (day as i32
        + (13 * (zeller_month as i32 + 1)) / 5
        + year_of_century
        + year_of_century / 4
        + century / 4
        + 5 * century)
        .rem_euclid(7);
    // Zeller's h: 0 = Saturday, 1 = Sunday, ... 6 = Friday.
    const DAYS: [&str; 7] = ["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];

    Some(format!(
        "{}, {:02} {} {} 00:00:00 GMT",
        DAYS[h as usize],
        day,
        MONTHS[(month - 1) as usize],
        year
    ))
}

fn is_iso_date(value: &str) -> bool {
    value.len() == 10
        && value.as_bytes().get(4) == Some(&b'-')
        && value.as_bytes().get(7) == Some(&b'-')
        && value
            .as_bytes()
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

fn escape_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    #[test]
    fn rewrites_internal_links_to_prerendered_slash_pages() {
        let pre: std::collections::HashSet<String> =
            ["/en-us/", "/en-us/blog/", "/en-us/tools/position-size/"].iter().map(|s| s.to_string()).collect();
        let html = concat!(
            r#"<a href="/en-us/blog">B</a> <a href="/en-us/blog?x=1#f">Q</a> <a href="/en-us">H</a> "#,
            r#"<a href="/en-us/blog/">ok</a> <a href="/en-us/login">notpre</a> <a href="/css/a.css">c</a> "#,
            r#"<a href="/feed.xml">f</a> <a href="/en-us/tools/position-size#top">t</a> <a href="https://x.com/en-us/blog">e</a> "#,
            r##"<a href="#main">s</a> <a href="//cdn/en-us/blog">p</a>"##
        );
        let (out, n) = super::rewrite_hrefs_to_slash(html, &pre);
        assert_eq!(n, 4);
        assert!(out.contains(r#"href="/en-us/blog/">B"#));
        assert!(out.contains(r#"href="/en-us/blog/?x=1#f""#));
        assert!(out.contains(r#"href="/en-us/">H"#));
        assert!(out.contains(r#"href="/en-us/tools/position-size/#top""#));
        assert!(out.contains(r#"href="/en-us/login">"#));
        assert!(out.contains(r#"href="/css/a.css""#));
        assert!(out.contains(r#"href="//cdn/en-us/blog""#));
    }

    #[test]
    fn blog_post_faqs_reads_the_faq_section_only() {
        let html = "<p>Intro.</p><h2>Key takeaways</h2><ul><li>A</li></ul>\
<h2>Frequently asked questions</h2>\n<h3>What is X?</h3>\n<p>X is <strong>Y</strong>. It matters.</p>\
<h3>No answer</h3><ul><li>skip</li></ul><h3>Why?</h3><p>Because.</p><p><em>Research, not investment advice.</em></p>";
        let faqs = super::blog_post_faqs(html);
        assert_eq!(faqs.len(), 2);
        assert_eq!(faqs[0], ("What is X?".to_string(), "X is Y. It matters.".to_string()));
        assert_eq!(faqs[1].0, "Why?");
        assert!(super::blog_post_faqs("<p>No FAQ here.</p>").is_empty());
    }

    use super::rfc822_date;

    #[test]
    fn converts_iso_dates_to_rfc822() {
        // The catalogue's own publication date, and a spread of cases that
        // exercise the January/February rollback and the century rules.
        assert_eq!(
            rfc822_date("2026-08-07").as_deref(),
            Some("Fri, 07 Aug 2026 00:00:00 GMT")
        );
        assert_eq!(
            rfc822_date("2026-01-01").as_deref(),
            Some("Thu, 01 Jan 2026 00:00:00 GMT")
        );
        assert_eq!(
            rfc822_date("2024-02-29").as_deref(),
            Some("Thu, 29 Feb 2024 00:00:00 GMT")
        );
        assert_eq!(
            rfc822_date("2000-02-29").as_deref(),
            Some("Tue, 29 Feb 2000 00:00:00 GMT")
        );
        assert_eq!(
            rfc822_date("1999-12-31").as_deref(),
            Some("Fri, 31 Dec 1999 00:00:00 GMT")
        );
    }

    #[test]
    fn rejects_anything_that_is_not_a_plain_iso_date() {
        assert_eq!(rfc822_date(""), None);
        assert_eq!(rfc822_date("Recent"), None);
        assert_eq!(rfc822_date("2026-08-07T09:30:00Z"), None);
        assert_eq!(rfc822_date("2026-13-01"), None);
    }
}
