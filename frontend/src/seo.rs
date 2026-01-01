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

pub fn apply_seo(_content: &SeoContent) {
    #[cfg(target_arch = "wasm32")]
    {
        apply_seo_web(content);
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
    set_property_meta(&document, "og:site_name", "Kairos Trading");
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
