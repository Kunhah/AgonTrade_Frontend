// White-label branding (frontend side).
//
// The app boots, finds an active tenant (URL ?tenant=<uuid> takes
// priority over the localStorage cache), and fetches
// `/api/public/branding/{org_id}` once. The result is held in a
// signal that the nav and a global `<style>` tag read from.
//
// Per-tenant CSS variable overrides are emitted as a single `<style>`
// block at the root of the app, so unbranded deployments cost zero
// CSS bytes and branded ones get a self-contained patch that the
// browser applies at parse time.

use serde::{Deserialize, Serialize};

pub const TENANT_QUERY_PARAM: &str = "tenant";
pub const TENANT_STORAGE_KEY: &str = "agon_tenant_org";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Branding {
    pub org_id: Option<String>,
    pub brand_name: Option<String>,
    pub accent_color: Option<String>,
    pub secondary_color: Option<String>,
    pub logo_url: Option<String>,
    pub favicon_url: Option<String>,
    pub theme_mode: Option<String>,
}

impl Branding {
    /// True when at least one field would actually change the UI.
    pub fn is_active(&self) -> bool {
        self.brand_name.is_some()
            || self.accent_color.is_some()
            || self.secondary_color.is_some()
            || self.logo_url.is_some()
            || self.favicon_url.is_some()
    }

    /// Returns a `<style>` body that maps the branding fields to the
    /// platform's existing CSS custom properties. Returns `None` when
    /// no color overrides are set — the caller skips rendering the
    /// `<style>` tag entirely in that case.
    pub fn css_override(&self) -> Option<String> {
        let accent = self.accent_color.as_deref();
        let secondary = self.secondary_color.as_deref();
        if accent.is_none() && secondary.is_none() {
            return None;
        }
        let mut css = String::from(":root {\n");
        if let Some(accent) = accent {
            css.push_str(&format!("  --accent-green: {accent};\n"));
            css.push_str(&format!("  --agon-accent: {accent};\n"));
            css.push_str(&format!("  --success-color: {accent};\n"));
            if let Some((r, g, b)) = parse_hex_rgb(accent) {
                css.push_str(&format!(
                    "  --accent-green-glow: rgba({r}, {g}, {b}, 0.22);\n"
                ));
            }
        }
        if let Some(secondary) = secondary {
            css.push_str(&format!("  --accent-green-light: {secondary};\n"));
        }
        css.push_str("}\n");
        Some(css)
    }
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let bytes = hex.strip_prefix('#')?;
    if bytes.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&bytes[0..2], 16).ok()?;
    let g = u8::from_str_radix(&bytes[2..4], 16).ok()?;
    let b = u8::from_str_radix(&bytes[4..6], 16).ok()?;
    Some((r, g, b))
}

// ---- Tenant detection -----------------------------------------------------
//
// Native (SSG / build-time) targets get no-op stubs so this module
// compiles outside wasm. The actual detection only matters in the
// browser where the dashboard renders.

#[cfg(target_arch = "wasm32")]
pub fn active_tenant_org_id() -> Option<String> {
    if let Some(from_query) = read_tenant_from_url() {
        persist_tenant(&from_query);
        return Some(from_query);
    }
    read_tenant_from_storage()
}

#[cfg(target_arch = "wasm32")]
fn read_tenant_from_url() -> Option<String> {
    let window = web_sys::window()?;
    let search = window.location().search().ok()?;
    let trimmed = search.strip_prefix('?').unwrap_or(&search);
    for part in trimmed.split('&') {
        let mut kv = part.splitn(2, '=');
        if kv.next() == Some(TENANT_QUERY_PARAM) {
            let raw = kv.next().unwrap_or("");
            let decoded = js_sys::decode_uri_component(raw)
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_else(|| raw.to_string());
            if !decoded.is_empty() {
                return Some(decoded);
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
fn read_tenant_from_storage() -> Option<String> {
    let storage = web_sys::window()?.local_storage().ok()??;
    storage.get_item(TENANT_STORAGE_KEY).ok().flatten()
}

#[cfg(target_arch = "wasm32")]
fn persist_tenant(org_id: &str) {
    if let Some(window) = web_sys::window() {
        if let Ok(Some(storage)) = window.local_storage() {
            let _ = storage.set_item(TENANT_STORAGE_KEY, org_id);
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub async fn fetch_branding(org_id: &str) -> Result<Branding, String> {
    let url = format!("/api/public/branding/{org_id}");
    crate::utils::http::rest_json::<Branding>("GET", &url, None).await
}

#[cfg(not(target_arch = "wasm32"))]
pub fn active_tenant_org_id() -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn fetch_branding(_org_id: &str) -> Result<Branding, String> {
    Err("branding fetch is only supported in web builds".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_active_only_when_a_field_is_set() {
        assert!(!Branding::default().is_active());
        let mut b = Branding::default();
        b.brand_name = Some("Acme".into());
        assert!(b.is_active());
        let mut b = Branding::default();
        b.accent_color = Some("#112233".into());
        assert!(b.is_active());
    }

    #[test]
    fn css_override_none_when_no_color_set() {
        let mut b = Branding::default();
        b.brand_name = Some("Acme".into());
        assert!(b.css_override().is_none());
    }

    #[test]
    fn css_override_emits_accent_variants_and_glow() {
        let mut b = Branding::default();
        b.accent_color = Some("#3fcf9b".into());
        let css = b.css_override().expect("accent set → some");
        assert!(css.contains("--accent-green: #3fcf9b"));
        assert!(css.contains("--agon-accent: #3fcf9b"));
        assert!(css.contains("--success-color: #3fcf9b"));
        assert!(css.contains("--accent-green-glow: rgba(63, 207, 155, 0.22)"));
    }

    #[test]
    fn css_override_secondary_overrides_light_variant() {
        let mut b = Branding::default();
        b.accent_color = Some("#3fcf9b".into());
        b.secondary_color = Some("#8de3bb".into());
        let css = b.css_override().expect("colors set");
        assert!(css.contains("--accent-green-light: #8de3bb"));
    }

    #[test]
    fn css_override_skips_glow_on_bad_hex() {
        // Defence in depth: a bad-looking hex shouldn't crash CSS
        // generation. The backend validates this format, so this is a
        // belt-and-braces case.
        let mut b = Branding::default();
        b.accent_color = Some("not-a-hex".into());
        let css = b.css_override().expect("string set → some");
        assert!(css.contains("--accent-green: not-a-hex"));
        assert!(!css.contains("rgba("), "glow should be skipped when hex is unparseable");
    }

    #[test]
    fn parse_hex_rgb_round_trips() {
        assert_eq!(parse_hex_rgb("#000000"), Some((0, 0, 0)));
        assert_eq!(parse_hex_rgb("#ffffff"), Some((255, 255, 255)));
        assert_eq!(parse_hex_rgb("#3fcf9b"), Some((63, 207, 155)));
        assert_eq!(parse_hex_rgb("3fcf9b"), None);
        assert_eq!(parse_hex_rgb("#3fcf9"), None);
        assert_eq!(parse_hex_rgb("#zzzzzz"), None);
    }
}
