#[derive(Clone, Debug)]
pub struct SeoContent {
    pub title: String,
    pub description: String,
    pub path: String,
    pub image: Option<String>,
    pub locale: String,
    pub alternates: Vec<SeoAlternateLocale>,
}

#[derive(Clone, Debug)]
pub struct SeoAlternateLocale {
    pub hreflang: String,
    pub path: String,
}

use crate::i18n::{available_languages, t, Language};

pub fn apply_seo(_content: &SeoContent) {
    #[cfg(target_arch = "wasm32")]
    {
        apply_seo_web(_content);
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_seo_web(content: &SeoContent) {
    let document = if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        doc
    } else {
        return;
    };

    document.set_title(&content.title);

    if let Some(html) = document.document_element() {
        let _ = html.set_attribute("lang", &content.locale);
    }

    set_named_meta(&document, "description", &content.description);
    set_named_meta(&document, "robots", robots_for_path(&content.path));
    set_property_meta(&document, "og:title", &content.title);
    set_property_meta(&document, "og:description", &content.description);
    set_property_meta(&document, "og:site_name", "AgonTrade");
    set_property_meta(&document, "og:type", "website");
    set_property_meta(&document, "og:locale", &crate::i18n::og_locale(&content.locale));
    set_named_meta(&document, "twitter:card", "summary_large_image");
    set_named_meta(&document, "twitter:title", &content.title);
    set_named_meta(&document, "twitter:description", &content.description);

    if let Some((canonical, origin)) = canonical_url(&document, &content.path) {
        set_property_meta(&document, "og:url", &canonical);
        set_canonical_link(&document, &canonical);
        if let Some(image) = &content.image {
            let image_url = absolute_from_origin(&origin, image);
            set_property_meta(&document, "og:image", &image_url);
            set_property_meta(&document, "og:image:alt", &content.title);
            set_named_meta(&document, "twitter:image", &image_url);
            set_named_meta(&document, "twitter:image:alt", &content.title);
        }
        for alt in content.alternates.iter() {
            let alt_href = format!(
                "{}/{}",
                origin.trim_end_matches('/'),
                alt.path.trim_start_matches('/')
            );
            set_alternate_link(&document, &alt.hreflang, &alt_href);
        }
    }
}

/// Inject — or update in place — a `<script type="application/ld+json">` block
/// in `<head>`, keyed by a stable element id.
///
/// Client-side routing never reloads the document, so a page that emits
/// structured data has to overwrite the previous page's block rather than
/// append a second one. Keying on `id` keeps exactly one block per kind alive.
pub fn apply_json_ld(_id: &str, _json: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        apply_json_ld_web(_id, _json);
    }
}

#[cfg(target_arch = "wasm32")]
fn apply_json_ld_web(id: &str, json: &str) {
    let document = match web_sys::window().and_then(|w| w.document()) {
        Some(doc) => doc,
        None => return,
    };

    if let Some(existing) = document.get_element_by_id(id) {
        existing.set_text_content(Some(json));
        return;
    }

    // The prerendered shell already carries one unkeyed JSON-LD block written
    // by the static-site generator. Adopt it rather than appending a second
    // one, so a page never publishes two competing descriptions of itself.
    if let Ok(Some(prerendered)) =
        document.query_selector("script[type=\"application/ld+json\"]:not([id])")
    {
        let _ = prerendered.set_attribute("id", id);
        prerendered.set_text_content(Some(json));
        return;
    }

    if let (Ok(script), Some(head)) = (document.create_element("script"), document.head()) {
        let _ = script.set_attribute("type", "application/ld+json");
        let _ = script.set_attribute("id", id);
        script.set_text_content(Some(json));
        let _ = head.append_child(script.unchecked_ref());
    }
}

/// Build a schema.org `FAQPage` document from already-translated question /
/// answer pairs. Serialized through `serde_json` so answer copy containing
/// quotes or backslashes can never break out of the JSON literal.
pub fn faq_page_json_ld(entries: &[(&str, &str)]) -> String {
    let questions: Vec<serde_json::Value> = entries
        .iter()
        .map(|(question, answer)| {
            serde_json::json!({
                "@type": "Question",
                "name": question,
                "acceptedAnswer": { "@type": "Answer", "text": answer },
            })
        })
        .collect();

    serde_json::json!({
        "@context": "https://schema.org",
        "@type": "FAQPage",
        "mainEntity": questions,
    })
    .to_string()
}

/// Pages that are useful only after authentication should not compete with the
/// public marketing and research pages in search results.
pub fn robots_for_path(path: &str) -> &'static str {
    let private_segments = [
        "dashboard",
        "analytics",
        "agent",
        "vault-9f3c7b",
        "profile",
        "login",
        "register",
        "reset-password",
        "payment",
        "affiliate/earnings",
        "reseller/earnings",
        // Not indexed: AgonTrade is not built for beginners (PRODUCT.md, "Not served").
        "beginner-guide",
    ];
    // Products that are planned but not live (owner, 2026-11-05: no Copy Trading
    // yet; the Business tier is planned). Their pages stay reachable from the
    // navigation but are kept out of search until launch, and `ssg.rs` leaves
    // them out of the sitemap. Remove a segment here when its product launches.
    // "download": the Android app is not launched; the page stays at its URL but is not
    // linked or indexed (owner, 2026-11-26; audit AG-051).
    let unlaunched_segments = ["copy-trading", "business", "download"];
    let clean = path.trim_matches('/');
    let public_path = clean
        .split_once('/')
        .filter(|(first, _)| matches!(*first, "en-us" | "pt-br" | "es"))
        .map(|(_, rest)| rest)
        .unwrap_or(clean);
    if private_segments
        .iter()
        .chain(unlaunched_segments.iter())
        .any(|segment| public_path == *segment || public_path.starts_with(&format!("{segment}/")))
    {
        "noindex, follow"
    } else {
        "index, follow, max-image-preview:large, max-snippet:-1, max-video-preview:-1"
    }
}

#[cfg(target_arch = "wasm32")]
fn absolute_from_origin(origin: &str, value: &str) -> String {
    if value.starts_with("http://") || value.starts_with("https://") {
        value.to_string()
    } else {
        format!(
            "{}/{}",
            origin.trim_end_matches('/'),
            value.trim_start_matches('/')
        )
    }
}

#[cfg(target_arch = "wasm32")]
fn canonical_url(document: &web_sys::Document, path: &str) -> Option<(String, String)> {
    let location = document.location()?;
    let origin = location.origin().ok()?;
    let canonical = format!(
        "{}/{}",
        origin.trim_end_matches('/'),
        path.trim_start_matches('/')
    );
    Some((canonical, origin))
}

#[cfg(target_arch = "wasm32")]
fn set_named_meta(document: &web_sys::Document, name: &str, content: &str) {
    let selector = format!("meta[name=\"{}\"]", name);
    if let Ok(Some(node)) = document.query_selector(&selector) {
        let _ = node.set_attribute("content", content);
        return;
    }

    if let (Ok(meta), Some(head)) = (document.create_element("meta"), document.head()) {
        let _ = meta.set_attribute("name", name);
        let _ = meta.set_attribute("content", content);
        let _ = head.append_child(meta.unchecked_ref());
    }
}

#[cfg(target_arch = "wasm32")]
fn set_property_meta(document: &web_sys::Document, property: &str, content: &str) {
    let selector = format!("meta[property=\"{}\"]", property);
    if let Ok(Some(node)) = document.query_selector(&selector) {
        let _ = node.set_attribute("content", content);
        return;
    }

    if let (Ok(meta), Some(head)) = (document.create_element("meta"), document.head()) {
        let _ = meta.set_attribute("property", property);
        let _ = meta.set_attribute("content", content);
        let _ = head.append_child(meta.unchecked_ref());
    }
}

#[cfg(target_arch = "wasm32")]
fn set_canonical_link(document: &web_sys::Document, href: &str) {
    if let Ok(Some(link)) = document.query_selector("link[rel=\"canonical\"]") {
        let _ = link.set_attribute("href", href);
        return;
    }

    if let (Ok(link), Some(head)) = (document.create_element("link"), document.head()) {
        let _ = link.set_attribute("rel", "canonical");
        let _ = link.set_attribute("href", href);
        let _ = head.append_child(link.unchecked_ref());
    }
}

#[cfg(target_arch = "wasm32")]
fn set_alternate_link(document: &web_sys::Document, hreflang: &str, href: &str) {
    let selector = format!("link[rel=\"alternate\"][hreflang=\"{}\"]", hreflang);
    if let Ok(Some(link)) = document.query_selector(&selector) {
        let _ = link.set_attribute("href", href);
        return;
    }

    if let (Ok(link), Some(head)) = (document.create_element("link"), document.head()) {
        let _ = link.set_attribute("rel", "alternate");
        let _ = link.set_attribute("hreflang", hreflang);
        let _ = link.set_attribute("href", href);
        let _ = head.append_child(link.unchecked_ref());
    }
}
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

pub fn home_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.home.title").to_string(),
        description: t(lang, "meta.home.description").to_string(),
        path: page_path(lang, ""),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales(""),
    }
}

/// Which section a post lives in.
///
/// The library has two audiences and they get two URLs. `Answers` are short,
/// direct, structured pages written to be found and quoted by search and AI
/// answer engines. `Blog` posts are long-form pieces written for people to
/// read start to finish. The kind is derived from the body length (see
/// [`LONG_FORM_WORDS`]) rather than stored, so it needs no database column and
/// a post moves sections by itself when it is rewritten at length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostKind {
    Answers,
    Blog,
}

impl PostKind {
    /// URL segment: `/en-us/answers/<slug>` or `/en-us/blog/<slug>`.
    pub fn seg(self) -> &'static str {
        match self {
            PostKind::Answers => "answers",
            PostKind::Blog => "blog",
        }
    }
}

pub fn blog_seo(lang: Language, kind: PostKind) -> SeoContent {
    let (title, description) = match kind {
        PostKind::Blog => ("meta.blog.title", "meta.blog.description"),
        PostKind::Answers => ("meta.answers.title", "meta.answers.description"),
    };
    SeoContent {
        title: t(lang, title).to_string(),
        description: t(lang, description).to_string(),
        path: page_path(lang, kind.seg()),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales(kind.seg()),
    }
}

/// Search and social metadata for an individual research article.  Keeping this
/// separate from the blog index is important: article URLs need their own
/// canonical URL, title, and description to be useful search results.
pub fn blog_post_seo(
    _lang: Language,
    kind: PostKind,
    slug: &str,
    title: &str,
    excerpt: &str,
    image: Option<&str>,
) -> SeoContent {
    let english_path = page_path(Language::EnUs, &format!("{}/{slug}", kind.seg()));
    SeoContent {
        title: format!("{title} | AgonTrade Research"),
        description: excerpt.to_string(),
        path: english_path.clone(),
        image: Some(image.unwrap_or("/images/TradingUpscaled.jpeg").to_string()),
        locale: Language::EnUs.hreflang().to_string(),
        // Articles are currently English-only. Do not advertise pt-BR or
        // Spanish alternates until translated article bodies exist.
        alternates: vec![
            SeoAlternateLocale {
                hreflang: Language::EnUs.hreflang().to_string(),
                path: english_path.clone(),
            },
            SeoAlternateLocale {
                hreflang: "x-default".to_string(),
                path: english_path,
            },
        ],
    }
}

pub fn news_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.news.title").to_string(),
        description: t(lang, "meta.news.description").to_string(),
        path: page_path(lang, "news"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("news"),
    }
}

pub fn dashboard_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.dashboard.title").to_string(),
        description: t(lang, "meta.dashboard.description").to_string(),
        path: page_path(lang, "dashboard"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("dashboard"),
    }
}

pub fn portfolio_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.portfolio.title").to_string(),
        description: t(lang, "meta.portfolio.description").to_string(),
        path: page_path(lang, "portfolio"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("portfolio"),
    }
}

pub fn analytics_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.analytics.title").to_string(),
        description: t(lang, "meta.analytics.description").to_string(),
        path: page_path(lang, "analytics"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("analytics"),
    }
}

pub fn register_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.register.title").to_string(),
        description: t(lang, "meta.register.description").to_string(),
        path: page_path(lang, "register"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("register"),
    }
}

pub fn login_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.login.title").to_string(),
        description: t(lang, "meta.login.description").to_string(),
        path: page_path(lang, "login"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("login"),
    }
}

pub fn reset_password_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.reset_password.title").to_string(),
        description: t(lang, "meta.reset_password.description").to_string(),
        path: page_path(lang, "reset-password"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("reset-password"),
    }
}

pub fn broker_api_guide_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.broker_api_guide.title").to_string(),
        description: t(lang, "meta.broker_api_guide.description").to_string(),
        path: page_path(lang, "broker-api-guide"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("broker-api-guide"),
    }
}

pub fn pricing_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.pricing.title").to_string(),
        description: t(lang, "meta.pricing.description").to_string(),
        path: page_path(lang, "pricing"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("pricing"),
    }
}

pub fn support_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.support.title").to_string(),
        description: t(lang, "meta.support.description").to_string(),
        path: page_path(lang, "support"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("support"),
    }
}

pub fn beginner_guide_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.beginner_guide.title").to_string(),
        description: t(lang, "meta.beginner_guide.description").to_string(),
        path: page_path(lang, "beginner-guide"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("beginner-guide"),
    }
}

pub fn download_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.download.title").to_string(),
        description: t(lang, "meta.download.description").to_string(),
        path: page_path(lang, "download"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("download"),
    }
}

pub fn trading_presets_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.trading_presets.title").to_string(),
        description: t(lang, "meta.trading_presets.description").to_string(),
        path: page_path(lang, "trading-presets"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("trading-presets"),
    }
}

pub fn copy_trading_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.copy_trading.title").to_string(),
        description: t(lang, "meta.copy_trading.description").to_string(),
        path: page_path(lang, "copy-trading"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("copy-trading"),
    }
}

// --- Programmatic landing pages ------------------------------------------------------------
//
// Titles and descriptions are built from the typed inventory in
// `pages::seo_landing`, never from the URL slug. The slug is a coin *name*
// (`xrp`, `bnb`), and title-casing it produced "Trade Xrp on Binance" and
// "Trade Bnb on Kraken" in the title, description and JSON-LD of 72 live pages.
// The ticker is the search term, so it leads; it now comes from `Asset::symbol`.

// `pages::seo_landing` is excluded from mobile builds, so everything that
// names its types has to carry the same gate. These four builders are only
// ever called from the static-site generator, which never targets a phone.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::pages::seo_landing::{Asset, Competitor, Venue};

/// Meta copy for the landing families. Body copy lives in `pages::seo_landing`;
/// this table holds only what goes in `<title>`/`<meta description>`, which are
/// length-constrained and worth writing separately from on-page prose.
fn landing_meta(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "asset.title" => "Trade {symbol} — Automated {asset} Trading Bots | AgonTrade",
            "asset.desc" => "Build, backtest and automate a {symbol} ({asset}) strategy on your own exchange account. Walk-forward validation free on every plan. Your keys, your custody.",
            "venue.title" => "Trade on {venue} — Automated Trading Bots | AgonTrade",
            "venue.desc" => "Connect {venue} with a trade-only API key and run backtested, paper-tested strategies. Credentials, supported markets and order-sizing rules explained.",
            "cross.title" => "Trade {symbol} on {venue} — Automated Strategies | AgonTrade",
            "cross.desc" => "Automate {pair} on your {venue} account. Backtest it, validate it out-of-sample, paper trade it, then decide. Funds stay on {venue}.",
            "hub.title" => "Crypto Markets & Exchanges We Automate | AgonTrade",
            "hub.desc" => "Every asset and exchange AgonTrade connects to, with the credentials, market types and order-sizing rules that apply to each.",
            _ => "",
        },
        Language::PtBr => match key {
            "asset.title" => "Operar {symbol} — Robôs Automatizados de {asset} | AgonTrade",
            "asset.desc" => "Crie, faça backtest e automatize uma estratégia de {symbol} ({asset}) na sua própria conta de corretora. Validação walk-forward gratuita em todos os planos. Suas chaves, sua custódia.",
            "venue.title" => "Operar na {venue} — Robôs de Trading Automatizados | AgonTrade",
            "venue.desc" => "Conecte a {venue} com uma chave de API somente para negociação e rode estratégias testadas em backtest e modo simulado. Credenciais, mercados suportados e regras de tamanho de ordem explicados.",
            "cross.title" => "Operar {symbol} na {venue} — Estratégias Automatizadas | AgonTrade",
            "cross.desc" => "Automatize {pair} na sua conta {venue}. Faça o backtest, valide fora da amostra, teste em modo simulado e então decida. Os fundos ficam na {venue}.",
            "hub.title" => "Mercados e Corretoras que Automatizamos | AgonTrade",
            "hub.desc" => "Todos os ativos e corretoras aos quais a AgonTrade se conecta, com as credenciais, tipos de mercado e regras de tamanho de ordem de cada um.",
            _ => "",
        },
        Language::Es => match key {
            "asset.title" => "Operar {symbol} — Bots Automatizados de {asset} | AgonTrade",
            "asset.desc" => "Crea, haz backtest y automatiza una estrategia de {symbol} ({asset}) en tu propia cuenta de exchange. Validación walk-forward gratis en todos los planes. Tus claves, tu custodia.",
            "venue.title" => "Operar en {venue} — Bots de Trading Automatizados | AgonTrade",
            "venue.desc" => "Conecta {venue} con una clave de API solo para operar y ejecuta estrategias probadas en backtest y modo simulado. Credenciales, mercados soportados y reglas de tamaño de orden explicados.",
            "cross.title" => "Operar {symbol} en {venue} — Estrategias Automatizadas | AgonTrade",
            "cross.desc" => "Automatiza {pair} en tu cuenta de {venue}. Haz el backtest, valídala fuera de muestra, pruébala en simulado y luego decide. Los fondos se quedan en {venue}.",
            "hub.title" => "Mercados y Exchanges que Automatizamos | AgonTrade",
            "hub.desc" => "Todos los activos y exchanges a los que AgonTrade se conecta, con las credenciales, tipos de mercado y reglas de tamaño de orden de cada uno.",
            _ => "",
        },
    }
}

fn meta_fill(template: &str, subs: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (token, value) in subs {
        out = out.replace(token, value);
    }
    out
}

pub fn trade_hub_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: landing_meta(lang, "hub.title").to_string(),
        description: landing_meta(lang, "hub.desc").to_string(),
        path: page_path(lang, "trade"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("trade"),
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn trade_asset_seo(lang: Language, asset: &Asset) -> SeoContent {
    let subs = [("{symbol}", asset.symbol), ("{asset}", asset.name)];
    let slug = format!("trade/{}", asset.slug);
    SeoContent {
        title: meta_fill(landing_meta(lang, "asset.title"), &subs),
        description: meta_fill(landing_meta(lang, "asset.desc"), &subs),
        path: page_path(lang, &slug),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales(&slug),
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn trade_venue_seo(lang: Language, venue: &Venue) -> SeoContent {
    let subs = [("{venue}", venue.name)];
    let slug = format!("trade-on/{}", venue.slug);
    SeoContent {
        title: meta_fill(landing_meta(lang, "venue.title"), &subs),
        description: meta_fill(landing_meta(lang, "venue.desc"), &subs),
        path: page_path(lang, &slug),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales(&slug),
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn trade_seo(lang: Language, asset: &Asset, venue: &Venue) -> SeoContent {
    let pair = format!("{}/{}", asset.symbol, venue.quote);
    let subs = [
        ("{symbol}", asset.symbol),
        ("{asset}", asset.name),
        ("{venue}", venue.name),
        ("{pair}", pair.as_str()),
    ];
    let slug = format!("trade/{}/{}", asset.slug, venue.slug);
    SeoContent {
        title: meta_fill(landing_meta(lang, "cross.title"), &subs),
        description: meta_fill(landing_meta(lang, "cross.desc"), &subs),
        path: page_path(lang, &slug),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales(&slug),
    }
}

/// Comparison pages are English-only: they are an argument rather than a data
/// table, and a machine-translated argument reads worse than no page. Emitting
/// hreflang alternates for locales we do not write would advertise three URLs
/// carrying the same English body — duplicate content, not coverage. Canonical
/// therefore always points at the en-us copy whatever locale is being rendered.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn comparison_seo(_lang: Language, competitor: &Competitor) -> SeoContent {
    let name = competitor.name;
    let slug = format!("compare/{}", competitor.slug);
    SeoContent {
        title: format!("AgonTrade vs {name}: An Honest Comparison (2026)"),
        description: format!("How AgonTrade and {name} really differ on validation, custody, exchange coverage and price — including where {name} is the better choice."),
        path: page_path(Language::EnUs, &slug),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: Language::EnUs.hreflang().to_string(),
        alternates: english_only_alternates(&slug),
    }
}

pub fn compare_hub_seo(_lang: Language) -> SeoContent {
    SeoContent {
        title: "AgonTrade vs Cryptohopper, 3Commas, Bitsgap & More".to_string(),
        description: "Honest side-by-side comparisons with the crypto trading platforms people evaluate alongside us — each one leading with what the other does better.".to_string(),
        path: page_path(Language::EnUs, "compare"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: Language::EnUs.hreflang().to_string(),
        alternates: english_only_alternates("compare"),
    }
}

/// hreflang set for pages that exist in English only.
fn english_only_alternates(slug: &str) -> Vec<SeoAlternateLocale> {
    let clean_slug = slug.trim_matches('/');
    vec![
        SeoAlternateLocale {
            hreflang: Language::EnUs.hreflang().to_string(),
            path: page_path(Language::EnUs, clean_slug),
        },
        SeoAlternateLocale {
            hreflang: "x-default".to_string(),
            path: page_path(Language::EnUs, clean_slug),
        },
    ]
}

pub fn backtest_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.backtest.title").to_string(),
        description: t(lang, "meta.backtest.description").to_string(),
        path: page_path(lang, "backtest"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("backtest"),
    }
}

pub fn bot_json_guide_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.bot_json_guide.title").to_string(),
        description: t(lang, "meta.bot_json_guide.description").to_string(),
        path: page_path(lang, "bot-json-guide"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("bot-json-guide"),
    }
}

pub fn agent_chat_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.agent_chat.title").to_string(),
        description: t(lang, "meta.agent_chat.description").to_string(),
        path: page_path(lang, "agent"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("agent"),
    }
}

pub fn console_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.console.title").to_string(),
        description: t(lang, "meta.console.description").to_string(),
        // Keep the vault route out of canonical/alternate tags to reduce passive discovery.
        path: page_path(lang, "dashboard"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("dashboard"),
    }
}

pub fn freebies_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.freebies.title").to_string(),
        description: t(lang, "meta.freebies.description").to_string(),
        path: page_path(lang, "freebies"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("freebies"),
    }
}

/// The free online tools. Each is its own indexable page: they answer four
/// different questions, and a single `/tools` entry would compete with none of
/// the searches the individual tools actually win.
pub fn tools_seo(lang: Language) -> SeoContent {
    tool_page_seo(lang, "meta.tools.title", "meta.tools.description", "tools")
}

pub fn risk_card_tool_seo(lang: Language) -> SeoContent {
    tool_page_seo(
        lang,
        "meta.tools.risk.title",
        "meta.tools.risk.description",
        "tools/position-size",
    )
}

pub fn journal_tool_seo(lang: Language) -> SeoContent {
    tool_page_seo(
        lang,
        "meta.tools.journal.title",
        "meta.tools.journal.description",
        "tools/trade-journal",
    )
}

pub fn portfolio_tool_seo(lang: Language) -> SeoContent {
    tool_page_seo(
        lang,
        "meta.tools.portfolio.title",
        "meta.tools.portfolio.description",
        "tools/portfolio-backtest",
    )
}

pub fn chart_reader_tool_seo(lang: Language) -> SeoContent {
    tool_page_seo(
        lang,
        "meta.tools.reader.title",
        "meta.tools.reader.description",
        "tools/chart-reader",
    )
}

fn tool_page_seo(
    lang: Language,
    title_key: &'static str,
    description_key: &'static str,
    path: &str,
) -> SeoContent {
    SeoContent {
        title: t(lang, title_key).to_string(),
        description: t(lang, description_key).to_string(),
        path: page_path(lang, path),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales(path),
    }
}

pub fn affiliate_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.affiliate.title").to_string(),
        description: t(lang, "meta.affiliate.description").to_string(),
        path: page_path(lang, "affiliate"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("affiliate"),
    }
}

pub fn profile_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.profile.title").to_string(),
        description: t(lang, "meta.profile.description").to_string(),
        path: page_path(lang, "profile"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("profile"),
    }
}

pub fn business_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.business.title").to_string(),
        description: t(lang, "meta.business.description").to_string(),
        path: page_path(lang, "business"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("business"),
    }
}

pub fn business_request_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.business.request.title").to_string(),
        description: t(lang, "meta.business.request.description").to_string(),
        path: page_path(lang, "business/request"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("business/request"),
    }
}

pub fn privacy_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.privacy.title").to_string(),
        description: t(lang, "meta.privacy.description").to_string(),
        path: page_path(lang, "privacy"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("privacy"),
    }
}

/// The copyright notice form. Uses the page's own title and subtitle.
pub fn copyright_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: format!("{} | AgonTrade", t(lang, "copyright.title")),
        description: t(lang, "copyright.subtitle").to_string(),
        path: page_path(lang, "copyright"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("copyright"),
    }
}

pub fn terms_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.terms.title").to_string(),
        description: t(lang, "meta.terms.description").to_string(),
        path: page_path(lang, "terms"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("terms"),
    }
}

fn page_path(lang: Language, slug: &str) -> String {
    if slug.is_empty() {
        format!("/{}/", lang.as_path())
    } else {
        format!("/{}/{}/", lang.as_path(), slug.trim_matches('/'))
    }
}

pub(crate) fn alternate_locales(slug: &str) -> Vec<SeoAlternateLocale> {
    let clean_slug = slug.trim_matches('/');
    let mut alternates: Vec<SeoAlternateLocale> = available_languages()
        .iter()
        .map(|lang| SeoAlternateLocale {
            hreflang: lang.hreflang().to_string(),
            path: page_path(*lang, clean_slug),
        })
        .collect();

    if let Some(default_lang) = available_languages().first() {
        alternates.push(SeoAlternateLocale {
            hreflang: "x-default".to_string(),
            path: page_path(*default_lang, clean_slug),
        });
    }

    alternates
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_app_pages_are_noindex() {
        for path in [
            "/dashboard",
            "/en-us/dashboard/",
            "/pt-br/login/",
            "/es/register/success/",
            "/en-us/affiliate/earnings/",
        ] {
            assert_eq!(robots_for_path(path), "noindex, follow", "{path}");
        }
    }

    #[test]
    fn unlaunched_product_pages_are_noindex() {
        for path in [
            "/en-us/copy-trading/",
            "/pt-br/copy-trading/",
            "/es/business/",
            "/en-us/business/request/",
            "/en-us/download/",
            "/es/download/",
            "/download/",
        ] {
            assert_eq!(robots_for_path(path), "noindex, follow", "{path}");
        }
        // A prefix match must not catch unrelated pages.
        assert!(robots_for_path("/en-us/trading-presets/").starts_with("index, follow"));
    }

    #[test]
    fn public_content_allows_rich_search_previews() {
        for path in ["/en-us/", "/en-us/blog/", "/pt-br/pricing/"] {
            assert!(robots_for_path(path).starts_with("index, follow"), "{path}");
        }
    }

    #[test]
    fn english_articles_do_not_claim_unavailable_translations() {
        let seo = blog_post_seo(Language::PtBr, PostKind::Blog, "test-post", "Test", "Excerpt", None);
        assert_eq!(seo.path, "/en-us/blog/test-post/");
        assert_eq!(seo.alternates.len(), 2);
        assert!(seo
            .alternates
            .iter()
            .all(|alt| alt.hreflang == "en-US" || alt.hreflang == "x-default"));
    }
}
