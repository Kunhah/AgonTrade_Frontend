(() => {
  window.__eqHydrated = false;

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
  if (window.location.pathname === "/") {
    const langs = [];
    if (Array.isArray(navigator.languages)) langs.push(...navigator.languages);
    if (navigator.language) langs.push(navigator.language);
    let target = "/en-us";
    for (const raw of langs) {
      const l = String(raw || "").toLowerCase();
      if (l === "pt-br" || l === "pt" || l === "pt_pt") {
        target = "/pt-br";
        break;
      }
      if (l === "es" || l === "es-es" || l === "es_mx") {
        target = "/es";
        break;
      }
      if (l === "en-us" || l === "en" || l === "en_gb" || l === "en-au") {
        target = "/en-us";
        break;
      }
    }
    if (window.location.pathname !== target) {
      window.location.replace(target);
    }
  }
})();
