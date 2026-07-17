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

use crate::i18n::{available_languages, Language, t};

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
    set_named_meta(&document, "robots", "index, follow");
    set_property_meta(&document, "og:title", &content.title);
    set_property_meta(&document, "og:description", &content.description);
    set_property_meta(&document, "og:site_name", "EpochalQuant Trading");
    set_property_meta(&document, "og:type", "website");
    set_property_meta(&document, "og:locale", &content.locale.replace('-', "_"));
    set_named_meta(&document, "twitter:card", "summary_large_image");
    set_named_meta(&document, "twitter:title", &content.title);
    set_named_meta(&document, "twitter:description", &content.description);

    if let Some(image) = &content.image {
        set_property_meta(&document, "og:image", image);
        set_named_meta(&document, "twitter:image", image);
    }

    if let Some((canonical, origin)) = canonical_url(&document, &content.path) {
        set_property_meta(&document, "og:url", &canonical);
        set_canonical_link(&document, &canonical);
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

pub fn blog_seo(lang: Language) -> SeoContent {
    SeoContent {
        title: t(lang, "meta.blog.title").to_string(),
        description: t(lang, "meta.blog.description").to_string(),
        path: page_path(lang, "blog"),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates: alternate_locales("blog"),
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

fn alternate_locales(slug: &str) -> Vec<SeoAlternateLocale> {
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
