(() => {
  window.__eqHydrated = false;

  const ensureClientRoot = () => {
    let root = document.getElementById("agon-client-root");
    if (!root) {
      root = document.createElement("div");
      root.id = "agon-client-root";
      root.setAttribute("data-agon-client-root", "");
      const ssrRoot = document.getElementById("main");
      if (ssrRoot && ssrRoot.parentNode) {
        ssrRoot.parentNode.insertBefore(root, ssrRoot.nextSibling);
      } else {
        document.body.appendChild(root);
      }
    }
  };

  const prepareCookieBanner = () => {
    const banner = document.getElementById("agon-cookie-banner");
    if (!banner) return;
    banner.classList.remove("agon-cookie-ready");
    Object.assign(banner.style, {
      inset: "auto",
      left: "max(0.85rem, env(safe-area-inset-left))",
      right: "max(0.85rem, env(safe-area-inset-right))",
      bottom: "max(0.85rem, env(safe-area-inset-bottom))",
      justifyContent: "center",
      alignItems: "flex-end",
      background: "transparent",
      opacity: "0",
      transform: "translate3d(0, 1rem, 0)",
    });
    banner.style.display = "none";
  };

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", () => {
      ensureClientRoot();
      prepareCookieBanner();
    }, { once: true });
  } else {
    ensureClientRoot();
    prepareCookieBanner();
  }

  const ensureNotice = (message) => {
    let el = document.getElementById("boot-init-notice");
    if (!el) {
      el = document.createElement("div");
      el.id = "boot-init-notice";
      el.style.position = "fixed";
      el.style.left = "12px";
      el.style.right = "12px";
      el.style.bottom = "12px";
      el.style.padding = "10px 12px";
      el.style.borderRadius = "8px";
      el.style.border = "1px solid rgba(255,255,255,0.25)";
      el.style.background = "rgba(150, 20, 20, 0.95)";
      el.style.color = "#fff";
      el.style.zIndex = "99999";
      el.style.fontFamily = "system-ui, -apple-system, Segoe UI, sans-serif";
      el.style.fontSize = "13px";
      document.body.appendChild(el);
    }
    el.textContent = message;
  };

  document.addEventListener(
    "submit",
    (evt) => {
      if (!window.__eqHydrated) {
        evt.preventDefault();
        ensureNotice("Application is still loading. Please wait a moment and try again.");
      }
    },
    true
  );

  // Keep locale routing stable before hydration.
  //
  // Production normally redirects un-prefixed paths to `/{lang}/...` at the
  // HTTP layer (see backend/src/lang_redirect.rs), so most users never run
  // this branch. It still matters for:
  //   - Static-only deploys without our axum middleware in front.
  //   - Same-tab client navigations (e.g. an `<a href="/dashboard">` inside
  //     the SPA) that bypass the server.
  //   - The SSG'd `index.html` served as a SPA fallback for un-pre-rendered
  //     paths.
  //
  // We use `history.replaceState` rather than `window.location.replace`
  // because the latter forces a full page reload — that's the "double
  // loading" symptom we're getting rid of. Rewriting the URL silently lets
  // the WASM router pick up the right route on first render with no extra
  // HTTP round trip.
  const SUPPORTED_LANGS = ["en-us", "pt-br", "es"];
  const APP_FIRST_SEGMENTS = [
    "blog",
    "dashboard",
    "analytics",
    "agent",
    "vault-9f3c7b",
    "register",
    "login",
    "reset-password",
    "freebies",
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

  const detectLang = () => {
    const langs = [];
    if (Array.isArray(navigator.languages)) langs.push(...navigator.languages);
    if (navigator.language) langs.push(navigator.language);
    for (const raw of langs) {
      const l = String(raw || "").toLowerCase();
      if (l === "pt-br" || l === "pt" || l === "pt_pt") return "pt-br";
      if (l === "es" || l === "es-es" || l === "es_mx") return "es";
      if (l === "en-us" || l === "en" || l === "en_gb" || l === "en-au") return "en-us";
    }
    return "en-us";
  };

  const computeTargetPath = (pathname) => {
    if (pathname === "/" || pathname === "") {
      return `/${detectLang()}/`;
    }
    const stripped = pathname.replace(/^\/+/, "");
    const firstSegment = stripped.split("/")[0];
    if (SUPPORTED_LANGS.indexOf(firstSegment) !== -1) return null;
    if (APP_FIRST_SEGMENTS.indexOf(firstSegment) !== -1) {
      return `/${detectLang()}${pathname}`;
    }
    return null;
  };

  try {
    const target = computeTargetPath(window.location.pathname || "/");
    if (target && target !== window.location.pathname) {
      const next = `${target}${window.location.search || ""}${window.location.hash || ""}`;
      window.history.replaceState(window.history.state, "", next);
    }
  } catch (e) {
    // Stay on the current URL if anything throws — the WASM router has its
    // own fallbacks via `detect_preferred_language` + the `*Auto` components.
  }
})();
