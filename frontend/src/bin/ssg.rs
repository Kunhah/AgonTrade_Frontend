use std::{
    fs,
    path::{Path, PathBuf},
};

use dioxus::prelude::*;
use epochalquant_frontend::{
    app::{
        AppWithHistory, BOOTSTRAP_CSS, CRITICAL_BOOT_CSS, FONT_AWESOME_CSS, LANDING_CSS,
        MOBILE_FIXES_CSS, RESPONSIVE_CSS, STYLE_CSS,
    },
    i18n::{available_languages, t, Language},
    pages::blog::get_blog_posts,
    seo::{
        affiliate_seo, analytics_seo, blog_seo, console_seo, dashboard_seo, home_seo, login_seo,
        profile_seo, register_seo, reset_password_seo, SeoContent,
    },
};
use serde_json::json;

const SITE_NAME: &str = "EpochalQuant Trading";
const OG_IMAGE: &str = "/images/TradingUpscaled.jpeg";
const DEFAULT_SITE_URL: &str = "https://epochalquant.trading";
const FRONTEND_ASSET_VERSION: &str = "2026-04-22-router-hydration-buttons-v2";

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
    let critical_boot_css = CRITICAL_BOOT_CSS;
    let bootstrap_css = BOOTSTRAP_CSS;
    let font_awesome_css = FONT_AWESOME_CSS;
    let style_css = STYLE_CSS;
    let responsive_css = RESPONSIVE_CSS;
    let landing_css = LANDING_CSS;
    let mobile_fixes_css = MOBILE_FIXES_CSS;

    use std::fmt::Write;

    let mut doc = String::new();
    let _ = writeln!(&mut doc, "<!doctype html>");
    let _ = writeln!(&mut doc, "<html lang=\"{}\">", lang.hreflang());
    let _ = writeln!(&mut doc, "<head>");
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
    let _ = writeln!(&mut doc, "    <script type=\"application/ld+json\">");
    let _ = writeln!(&mut doc, "{}", schema_block);
    let _ = writeln!(&mut doc, "    </script>");
    let _ = writeln!(&mut doc, "    <style>{}</style>", critical_boot_css);
    let _ = writeln!(&mut doc, "    <style>{}</style>", bootstrap_css);
    let _ = writeln!(&mut doc, "    <style>{}</style>", font_awesome_css);
    let _ = writeln!(&mut doc, "    <style>{}</style>", style_css);
    let _ = writeln!(&mut doc, "    <style>{}</style>", responsive_css);
    let _ = writeln!(&mut doc, "    <style>{}</style>", landing_css);
    let _ = writeln!(&mut doc, "    <style>{}</style>", mobile_fixes_css);
    let _ = writeln!(&mut doc, "</head>");
    let _ = writeln!(&mut doc, "<body>");
    let _ = writeln!(&mut doc, "    <noscript>This application requires JavaScript to run.</noscript>");
    let _ = writeln!(&mut doc, "    <div id=\"main\" data-eq-ssr-root>{}</div>", body);
    let _ = writeln!(&mut doc, "    <div id=\"eq-client-root\" data-eq-client-root></div>");
    let _ = writeln!(
        &mut doc,
        "    <script src=\"/static/bootstrap_pre.js?v={}\"></script>",
        FRONTEND_ASSET_VERSION
    );
    let _ = writeln!(
        &mut doc,
        "    <script type=\"module\" src=\"/static/bootstrap.js?v={}\"></script>",
        FRONTEND_ASSET_VERSION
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
    // Inline language-detection redirect runs before <body> is parsed, so the
    // browser never paints a wrong-language SSR or fires entrance animations
    // on a page that's about to be replaced.
    let _ = writeln!(&mut doc, "    <script>");
    let _ = writeln!(&mut doc, "      (function() {{");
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
    let _ = writeln!(&mut doc, "        window.location.replace(target);");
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
    let _ = writeln!(&mut doc, "    <noscript>");
    let _ = writeln!(&mut doc, "      <div class=\"eq-redirect\">");
    let _ = writeln!(&mut doc, "        <p>Choose a language: <a href=\"/en-us/\">English</a> &middot; <a href=\"/pt-br/\">Portugu&ecirc;s</a> &middot; <a href=\"/es/\">Espa&ntilde;ol</a></p>");
    let _ = writeln!(&mut doc, "      </div>");
    let _ = writeln!(&mut doc, "    </noscript>");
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
