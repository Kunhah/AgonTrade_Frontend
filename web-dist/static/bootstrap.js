const showBootNotice = (message) => {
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

const hideBootNotice = () => {
  const el = document.getElementById("boot-init-notice");
  if (el) el.remove();
};

const postLog = (level, kind, message) => {
  const text = `[bootstrap:${kind}] ${message}`;
  const line = `[frontend/${level}] ${text}`;
  if (level === "error") console.error(line);
  else console.log(line);
  fetch("/api/log", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      source: "bootstrap",
      level,
      message: `${text} | path=${window.location.pathname} | ua=${navigator.userAgent}`,
    }),
    credentials: "include",
  }).catch(() => {});
};

document.addEventListener(
  "submit",
  (evt) => {
    evt.preventDefault();
    if (!window.__eqHydrated) {
      showBootNotice("Application is still loading. Please wait a moment and try again.");
      postLog("warn", "submit-blocked", "prevented form submit before hydration");
    }
  },
  true
);

window.addEventListener("error", (evt) => {
  const msg = evt && evt.error
    ? (evt.error.stack || evt.error.message || String(evt.error))
    : String((evt && evt.message) || "window error");
  postLog("error", "window-error", msg);
});

window.addEventListener("unhandledrejection", (evt) => {
  const r = evt ? evt.reason : null;
  const msg = r && r.stack ? r.stack : (r && r.message ? r.message : String(r));
  postLog("error", "unhandledrejection", msg);
});

(async () => {
  try {
    const main = document.getElementById("main");
    const ssrHtml = main ? main.innerHTML : "";
    const startedAt = performance.now();
    const jsResp = await fetch("/epochalquant_frontend.js", { cache: "no-store" });
    postLog("info", "asset-js", `status=${jsResp.status} ct=${jsResp.headers.get("content-type") || ""}`);
    const wasmResp = await fetch("/epochalquant_frontend_bg.wasm", { cache: "no-store" });
    postLog(
      "info",
      "asset-wasm",
      `status=${wasmResp.status} ct=${wasmResp.headers.get("content-type") || ""} bytes=${wasmResp.headers.get("content-length") || "n/a"}`
    );
    if (!jsResp.ok || !wasmResp.ok) {
      throw new Error(`asset_probe_failed js=${jsResp.status} wasm=${wasmResp.status}`);
    }
    const mod = await import("/epochalquant_frontend.js");
    const init = mod && (mod.default || mod.init);
    if (typeof init !== "function") {
      throw new Error("frontend module loaded but did not expose init()");
    }
    await init();
    window.__eqHydrated = true;
    hideBootNotice();
    const elapsed = Math.round(performance.now() - startedAt);
    postLog("info", "init-ok", `elapsed_ms=${elapsed} ssr_chars=${ssrHtml.length}`);
  } catch (err) {
    window.__eqHydrated = false;
    showBootNotice("Could not initialize the application. Please refresh. If it continues, check deployment environment variables.");
    postLog("error", "init", err && err.stack ? err.stack : String(err));
  }
})();
