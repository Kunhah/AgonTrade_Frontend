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
const ensureClientRoot = () => {
  let root = document.getElementById("eq-client-root");
  if (!root) {
    root = document.createElement("div");
    root.id = "eq-client-root";
    root.setAttribute("data-eq-client-root", "");
    const ssrRoot = document.getElementById("main");
    if (ssrRoot && ssrRoot.parentNode) {
      ssrRoot.parentNode.insertBefore(root, ssrRoot.nextSibling);
    } else {
      document.body.appendChild(root);
    }
  }
  return root;
};

// The server-rendered page stays interactive-looking while the WASM bundle is
// downloading. A visitor can therefore scroll before the client tree is ready.
// When the client tree appears, CSS hides the SSR tree in the same mutation;
// that removes the content the browser was using to anchor the viewport and can
// snap it back to the top. Keep the last position *before* that mutation and
// restore it across the two layout frames of the SSR -> client handoff.
//
// This is intentionally scoped to the initial tree swap. Normal SPA navigation
// still scrolls to the top in App, and browser back/forward keeps its own
// history restoration semantics.
let lastDocumentScroll = { x: window.scrollX || 0, y: window.scrollY || 0 };
window.addEventListener(
  "scroll",
  () => {
    lastDocumentScroll = { x: window.scrollX || 0, y: window.scrollY || 0 };
  },
  { passive: true }
);

const preserveScrollThroughClientSwap = () => {
  const saved = { ...lastDocumentScroll };
  if (saved.x === 0 && saved.y === 0) return;

  const restore = () => window.scrollTo(saved.x, saved.y);
  // The first call handles an immediately observable layout change. The two
  // animation-frame calls cover stylesheet/layout work and Dioxus's first DOM
  // commit without delaying hydration. The handoff lasts only two frames.
  restore();
  window.requestAnimationFrame(() => {
    restore();
    window.requestAnimationFrame(restore);
  });
};
// Grace period after which boot stops *waiting* on the client tree. Watching continues
// past this point — see below.
const REVEAL_UNBLOCK_MS = 1800;
// Absolute ceiling on how long we keep watching for the client tree. Well past any real
// hydration; only exists so a page that never renders doesn't leak an interval forever.
const REVEAL_WATCH_CEILING_MS = 120000;
// Hard deadline before boot is declared failed. Past REVEAL_UNBLOCK_MS we stop *blocking*
// on the client tree but keep waiting for it; past this we conclude it is never coming.
const BOOT_FAIL_MS = 15000;

// Positive proof that the Dioxus app actually rendered — not merely that something was
// inserted. A bare element (a placeholder, a comment anchor) is not a booted app.
//
// This predicate is the difference between reporting the truth and reporting `init-ok` for
// a dead page: on 2026-07-23 a broken bundle left #eq-client-root empty for the full
// timeout and boot still logged success, which also disarmed both watchdogs below.
const clientTreeReady = () => {
  const root = document.getElementById("eq-client-root");
  if (!root || !root.children.length) return false;
  return (
    root.textContent.trim().length > 0 ||
    !!root.querySelector("canvas,svg,img,input,button,a,table,form")
  );
};

// Distinguishes a boot failure from an arbitrary exception, so the log line can name the
// actual failure mode instead of dumping a stack.
class BootFailure extends Error {
  constructor(reason, detail) {
    super(detail ? `${reason}: ${detail}` : reason);
    this.name = "BootFailure";
    this.reason = reason;
    this.detail = detail || "";
  }
}

const showClientRootWhenReady = () => {
  const clientRoot = ensureClientRoot();
  const ssrRoot = document.getElementById("main");
  const reveal = () => {
    if (!clientTreeReady()) return false;
    clientRoot.removeAttribute("aria-busy");
    if (ssrRoot && ssrRoot !== clientRoot) {
      ssrRoot.setAttribute("aria-hidden", "true");
      ssrRoot.style.display = "none";
      preserveScrollThroughClientSwap();
    }
    return true;
  };
  if (reveal()) return Promise.resolve(true);
  return new Promise((resolve) => {
    // Two separate concerns, previously conflated into one `finish()`:
    //
    //   * settle() — unblocks the boot sequence. Fires after REVEAL_UNBLOCK_MS whether or
    //     not the client tree exists yet, so nothing downstream stalls.
    //   * stop()   — tears down the watchers. Only fires once the SSR snapshot has actually
    //     been hidden (or at the hard ceiling).
    //
    // Tying teardown to the 1.8s timer was the "page loads twice" bug: on a slow device or a
    // heavy route, Dioxus's first paint lands after the timer, the observer was already
    // disconnected, and #main stayed visible *forever* alongside the live tree — two full
    // copies of the page, including two `position: fixed` navbars stacked on top of each
    // other (which is what made the nav text appear to overlap the logo).
    let resolved = false;
    let observer = null;
    let poll = null;
    const settle = (value) => {
      if (resolved) return;
      resolved = true;
      resolve(value);
    };
    const stop = () => {
      if (observer) {
        observer.disconnect();
        observer = null;
      }
      if (poll !== null) {
        clearInterval(poll);
        poll = null;
      }
    };
    const attempt = () => {
      if (!reveal()) return false;
      stop();
      settle(true);
      return true;
    };
    observer = new MutationObserver(attempt);
    observer.observe(clientRoot, { childList: true });
    // Backstop for the observer: covers the (theoretical) case where the client tree is
    // swapped in without a childList mutation the observer is watching.
    poll = setInterval(attempt, 200);
    setTimeout(() => {
      if (!attempt()) settle(false);
    }, REVEAL_UNBLOCK_MS);
    setTimeout(stop, REVEAL_WATCH_CEILING_MS);
  });
};
// The ONLY place `window.__eqHydrated` is ever set to true, and the only place `init-ok` is
// logged. It re-asserts clientTreeReady() first, so a success report is impossible without a
// rendered app — the `elapsed_ms=1801` false positive is unreachable by construction.
//
// The log line carries children= and wasm_booted= specifically so it is falsifiable: an
// operator (or a log query) can tell a real boot from a claimed one without a browser.
const markHydrated = async (startedAt, ssrHtml, path) => {
  if (!clientTreeReady()) {
    throw new BootFailure("hydration-claimed-without-tree", `path=${path}`);
  }
  window.__eqHydrated = true;
  window.__eqBootStage = "hydrated";
  document.documentElement.setAttribute("data-eq-boot", "hydrated");
  hideBootNotice();
  // The SSR tree is only a fallback for a failed boot. Once the client tree has
  // proven itself it is removed, not just hidden: hidden, it still duplicated
  // every id on the page, so in-page links (#pipeline, #bots, #safety) could
  // resolve to the invisible copy and scroll nowhere, and the document carried
  // two h1s.
  if (clientTreeReady()) {
    const ssrRoot = document.querySelector("[data-eq-ssr-root]");
    if (ssrRoot && ssrRoot.id !== "eq-client-root") ssrRoot.remove();
  }
  await initVaultFallback();
  const elapsed = Math.round(performance.now() - startedAt);
  const children = document.getElementById("eq-client-root")?.children.length ?? 0;
  postLog(
    "info",
    "init-ok",
    `elapsed_ms=${elapsed} path=${path} mode=${BOOT_MODE} children=${children} ` +
      `wasm_booted=${!!window.__eqWasmBooted} ssr_chars=${ssrHtml.length}`
  );
  // Hydration is done; allow buffered info-level breadcrumbs to drain. Errors/warnings
  // already flushed in real time via the gate-bypass in postLog().
  releasePostLogGate();
  if (typeof window.requestIdleCallback === "function") {
    window.requestIdleCallback(logFrontendAssetTiming, { timeout: 5000 });
  } else {
    setTimeout(logFrontendAssetTiming, 1500);
  }
};

const BOOTSTRAP_VERSION = "2026-05-12-wasm-mismatch-fix-v1";
// SSG injects `<meta name="eq-asset-version">` with the canonical asset version. Reading it
// here means the dynamic `import()` URL matches the `<link rel="modulepreload">` and
// `<link rel="preload">` URLs the SSG emitted — otherwise the browser fetches each asset
// twice (once for the preload, once for the import, with different query strings).
const ASSET_VERSION =
  document.querySelector('meta[name="eq-asset-version"]')?.getAttribute("content") ||
  BOOTSTRAP_VERSION;
const cacheBust = (path) => {
  const sep = path.includes("?") ? "&" : "?";
  return `${path}${sep}v=${encodeURIComponent(ASSET_VERSION)}`;
};

// `eq-boot-mode=dx` (emitted by the SSG for a `dx build --wasm-split` build) means the dx glue —
// loaded via its own `<script type="module">` — boots the Dioxus app and owns lazy route-chunk
// loading. In that mode bootstrap.js must NOT import the wasm-pack glue (a fixed name that does
// not exist in a split build) or call init(); it still runs the auth guard + the SSR→client-root
// swap below. Default ("wasmpack") preserves the monolith behavior exactly.
const BOOT_MODE =
  document.querySelector('meta[name="eq-boot-mode"]')?.getAttribute("content") || "wasmpack";

// Resource-load failures (a <script>/<link> whose fetch 404s, or a module script whose
// *static dependency* 404s) do not bubble, so they are invisible to a normal error
// listener — capture phase is mandatory here. This is what makes a missing glue/chunk
// detectable at all in dx mode, where bootstrap.js does not own the wasm import and would
// otherwise have no signal whatsoever that the app never started.
window.__eqGlueLoadError = null;
window.__eqBootError = null;
window.addEventListener(
  "error",
  (evt) => {
    const t = evt && evt.target;
    if (t && t !== window && (t.tagName === "SCRIPT" || t.tagName === "LINK")) {
      window.__eqGlueLoadError =
        window.__eqGlueLoadError || `resource-load-failed:${t.src || t.href || t.tagName}`;
    }
  },
  true
);

// Keep watching for the client tree past the point where boot stops blocking on it, up to
// `timeoutMs`. Resolves true as soon as a real tree appears, false at the deadline.
const waitForClientTree = (timeoutMs) => {
  if (clientTreeReady()) return Promise.resolve(true);
  if (timeoutMs <= 0) return Promise.resolve(false);
  return new Promise((resolve) => {
    let done = false;
    let observer = null;
    let poll = null;
    const stop = () => {
      if (observer) { observer.disconnect(); observer = null; }
      if (poll !== null) { clearInterval(poll); poll = null; }
    };
    const settle = (value) => {
      if (done) return;
      done = true;
      stop();
      resolve(value);
    };
    const attempt = () => { if (clientTreeReady()) settle(true); };
    observer = new MutationObserver(attempt);
    observer.observe(ensureClientRoot(), { childList: true, subtree: true });
    poll = setInterval(attempt, 200);
    setTimeout(() => settle(clientTreeReady()), timeoutMs);
  });
};

// Start downloading the WASM bundle immediately. The browser already has it in-flight from
// the SSG preload hints, but kicking off the dynamic `import()` here lets us await the
// resolved module in parallel with the auth route guard (`/api/users/me`, `/api/auth/refresh`)
// instead of after it — those two network round-trips used to sit on the critical path and
// delayed hydration by ~600ms. Errors are captured and re-thrown from the awaiter below.
// In dx mode there is no glue to import here (dx's own module script does it), so this is null.
const frontendModulePromise =
  BOOT_MODE === "dx"
    ? null
    : (() => {
        try {
          return import(cacheBust("/epochalquant_frontend.js")).catch((err) => {
            window.__eqFrontendImportError = err;
            throw err;
          });
        } catch (err) {
          window.__eqFrontendImportError = err;
          return Promise.reject(err);
        }
      })();
const LOGOUT_IN_PROGRESS_STORAGE_KEY = "eq_logout_in_progress";

const currentLangFromPath = () => {
  const m = window.location.pathname.match(/^\/(en-us|pt-br|es)(\/|$)/i);
  return m ? m[1].toLowerCase() : "en-us";
};

const FALLBACK_I18N = {
  "en-us": {
    register_username_required: "Username is required.",
    register_email_required: "Email is required.",
    register_invalid_email: "Please enter a valid email address.",
    register_password_required: "Password is required.",
    register_password_too_short: "Password must have at least 8 characters.",
    register_confirm_password_required: "Please confirm your password.",
    register_password_mismatch: "Passwords do not match.",
    register_legal_required: "You need to accept the terms, privacy policy, and risk acknowledgment.",
    register_success_created: "Account created successfully.",
    register_http500_prefix: "HTTP 500: Registration failed because frontend could not communicate with backend. Reason: ",
    login_missing_credentials: "Missing credentials.",
    login_invalid_credentials: "Invalid credentials.",
    login_confirm_email: "Please confirm your email before logging in.",
    login_verification_required: "Verification code required. Check your email and enter the code.",
    login_invalid_verification_code: "Invalid verification code.",
    login_admin_approval_required: "Admin login requires approval from another admin for this device/IP.",
    login_temporarily_unavailable: "Login is temporarily unavailable. Please try again in a few minutes.",
    login_verification_label: "Verification code",
    login_verification_placeholder: "Enter 6-digit code",
    login_otp_step_title: "Enter verification code",
    login_otp_step_help: "We sent a code to your email. Enter only the 6 digits to continue.",
    login_back_to_credentials: "Use different credentials",
    login_server_config_error: "Login is unavailable due to server configuration. Please contact support.",
    login_http500_prefix: "HTTP 500: Login failed because frontend could not communicate with backend. Reason: ",
  },
  "pt-br": {
    register_username_required: "O nome de usuario e obrigatorio.",
    register_email_required: "O e-mail e obrigatorio.",
    register_invalid_email: "Informe um e-mail valido.",
    register_password_required: "A senha e obrigatoria.",
    register_password_too_short: "A senha deve ter pelo menos 8 caracteres.",
    register_confirm_password_required: "Confirme sua senha.",
    register_password_mismatch: "As senhas nao coincidem.",
    register_legal_required: "Voce precisa aceitar os termos, a politica de privacidade e o aviso de riscos.",
    register_success_created: "Conta criada com sucesso.",
    register_http500_prefix: "HTTP 500: o cadastro falhou porque o frontend nao conseguiu se comunicar com o backend. Motivo: ",
    login_missing_credentials: "Credenciais ausentes.",
    login_invalid_credentials: "Credenciais invalidas.",
    login_confirm_email: "Confirme seu e-mail antes de fazer login.",
    login_verification_required: "Codigo de verificacao necessario. Confira seu e-mail e informe o codigo.",
    login_invalid_verification_code: "Codigo de verificacao invalido.",
    login_admin_approval_required: "Login de admin requer aprovacao de outro admin para este dispositivo/IP.",
    login_temporarily_unavailable: "Login temporariamente indisponivel. Tente novamente em alguns minutos.",
    login_verification_label: "Codigo de verificacao",
    login_verification_placeholder: "Informe o codigo de 6 digitos",
    login_otp_step_title: "Informe o codigo de verificacao",
    login_otp_step_help: "Enviamos um codigo para seu e-mail. Digite somente os 6 digitos para continuar.",
    login_back_to_credentials: "Usar credenciais diferentes",
    login_server_config_error: "Login indisponivel devido a configuracao do servidor. Contate o suporte.",
    login_http500_prefix: "HTTP 500: o login falhou porque o frontend nao conseguiu se comunicar com o backend. Motivo: ",
  },
  es: {
    register_username_required: "El nombre de usuario es obligatorio.",
    register_email_required: "El correo es obligatorio.",
    register_invalid_email: "Ingresa un correo valido.",
    register_password_required: "La contrasena es obligatoria.",
    register_password_too_short: "La contrasena debe tener al menos 8 caracteres.",
    register_confirm_password_required: "Confirma tu contrasena.",
    register_password_mismatch: "Las contrasenas no coinciden.",
    register_legal_required: "Debes aceptar los terminos, la politica de privacidad y el aviso de riesgos.",
    register_success_created: "Cuenta creada con exito.",
    register_http500_prefix: "HTTP 500: el registro fallo porque el frontend no pudo comunicarse con el backend. Motivo: ",
    login_missing_credentials: "Faltan credenciales.",
    login_invalid_credentials: "Credenciales invalidas.",
    login_confirm_email: "Confirma tu correo antes de iniciar sesion.",
    login_verification_required: "Se requiere codigo de verificacion. Revisa tu correo e ingresalo.",
    login_invalid_verification_code: "Codigo de verificacion invalido.",
    login_admin_approval_required: "El acceso de admin requiere aprobacion de otro admin para este dispositivo/IP.",
    login_temporarily_unavailable: "El inicio de sesion no esta disponible temporalmente. Intentalo de nuevo en unos minutos.",
    login_verification_label: "Codigo de verificacion",
    login_verification_placeholder: "Ingresa el codigo de 6 digitos",
    login_otp_step_title: "Ingresa el codigo de verificacion",
    login_otp_step_help: "Enviamos un codigo a tu correo. Ingresa solo los 6 digitos para continuar.",
    login_back_to_credentials: "Usar otras credenciales",
    login_server_config_error: "El inicio de sesion no esta disponible por configuracion del servidor. Contacta soporte.",
    login_http500_prefix: "HTTP 500: el inicio de sesion fallo porque el frontend no pudo comunicarse con el backend. Motivo: ",
  },
};

const tMsg = (key) => {
  const lang = currentLangFromPath();
  return (FALLBACK_I18N[lang] && FALLBACK_I18N[lang][key]) || FALLBACK_I18N["en-us"][key] || key;
};

const logoutGuardActive = () => {
  try {
    if (window.location.search.includes("logout=1")) return true;
    return window.sessionStorage?.getItem(LOGOUT_IN_PROGRESS_STORAGE_KEY) === "1";
  } catch (_) {
    return window.location.search.includes("logout=1");
  }
};

const ensureInlineMessage = (id, level) => {
  let el = document.getElementById(id);
  if (!el) {
    el = document.createElement("div");
    el.id = id;
    el.style.marginTop = "0.6rem";
    el.style.padding = "0.6rem 0.75rem";
    el.style.borderRadius = "8px";
    el.style.fontSize = "0.92rem";
    el.style.lineHeight = "1.35";
    const form = document.getElementById("register-form") || document.getElementById("login-form");
    if (form && form.parentElement) form.parentElement.appendChild(el);
  }
  if (level === "error") {
    el.style.background = "rgba(220,53,69,0.12)";
    el.style.border = "1px solid rgba(220,53,69,0.45)";
    el.style.color = "#ffb3bd";
  } else {
    el.style.background = "rgba(40,167,69,0.12)";
    el.style.border = "1px solid rgba(40,167,69,0.45)";
    el.style.color = "#b7f5c9";
  }
  return el;
};

const showAuthError = (message) => {
  const authEl = document.getElementById("auth-error");
  if (authEl) {
    authEl.textContent = message;
    authEl.classList.remove("hidden");
    return;
  }
  const el = ensureInlineMessage("login-inline-error", "error");
  if (el) el.textContent = message;
};

const hideAuthError = () => {
  const authEl = document.getElementById("auth-error");
  if (authEl) {
    authEl.textContent = "";
    authEl.classList.add("hidden");
  }
  const fallback = document.getElementById("login-inline-error");
  if (fallback) fallback.textContent = "";
};

const showOtpStep = (form) => {
  if (!(form instanceof HTMLFormElement)) return;
  const otpInput = ensureFallbackOtpInput(form);
  if (!otpInput) return;

  form.dataset.eqOtpMode = "1";
  const credentialGroups = [
    form.querySelector('[for="identifier"]')?.closest(".form-group"),
    form.querySelector('[for="password"]')?.closest(".form-group"),
  ].filter(Boolean);
  credentialGroups.forEach((el) => {
    el.style.display = "none";
  });

  const identifierInput = form.querySelector("#identifier");
  const passwordInput = form.querySelector("#password");
  if (identifierInput instanceof HTMLInputElement) identifierInput.readOnly = true;
  if (passwordInput instanceof HTMLInputElement) passwordInput.readOnly = true;

  const otpWrap = otpInput.closest("#otp-fallback-wrap");
  if (otpWrap) {
    otpWrap.style.background = "rgba(255,255,255,0.02)";
    otpWrap.style.padding = "0.75rem";
    otpWrap.style.border = "1px solid rgba(255,255,255,0.1)";
    otpWrap.style.borderRadius = "10px";
    let title = form.querySelector("#otp-step-title");
    if (!title) {
      title = document.createElement("div");
      title.id = "otp-step-title";
      title.style.fontWeight = "600";
      title.style.marginBottom = "0.25rem";
      otpWrap.prepend(title);
    }
    title.textContent = tMsg("login_otp_step_title");
    let help = form.querySelector("#otp-step-help");
    if (!help) {
      help = document.createElement("div");
      help.id = "otp-step-help";
      help.style.fontSize = "0.88rem";
      help.style.opacity = "0.9";
      help.style.marginBottom = "0.5rem";
      otpWrap.insertBefore(help, otpWrap.querySelector("label"));
    }
    help.textContent = tMsg("login_otp_step_help");
  }

  let backBtn = form.querySelector("#otp-back-btn");
  if (!backBtn) {
    backBtn = document.createElement("button");
    backBtn.id = "otp-back-btn";
    backBtn.type = "button";
    backBtn.className = "btn btn-secondary";
    backBtn.style.marginTop = "0.6rem";
    backBtn.style.width = "100%";
    backBtn.addEventListener("click", () => {
      form.dataset.eqOtpMode = "0";
      credentialGroups.forEach((el) => {
        el.style.display = "";
      });
      if (otpWrap) otpWrap.remove();
      if (identifierInput instanceof HTMLInputElement) identifierInput.readOnly = false;
      if (passwordInput instanceof HTMLInputElement) passwordInput.readOnly = false;
      backBtn.remove();
      hideAuthError();
    });
    const submitGroup = form.querySelector('button[type="submit"]')?.closest(".form-group");
    if (submitGroup) submitGroup.appendChild(backBtn);
    else form.appendChild(backBtn);
  }
  backBtn.textContent = tMsg("login_back_to_credentials");
  otpInput.focus();
};

const ensureFallbackOtpInput = (form) => {
  if (!(form instanceof HTMLFormElement)) return null;
  if (window.__eqHydrated) return null;
  const existing = form.querySelector(
    "#otp, #otp-fallback, #verification-code, #otp-email, #otp-totp",
  );
  if (existing) return existing;

  const wrap = document.createElement("div");
  wrap.id = "otp-fallback-wrap";
  wrap.style.marginTop = "0.6rem";
  wrap.style.display = "flex";
  wrap.style.flexDirection = "column";
  wrap.style.gap = "0.35rem";

  const label = document.createElement("label");
  label.setAttribute("for", "otp-fallback");
  label.textContent = tMsg("login_verification_label");
  label.style.fontSize = "0.9rem";

  const input = document.createElement("input");
  input.id = "otp-fallback";
  input.className = "form-input";
  input.type = "text";
  input.autocomplete = "one-time-code";
  input.placeholder = tMsg("login_verification_placeholder");
  input.maxLength = 8;

  wrap.appendChild(label);
  wrap.appendChild(input);
  const submitBtn =
    form.querySelector('button[type="submit"]') || form.querySelector("button");
  if (submitBtn && submitBtn.parentElement) {
    submitBtn.parentElement.insertBefore(wrap, submitBtn);
  } else {
    form.appendChild(wrap);
  }
  return input;
};

const mapLoginError = (status, message) => {
  const normalized = String(message || "").trim();
  const lower = normalized.toLowerCase();
  if (lower.includes("two-factor authentication required") || lower.includes("two factor authentication required")) {
    return { message: tMsg("login_verification_required"), requiresOtp: true };
  }
  if (lower.includes("invalid two-factor authentication code") || lower.includes("invalid two factor authentication code")) {
    return { message: tMsg("login_invalid_verification_code"), requiresOtp: true };
  }
  if (lower.includes("another admin must approve this login")) {
    return { message: tMsg("login_admin_approval_required"), requiresOtp: false };
  }
  if (lower.includes("configuration error")) {
    return { message: tMsg("login_server_config_error"), requiresOtp: false };
  }
  if (lower.includes("confirm your email")) {
    return { message: tMsg("login_confirm_email"), requiresOtp: false };
  }
  if (status === 401 && lower.includes("invalid credentials")) {
    return { message: tMsg("login_invalid_credentials"), requiresOtp: false };
  }
  if (status === 503 || lower.includes("service unavailable") || lower.includes("temporarily unavailable")) {
    return { message: tMsg("login_temporarily_unavailable"), requiresOtp: false };
  }
  return { message: normalized || `HTTP ${status}`, requiresOtp: false };
};

const resolvePostLoginRedirect = async (lang, loginPayload) => {
  const normalizePath = (value) => {
    if (value === "/vault-9f3c7b") return `/${lang}/vault-9f3c7b`;
    if (value === "/dashboard") return `/${lang}/dashboard`;
    return null;
  };
  try {
    const response = await fetch("/api/users/me", {
      method: "GET",
      credentials: "include",
      cache: "no-store",
    });
    if (response.ok) {
      const payload = await parseJsonSafe(response);
      const fallbackPath = normalizePath(payload && payload.post_login_path);
      if (fallbackPath) {
        window.__eqBootstrapUser = payload || null;
        return fallbackPath;
      }
      if (payload && String(payload.username || "").trim()) {
        window.__eqBootstrapUser = payload;
        return `/${lang}/dashboard`;
      }
    }
  } catch (_) {}
  const hintedPath = normalizePath(loginPayload && loginPayload.post_login_path);
  if (hintedPath) {
    postLog("warn", "login-session-missing", "login response had post_login_path but /api/users/me did not confirm a session");
  }
  throw new Error("Login succeeded, but the browser session was not established.");
};

const showRegisterError = (message) => {
  const el = ensureInlineMessage("register-inline-error", "error");
  if (el) el.textContent = message;
};

const showRegisterSuccess = (message) => {
  const el = ensureInlineMessage("register-inline-success", "ok");
  if (el) el.textContent = message;
};

const setRegisterStepFallback = (step) => {
  const identity = document.getElementById("register-step-identity");
  const plan = document.getElementById("register-step-plan");
  if (identity) identity.style.display = step === 1 ? "grid" : "none";
  if (plan) plan.style.display = step === 2 ? "grid" : "none";
};

const validateRegisterIdentityStep = (form) => {
  const username = form.querySelector("#register-username")?.value?.trim() || "";
  const email = form.querySelector("#register-email")?.value?.trim() || "";
  const password = form.querySelector("#register-password")?.value || "";
  const confirm = form.querySelector("#register-confirm-password")?.value || "";

  if (!username) return tMsg("register_username_required");
  if (!email) return tMsg("register_email_required");
  if (!email.includes("@") || !email.includes(".")) return tMsg("register_invalid_email");
  if (!password) return tMsg("register_password_required");
  if (password.length < 8) return tMsg("register_password_too_short");
  if (!confirm) return tMsg("register_confirm_password_required");
  if (password !== confirm) return tMsg("register_password_mismatch");
  return null;
};

const initRegisterStepFallback = () => {
  const form = document.getElementById("register-form");
  if (!(form instanceof HTMLFormElement)) return;
  const next = document.getElementById("register-next-step");
  const back = document.getElementById("register-back-step");
  if (!(next instanceof HTMLElement) || !(back instanceof HTMLElement)) return;

  next.addEventListener("click", () => {
    const validationError = validateRegisterIdentityStep(form);
    if (validationError) {
      showRegisterError(validationError);
      postLog("warn", "register-step1-validation", validationError);
      return;
    }
    showRegisterError("");
    showRegisterSuccess("");
    setRegisterStepFallback(2);
    postLog("info", "register-step1-continue", "advanced to plan step");
  });

  back.addEventListener("click", () => {
    setRegisterStepFallback(1);
    postLog("info", "register-step2-back", "returned to identity step");
  });
};

const parseJsonSafe = async (response) => {
  const text = await response.text();
  if (!text) return {};
  try {
    return JSON.parse(text);
  } catch (_) {
    return { message: text };
  }
};

const fetchWithTimeout = async (url, options = {}, timeoutMs = 12000) => {
  const controller = typeof AbortController !== "undefined" ? new AbortController() : null;
  const timeoutId = controller
    ? window.setTimeout(() => controller.abort("timeout"), timeoutMs)
    : null;
  try {
    return await fetch(url, {
      ...options,
      ...(controller ? { signal: controller.signal } : {}),
    });
  } finally {
    if (timeoutId !== null) {
      window.clearTimeout(timeoutId);
    }
  }
};

const isDashboardRoute = () => /\/(en-us|pt-br|es)\/dashboard\/?$/.test(window.location.pathname);
const isLoginRoute = () => /\/(en-us|pt-br|es)\/login\/?$/.test(window.location.pathname);

const normalizeAuthRoutePath = () => {
  const pathname = window.location.pathname || "/";
  const normalized = pathname.replace(/\/+$/, "");
  if (!normalized || normalized === pathname) return;
  if (!/^\/(en-us|pt-br|es)\/(dashboard|login)$/.test(normalized)) return;
  const next = `${normalized}${window.location.search || ""}${window.location.hash || ""}`;
  window.history.replaceState(window.history.state, "", next);
};

const fetchCurrentUserWithRefresh = async () => {
  const request = () => fetchWithTimeout("/api/users/me", {
    method: "GET",
    credentials: "include",
    cache: "no-store",
  });
  let response;
  try {
    response = await request();
  } catch (_) {
    return null;
  }
  if (response.status === 401 || response.status === 404) {
    try {
      await fetchWithTimeout("/api/auth/refresh", {
        method: "POST",
        credentials: "include",
        cache: "no-store",
      });
      response = await request();
    } catch (_) {
      return null;
    }
  }
  if (!response.ok) return null;
  try {
    return await parseJsonSafe(response);
  } catch (_) {
    return null;
  }
};

const bootstrapAuthRouteGuard = async () => {
  normalizeAuthRoutePath();
  if (!isDashboardRoute() && !isLoginRoute()) return;
  if (logoutGuardActive()) {
    postLog("info", "auth-route-guard-skipped", "logout guard active");
    return;
  }
  const lang = currentLangFromPath();
  const user = await fetchCurrentUserWithRefresh();
  window.__eqBootstrapUser = user || null;
  if (!user || !String(user.username || "").trim()) return;

  if (user.post_login_path === "/vault-9f3c7b") {
    const target = `/${lang}/vault-9f3c7b`;
    if (window.location.pathname !== target) {
      window.location.replace(target);
    }
    return;
  }
};

const candidateApiUrls = (path) => {
  const normalized = path.startsWith("/") ? path : `/${path}`;
  const urls = [normalized];
  if (typeof window !== "undefined" && window.EPOCHALQUANT_API_BASE) {
    const base = String(window.EPOCHALQUANT_API_BASE).replace(/\/+$/, "");
    urls.push(`${base}${normalized}`);
  }
  try {
    const u = new URL(window.location.href);
    if (u.port !== "5000") {
      urls.push(`${u.protocol}//${u.hostname}:5000${normalized}`);
    }
  } catch (_) {}
  return Array.from(new Set(urls));
};

const apiFetchWithFallback = async (method, path, bodyObj) => {
  const urls = candidateApiUrls(path);
  let lastResponse = null;
  let lastError = null;
  for (const url of urls) {
    try {
      const response = await fetch(url, {
        method,
        headers: { "content-type": "application/json" },
        credentials: "include",
        body: JSON.stringify(bodyObj),
      });
      if ([404, 405, 501].includes(response.status)) {
        lastResponse = response;
        continue;
      }
      return response;
    } catch (err) {
      lastError = err;
    }
  }
  if (lastResponse) return lastResponse;
  throw lastError || new Error("All request targets failed");
};

const machineFingerprintLight = () => {
  try {
    const n = navigator || {};
    const parts = [
      n.userAgent || "",
      n.language || "",
      String(n.hardwareConcurrency || 0),
      String(n.maxTouchPoints || 0),
      String(window.devicePixelRatio || 1),
    ];
    return `js:${btoa(unescape(encodeURIComponent(parts.join("|")))).slice(0, 64)}`;
  } catch (_) {
    return "js:unknown-device";
  }
};

// Client-side throttle. /api/log shares a per-IP token bucket with other authenticated
// API calls, so bursts during boot can return 429. We cap outbound posts at ~4/s and
// drop excess "info" entries (errors are preserved). Console output is unthrottled.
//
// The queue is held closed until hydration completes (or an error fires) so that
// info-level breadcrumbs don't sit on the critical request path before LCP — Lighthouse
// previously showed 6–8 `/api/log` POSTs delaying the WASM download by ~600ms. Errors
// and warnings bypass the gate so failed boots are still reported in real time.
const postLogQueue = [];
const postLogMaxQueue = 30;
const postLogIntervalMs = 250;
let postLogTimer = null;
let postLogFlushAllowed = false;
const flushPostLog = () => {
  if (!postLogFlushAllowed) {
    if (postLogTimer) {
      clearInterval(postLogTimer);
      postLogTimer = null;
    }
    return;
  }
  const next = postLogQueue.shift();
  if (!next) {
    if (postLogTimer) {
      clearInterval(postLogTimer);
      postLogTimer = null;
    }
    return;
  }
  fetch("/api/log", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(next),
    credentials: "include",
    keepalive: true,
  }).catch(() => {});
};
const startPostLogTimer = () => {
  if (!postLogFlushAllowed) return;
  if (postLogTimer) return;
  postLogTimer = setInterval(flushPostLog, postLogIntervalMs);
};
const releasePostLogGate = () => {
  if (postLogFlushAllowed) return;
  postLogFlushAllowed = true;
  if (postLogQueue.length > 0) startPostLogTimer();
};
const postLog = (level, kind, message) => {
  const text = `[bootstrap:${kind}] ${message}`;
  const line = `[frontend/${level}] ${text}`;
  if (level === "error") console.error(line);
  else console.log(line);
  const payload = {
    source: "bootstrap",
    level,
    message: `${text} | path=${window.location.pathname} | ua=${navigator.userAgent}`,
  };
  if (postLogQueue.length >= postLogMaxQueue) {
    if (level === "error" || level === "warn") {
      const dropIdx = postLogQueue.findIndex((p) => p.level === "info");
      if (dropIdx >= 0) postLogQueue.splice(dropIdx, 1);
      else return;
    } else {
      return;
    }
  }
  postLogQueue.push(payload);
  // Errors and warnings escape the pre-hydration gate immediately so a boot failure
  // is still reported in real time.
  if (level === "error" || level === "warn") releasePostLogGate();
  if (postLogFlushAllowed) startPostLogTimer();
};

document.addEventListener(
  "submit",
  (evt) => {
    const form = evt.target;
    const formId = form && form.id ? form.id : "<no-id>";
    postLog("info", "submit-seen", `form_id=${formId} hydrated=${!!window.__eqHydrated}`);
    if (!window.__eqHydrated) {
      evt.preventDefault();
      showBootNotice("Application is still loading. Please wait a moment and try again.");
      postLog("warn", "submit-blocked", "prevented form submit before hydration");
    }
  },
  true
);

const runAuthFallback = async (form, id, source) => {
  postLog("warn", "native-submit-fallback", `intercepted form_id=${id} source=${source}`);
  if (id === "register-form") {
    const formInputs = Array.from(form.querySelectorAll("input.form-input"));
    const username =
      form.querySelector("#register-username")?.value?.trim() ||
      formInputs[0]?.value?.trim() ||
      "";
    const email =
      form.querySelector("#register-email")?.value?.trim() ||
      formInputs[1]?.value?.trim() ||
      "";
    const password =
      form.querySelector("#register-password")?.value ||
      formInputs[2]?.value ||
      "";
    const confirm =
      form.querySelector("#register-confirm-password")?.value ||
      formInputs[3]?.value ||
      "";
    const legal = !!form.querySelector('input[type="checkbox"]')?.checked;
    const lang = currentLangFromPath();

    if (!username) return showRegisterError(tMsg("register_username_required"));
    if (!email) return showRegisterError(tMsg("register_email_required"));
    if (!email.includes("@") || !email.includes(".")) return showRegisterError(tMsg("register_invalid_email"));
    if (!password) return showRegisterError(tMsg("register_password_required"));
    if (password.length < 8) return showRegisterError(tMsg("register_password_too_short"));
    if (!confirm) return showRegisterError(tMsg("register_confirm_password_required"));
    if (password !== confirm) return showRegisterError(tMsg("register_password_mismatch"));
    if (!legal) return showRegisterError(tMsg("register_legal_required"));

    try {
      const response = await apiFetchWithFallback("POST", "/api/auth/register", {
        username,
        email,
        password,
        affiliate_address: null,
        terms_accepted: true,
        privacy_accepted: true,
        risk_acknowledged: true,
        consent_language: lang,
      });
      const payload = await parseJsonSafe(response);
      if (!response.ok) {
        return showRegisterError(payload.message || payload.error || `HTTP ${response.status}`);
      }
      const msg = payload.message || tMsg("register_success_created");
      showRegisterSuccess(msg);
      window.location.href = `/${lang}/register/success`;
    } catch (err) {
      showRegisterError(`${tMsg("register_http500_prefix")}${String(err)}`);
    }
    return true;
  }

  if (id === "login-form") {
    const identifier = form.querySelector("#identifier")?.value?.trim() || "";
    const password = form.querySelector("#password")?.value || "";
    const otp =
      form.querySelector("#otp, #otp-fallback, #verification-code, #otp-email")?.value?.trim() ||
      null;
    const totp = form.querySelector("#otp-totp")?.value?.trim() || null;
    const lang = currentLangFromPath();

    if (!identifier || !password) {
      return showAuthError(tMsg("login_missing_credentials"));
    }
    hideAuthError();
    try {
      const response = await apiFetchWithFallback("POST", "/api/auth/login", {
        username: identifier,
        password,
        email_otp_code: otp,
        totp_code: totp,
        machine_fingerprint: machineFingerprintLight(),
      });
      const payload = await parseJsonSafe(response);
      if (!response.ok) {
        const mapped = mapLoginError(
          response.status,
          payload.message || payload.error || `HTTP ${response.status}`
        );
        postLog(
          "warn",
          "login-failed",
          `status=${response.status} requires_otp=${mapped.requiresOtp} reason=${mapped.message}`
        );
        if (mapped.requiresOtp) {
          showOtpStep(form);
        }
        return showAuthError(mapped.message);
      }
      postLog("info", "login-success", "fallback login completed; validating session");
      const target = await resolvePostLoginRedirect(lang, payload);
      postLog("info", "login-session-confirmed", `redirect=${target}`);
      window.location.href = target;
    } catch (err) {
      showAuthError(`${tMsg("login_http500_prefix")}${String(err)}`);
    }
    return true;
  }
  return false;
};

const isVaultRoute = () => /\/(en-us|pt-br|es)\/vault-9f3c7b\/?$/.test(window.location.pathname);

const escapeHtml = (value) =>
  String(value ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");

const setVaultStatus = (id, message, tone = "info") => {
  const el = document.getElementById(id);
  if (!el) return;
  if (!message) {
    el.style.display = "none";
    el.textContent = "";
    return;
  }
  el.style.display = "block";
  el.textContent = message;
  el.style.padding = "0.65rem 0.8rem";
  el.style.borderRadius = "10px";
  el.style.fontSize = "0.92rem";
  if (tone === "error") {
    el.style.background = "rgba(220,53,69,0.12)";
    el.style.border = "1px solid rgba(220,53,69,0.35)";
    el.style.color = "#ffb3bd";
  } else if (tone === "success") {
    el.style.background = "rgba(40,167,69,0.12)";
    el.style.border = "1px solid rgba(40,167,69,0.35)";
    el.style.color = "#b7f5c9";
  } else {
    el.style.background = "rgba(255,255,255,0.04)";
    el.style.border = "1px solid rgba(148,163,184,0.22)";
    el.style.color = "#dbe7ff";
  }
};

const insertHtmlAtCursor = (html) => {
  const selection = window.getSelection ? window.getSelection() : null;
  if (!selection || !selection.rangeCount) return false;
  const range = selection.getRangeAt(0);
  range.deleteContents();
  const template = document.createElement("template");
  template.innerHTML = html;
  const fragment = template.content.cloneNode(true);
  const lastNode = fragment.lastChild;
  range.insertNode(fragment);
  if (lastNode) {
    range.setStartAfter(lastNode);
    range.collapse(true);
    selection.removeAllRanges();
    selection.addRange(range);
  }
  return true;
};

const enrichTextareaAsRichEditor = (textarea, options = {}) => {
  if (!(textarea instanceof HTMLTextAreaElement) || textarea.dataset.richReady === "1") return null;
  textarea.dataset.richReady = "1";

  const wrapper = document.createElement("div");
  wrapper.className = "vault-rich-editor";
  wrapper.style.display = "grid";
  wrapper.style.gap = "0.6rem";

  const toolbar = document.createElement("div");
  toolbar.style.display = "flex";
  toolbar.style.flexWrap = "wrap";
  toolbar.style.gap = "0.45rem";
  toolbar.style.padding = "0.55rem";
  toolbar.style.border = "1px solid var(--border-color)";
  toolbar.style.borderRadius = "12px";
  toolbar.style.background = "rgba(255,255,255,0.03)";

  const editor = document.createElement("div");
  editor.contentEditable = "true";
  editor.className = "vault-rich-editor-surface";
  editor.style.minHeight = options.minHeight || "280px";
  editor.style.padding = "0.9rem 1rem";
  editor.style.border = "1px solid var(--border-color)";
  editor.style.borderRadius = "12px";
  editor.style.background = "rgba(255,255,255,0.02)";
  editor.style.color = "var(--text-light)";
  editor.style.lineHeight = "1.75";
  editor.style.outline = "none";
  editor.style.whiteSpace = "normal";
  editor.innerHTML = textarea.value || "";

  const helper = document.createElement("div");
  helper.style.color = "var(--text-muted)";
  helper.style.fontSize = "0.88rem";
  helper.textContent =
    "Use the toolbar for headings, emphasis, lists, links, quotes, and inline images. Images are stored as HTML inside the article body.";

  const syncEditor = () => {
    textarea.value = editor.innerHTML;
    textarea.dispatchEvent(new Event("input", { bubbles: true }));
    textarea.dispatchEvent(new Event("change", { bubbles: true }));
  };

  const runCommand = (command, value = null) => {
    editor.focus();
    try {
      document.execCommand(command, false, value);
    } catch (_) {}
    syncEditor();
  };

  const wrapSelection = (before, after = "") => {
    editor.focus();
    const selection = window.getSelection ? window.getSelection() : null;
    const selectedText = selection && selection.rangeCount ? selection.toString() : "";
    const safe = escapeHtml(selectedText || options.placeholderText || "Text");
    insertHtmlAtCursor(`${before}${safe}${after}`);
    syncEditor();
  };

  const buttons = [
    { label: "P", title: "Paragraph", action: () => runCommand("formatBlock", "<p>") },
    { label: "H2", title: "Heading 2", action: () => runCommand("formatBlock", "<h2>") },
    { label: "H3", title: "Heading 3", action: () => runCommand("formatBlock", "<h3>") },
    { label: "B", title: "Bold", action: () => runCommand("bold") },
    { label: "I", title: "Italic", action: () => runCommand("italic") },
    { label: "UL", title: "Bullet list", action: () => runCommand("insertUnorderedList") },
    { label: "Quote", title: "Block quote", action: () => runCommand("formatBlock", "<blockquote>") },
    {
      label: "Link",
      title: "Insert link",
      action: () => {
        const url = window.prompt("Link URL");
        if (!url) return;
        runCommand("createLink", url.trim());
      },
    },
    {
      label: "Image",
      title: "Insert image",
      action: () => {
        const url = window.prompt("Image URL");
        if (!url) return;
        const alt = window.prompt("Image alt text", "") || "";
        editor.focus();
        insertHtmlAtCursor(
          `<figure><img src="${escapeHtml(url.trim())}" alt="${escapeHtml(alt)}" style="max-width: 100%; border-radius: 12px;" />${
            alt ? `<figcaption>${escapeHtml(alt)}</figcaption>` : ""
          }</figure><p></p>`
        );
        syncEditor();
      },
    },
    {
      label: "Divider",
      title: "Insert divider",
      action: () => {
        editor.focus();
        insertHtmlAtCursor("<hr /><p></p>");
        syncEditor();
      },
    },
    {
      label: "Clear",
      title: "Clear formatting",
      action: () => runCommand("removeFormat"),
    },
  ];

  buttons.forEach((config) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "btn btn-outline-custom";
    button.style.padding = "0.35rem 0.65rem";
    button.style.fontSize = "0.82rem";
    button.textContent = config.label;
    button.title = config.title;
    button.addEventListener("click", config.action);
    toolbar.appendChild(button);
  });

  editor.addEventListener("input", syncEditor);
  editor.addEventListener("blur", syncEditor);
  editor.addEventListener("paste", () => {
    setTimeout(syncEditor, 0);
  });

  textarea.style.display = "none";
  textarea.insertAdjacentElement("beforebegin", wrapper);
  wrapper.appendChild(toolbar);
  wrapper.appendChild(editor);
  wrapper.appendChild(helper);
  return { wrapper, editor, syncEditor };
};

const getCookieValue = (name) => {
  const prefix = `${name}=`;
  const cookies = String(document.cookie || "").split(";");
  for (const part of cookies) {
    const trimmed = part.trim();
    if (trimmed.startsWith(prefix)) {
      return trimmed.slice(prefix.length);
    }
  }
  return "";
};

const COOKIE_CONSENT_KEY = "eq_cookie_consent_v1";
const COOKIE_CONSENT_PROMPT_DELAY_MS = 2400;
let cookieConsentPromptTimer = 0;

const setCookieConsentFallback = (value) => {
  try {
    if (value === "accepted" || value === "rejected") {
      window.localStorage?.setItem(COOKIE_CONSENT_KEY, value);
    } else {
      window.localStorage?.removeItem(COOKIE_CONSENT_KEY);
    }
  } catch (_) {}
  window.__eqAnalyticsConsent = value === "accepted";
  // gtm.js waits for this before fetching anything from Google.
  window.dispatchEvent(new CustomEvent("eq:analytics-consent", { detail: value === "accepted" }));
};

const removeCookieReopenFallback = () => {
  const chip = document.getElementById("eq-cookie-reopen");
  if (chip && chip.parentNode) {
    chip.parentNode.removeChild(chip);
  }
};

const syncCookieConsentFallback = () => {
  if (cookieConsentPromptTimer) {
    clearTimeout(cookieConsentPromptTimer);
    cookieConsentPromptTimer = 0;
  }
  const banner = document.getElementById("eq-cookie-banner");
  let stored = "";
  try {
    stored = window.localStorage?.getItem(COOKIE_CONSENT_KEY) || "";
  } catch (_) {}
  setCookieConsentFallback(stored || null);

  if (stored === "accepted" || stored === "rejected") {
    if (banner) {
      banner.classList.remove("eq-cookie-ready");
      banner.style.display = "none";
    }
    removeCookieReopenFallback();
    return;
  }

  if (banner) {
    banner.classList.remove("eq-cookie-ready");
    Object.assign(banner.style, {
      position: "fixed",
      inset: "auto",
      left: "max(0.85rem, env(safe-area-inset-left))",
      right: "max(0.85rem, env(safe-area-inset-right))",
      bottom: "max(0.85rem, env(safe-area-inset-bottom))",
      zIndex: "1200",
      display: "none",
      justifyContent: "center",
      alignItems: "flex-end",
      pointerEvents: "none",
      background: "transparent",
      opacity: "0",
      transform: "translate3d(0, 1rem, 0)",
      transition: "opacity 360ms ease, transform 360ms ease",
    });
    banner.style.display = "none";
    cookieConsentPromptTimer = setTimeout(() => {
      let latest = "";
      try {
        latest = window.localStorage?.getItem(COOKIE_CONSENT_KEY) || "";
      } catch (_) {}
      if (latest === "accepted" || latest === "rejected") return;
      banner.style.display = "";
      requestAnimationFrame(() => {
        banner.classList.add("eq-cookie-ready");
        banner.style.opacity = "1";
        banner.style.transform = "translate3d(0, 0, 0)";
      });
    }, COOKIE_CONSENT_PROMPT_DELAY_MS);
  }
  removeCookieReopenFallback();
};

// probeFrontendAssets was removed: it re-fetched the JS+WASM bundles with `cache: "no-store"`
// after the dynamic import had already downloaded them, producing a second 1.9MB WASM
// transfer that showed up in Lighthouse's critical chain. The performance entry for the
// real import is available via `performance.getEntriesByName(...)` if we need to log it.
const logFrontendAssetTiming = () => {
  if (typeof performance === "undefined" || !performance.getEntriesByType) return;
  const wasmUrl = cacheBust("/epochalquant_frontend_bg.wasm");
  const jsUrl = cacheBust("/epochalquant_frontend.js");
  const entries = performance.getEntriesByType("resource");
  for (const url of [jsUrl, wasmUrl]) {
    const entry = entries.find((e) => e.name && e.name.endsWith(url));
    if (entry) {
      postLog(
        "info",
        url.includes("wasm") ? "asset-wasm-timing" : "asset-js-timing",
        `duration_ms=${Math.round(entry.duration)} bytes=${entry.encodedBodySize || "n/a"} decoded=${entry.decodedBodySize || "n/a"}`
      );
    }
  }
};

const clearAuthStorageFallback = async () => {
  ["access_token", "refresh_token", "access_token_public", "csrf_token"].forEach((name) => {
    document.cookie = `${name}=; Path=/; Max-Age=0; SameSite=Lax`;
  });
  try {
    window.localStorage?.removeItem("epochalquant_auth_token");
  } catch (_) {}
  window.__eqBootstrapUser = null;
  try {
    const csrfToken = getCookieValue("csrf_token");
    await fetch("/api/auth/logout", {
      method: "POST",
      credentials: "include",
      headers: csrfToken ? { "x-csrf-token": csrfToken } : {},
    });
  } catch (_) {}
};

const vaultErrorDetail = (response, payload) =>
  (payload && typeof payload === "object" && (payload.message || payload.error)) ||
  (typeof payload === "string" && payload) ||
  `HTTP ${response.status}`;

const parseVaultResponse = async (response) => {
  const text = await response.text();
  let payload = null;
  try {
    payload = text ? JSON.parse(text) : null;
  } catch (_) {
    payload = text;
  }
  return payload;
};

const vaultFetchOnce = async (method, path, body) => {
  const init = {
    method,
    credentials: "include",
    headers: {},
  };
  const csrfToken = getCookieValue("csrf_token");
  if (csrfToken) {
    init.headers["x-csrf-token"] = csrfToken;
  }
  // Device binding for admin routes: the backend rejects an admin token when
  // BOTH the request IP and this fingerprint differ from the values captured at
  // login. Must use the same generator as the login request so the values match.
  init.headers["x-machine-fingerprint"] = machineFingerprintLight();
  if (body !== undefined) {
    init.headers["content-type"] = "application/json";
    init.body = JSON.stringify(body);
  }
  const response = await fetch(path, init);
  const payload = await parseVaultResponse(response);
  return { response, payload };
};

const vaultApiFetch = async (method, path, body) => {
  let { response, payload } = await vaultFetchOnce(method, path, body);
  if ((response.status === 401 || response.status === 404) && getCookieValue("refresh_token")) {
    await vaultFetchOnce("POST", "/api/auth/refresh");
    ({ response, payload } = await vaultFetchOnce(method, path, body));
  }
  if (!response.ok) {
    if (response.status === 404 && path.startsWith("/api/vault-9f3c7b/")) {
      throw new Error("Admin access required or session expired.");
    }
    throw new Error(vaultErrorDetail(response, payload));
  }
  return payload;
};

const vaultState = {
  users: [],
  selectedUserId: "",
  userBots: [],
  selectedBotId: "",
  blogPosts: [],
  coupons: [],
  selectedBlogSlug: "",
};

const tierLabelFromValue = (raw) => {
  const value = Number(raw);
  if (value === 3) return "Enterprise";
  if (value === 2) return "Pro";
  if (value === 1) return "Basic";
  return "Free";
};

const getUserFilter = () => document.getElementById("vault-user-filter")?.value || "all";
const getUserQuery = () => (document.getElementById("vault-user-search")?.value || "").trim().toLowerCase();

const filteredUsers = () => {
  const mode = getUserFilter();
  const query = getUserQuery();
  return vaultState.users.filter((user) => {
    if (mode === "active" && !user.is_active) return false;
    if (mode === "disabled" && user.is_active) return false;
    if (mode === "verified" && !user.email_verified) return false;
    if (mode === "unverified" && user.email_verified) return false;
    if (!query) return true;
    return (
      String(user.username || "").toLowerCase().includes(query) ||
      String(user.email || "").toLowerCase().includes(query) ||
      String(user.user_id || "").toLowerCase().includes(query) ||
      tierLabelFromValue(user.tier).toLowerCase().includes(query)
    );
  });
};

const setInputValue = (id, value) => {
  const el = document.getElementById(id);
  if (el) el.value = value == null ? "" : String(value);
};

const setCheckboxValue = (id, checked) => {
  const el = document.getElementById(id);
  if (el) el.checked = !!checked;
};

const selectedUser = () =>
  vaultState.users.find((user) => String(user.user_id) === String(vaultState.selectedUserId)) || null;

const showUserWorkspaceTab = (tab) => {
  const auditPanel = document.getElementById("vault-user-audit-panel");
  const editPanel = document.getElementById("vault-user-edit-panel");
  const auditBtn = document.getElementById("vault-user-tab-audit");
  const editBtn = document.getElementById("vault-user-tab-edit");
  const isAudit = tab === "audit";
  if (auditPanel) auditPanel.style.display = isAudit ? "" : "none";
  if (editPanel) editPanel.style.display = isAudit ? "none" : "";
  if (auditBtn) auditBtn.className = isAudit ? "btn btn-primary-custom" : "btn btn-outline-custom";
  if (editBtn) editBtn.className = isAudit ? "btn btn-outline-custom" : "btn btn-primary-custom";
};

const populateUserEditor = (user) => {
  if (!user) return;
  vaultState.selectedUserId = String(user.user_id || "");
  const name = user.username || user.user_id || "Selected user";
  const email = user.email || user.user_id || "-";
  const label = document.getElementById("vault-selected-user-label");
  if (label) label.textContent = `${name} • ${email}`;
  setInputValue("vault-managed-username", user.username || "");
  setInputValue("vault-managed-email", user.email || "");
  setInputValue("vault-managed-tier", tierLabelFromValue(user.tier).toLowerCase());
  setInputValue("vault-managed-billing-model", user.billing_model || "");
  setInputValue("vault-managed-payment-mode", user.payment_mode || "");
  setInputValue("vault-managed-default-payment-method", user.default_payment_method || "");
  setInputValue("vault-managed-performance-fee-bps", user.performance_fee_bps ?? "");
  setCheckboxValue("vault-managed-active", user.is_active);
  setCheckboxValue("vault-managed-email-verified", user.email_verified);
  setCheckboxValue("vault-managed-two-factor", user.two_factor_enabled);
  setInputValue("vault-managed-roles", JSON.stringify(Array.isArray(user.roles) ? user.roles : []));
  setInputValue("vault-managed-allowed-payment-methods", JSON.stringify(user.allowed_payment_methods ?? ["card", "pix", "crypto", "bank_transfer"]));
  setInputValue("vault-managed-enterprise-config", JSON.stringify(user.enterprise_config ?? null));
  setCheckboxValue("vault-managed-terms-accepted", user.terms_accepted);
  setCheckboxValue("vault-managed-privacy-accepted", user.privacy_accepted);
  setCheckboxValue("vault-managed-risk-acknowledged", user.risk_acknowledged);
  setInputValue("vault-managed-terms-version", user.terms_version || "");
  setInputValue("vault-managed-privacy-version", user.privacy_version || "");
  setInputValue("vault-managed-consent-language", user.consent_language || "");
  setInputValue("vault-managed-consent-ip", user.consent_ip || "");
  setInputValue("vault-managed-consent-user-agent", user.consent_user_agent || "");
  renderUsersFallback();
};

const clearUserEditorFallback = () => {
  vaultState.selectedUserId = "";
  vaultState.selectedBotId = "";
  vaultState.userBots = [];
  const label = document.getElementById("vault-selected-user-label");
  if (label) label.textContent = "No user selected";
  [
    "vault-managed-username",
    "vault-managed-email",
    "vault-managed-tier",
    "vault-managed-billing-model",
    "vault-managed-payment-mode",
    "vault-managed-default-payment-method",
    "vault-managed-performance-fee-bps",
    "vault-managed-roles",
    "vault-managed-allowed-payment-methods",
    "vault-managed-enterprise-config",
    "vault-managed-terms-version",
    "vault-managed-privacy-version",
    "vault-managed-consent-language",
    "vault-managed-consent-ip",
    "vault-managed-consent-user-agent",
  ].forEach((id) => setInputValue(id, ""));
  [
    "vault-managed-active",
    "vault-managed-email-verified",
    "vault-managed-two-factor",
    "vault-managed-terms-accepted",
    "vault-managed-privacy-accepted",
    "vault-managed-risk-acknowledged",
  ].forEach((id) => setCheckboxValue(id, false));
  renderUserBotsFallback();
  renderUsersFallback();
};

const selectedUserBots = () => {
  const query = (document.getElementById("vault-bot-search")?.value || "").trim().toLowerCase();
  const mode = document.getElementById("vault-bot-filter")?.value || "all";
  return vaultState.userBots.filter((bot) => {
    if (mode === "active" && !bot.is_active) return false;
    if (mode === "inactive" && bot.is_active) return false;
    if (!query) return true;
    return (
      String(bot.name || "").toLowerCase().includes(query) ||
      String(bot.symbol || "").toLowerCase().includes(query) ||
      String(bot.broker || "").toLowerCase().includes(query) ||
      String(bot.id || "").toLowerCase().includes(query)
    );
  });
};

const populateBotEditor = (bot) => {
  if (!bot) return;
  vaultState.selectedBotId = String(bot.id || "");
  const botLabel = document.getElementById("vault-selected-bot-label");
  if (botLabel) botLabel.textContent = `${bot.name || "Bot"} • ${bot.symbol || "-"} • ${bot.broker || "-"}`;
  setInputValue("vault-managed-bot-name", bot.name || "");
  setInputValue("vault-managed-bot-quantity", bot.quantity ?? "");
  setInputValue("vault-managed-bot-timeframe", bot.timeframe || "");
  setInputValue("vault-managed-bot-margin-type", bot.margin_type || "");
  setInputValue("vault-managed-bot-leverage", bot.leverage ?? "");
  setInputValue("vault-managed-bot-watchlist", Array.isArray(bot.watchlist) ? bot.watchlist.join(",") : String(bot.watchlist || ""));
  setCheckboxValue("vault-managed-bot-active", bot.is_active);
  setCheckboxValue("vault-managed-bot-simulation-mode", bot.simulation_mode);
  setCheckboxValue("vault-managed-bot-only-best-signal", bot.only_best_signal);
};

const renderUserBotsFallback = () => {
  const listEl = document.getElementById("vault-user-bot-list");
  const countEl = document.getElementById("vault-user-bot-count");
  if (!listEl || !countEl) return;
  const currentUser = selectedUser();
  const bots = selectedUserBots();
  countEl.textContent = currentUser
    ? `${bots.length} of ${vaultState.userBots.length} bots for ${currentUser.username || currentUser.email || currentUser.user_id}`
    : "Select a user to inspect bots";
  if (!currentUser) {
    listEl.innerHTML = '<div style="color: var(--text-muted); padding: 0.85rem; border: 1px dashed var(--border-color); border-radius: 12px;">Select a user first.</div>';
    return;
  }
  if (!bots.length) {
    listEl.innerHTML = '<div style="color: var(--text-muted); padding: 0.85rem; border: 1px dashed var(--border-color); border-radius: 12px;">No bots match the current search/filter for this user.</div>';
    return;
  }
  listEl.innerHTML = bots.map((bot, index) => `
    <div style="display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; background: rgba(255,255,255,0.03); border: 1px solid var(--border-color); border-radius: 12px; padding: 0.8rem;">
      <div>
        <div style="color: var(--text-light); font-weight: 600;">${escapeHtml(bot.name || "Unnamed bot")}</div>
        <div style="color: var(--text-muted); font-size: 0.9rem; margin-top: 0.15rem;">${escapeHtml(bot.symbol || "-")}</div>
        <div style="display: flex; gap: 0.45rem; flex-wrap: wrap; margin-top: 0.45rem;">
          <span class="badge badge-secondary">${escapeHtml(bot.broker || "-")}</span>
          <span class="badge ${bot.is_active ? "badge-success" : "badge-secondary"}">${bot.is_active ? "Active" : "Inactive"}</span>
        </div>
      </div>
      <div style="display: flex; gap: 0.45rem; flex-wrap: wrap;">
        <button type="button" class="btn btn-outline-custom btn-sm" data-bot-open-index="${index}">Edit</button>
        <button type="button" class="btn btn-outline-danger btn-sm" data-bot-delete-id="${escapeHtml(String(bot.id || ""))}">Delete</button>
      </div>
    </div>
  `).join("");
  listEl.querySelectorAll("[data-bot-open-index]").forEach((button) => {
    button.addEventListener("click", async () => {
      const idx = Number(button.getAttribute("data-bot-open-index"));
      const bot = bots[idx];
      if (!bot || !vaultState.selectedUserId) return;
      try {
        populateBotEditor(bot);
        setVaultStatus("vault-user-bot-status", "Loading bot details...", "info");
        const detail = await vaultApiFetch("GET", `/api/vault-9f3c7b/users/${encodeURIComponent(vaultState.selectedUserId)}/bots/${encodeURIComponent(bot.id)}`);
        populateBotEditor(detail || bot);
        setVaultStatus("vault-user-bot-status", "Bot loaded.", "success");
      } catch (err) {
        populateBotEditor(bot);
        setVaultStatus("vault-user-bot-status", String(err), "error");
      }
    });
  });
  listEl.querySelectorAll("[data-bot-delete-id]").forEach((button) => {
    button.addEventListener("click", async () => {
      const botId = button.getAttribute("data-bot-delete-id");
      if (!botId || !vaultState.selectedUserId) return;
      try {
        setVaultStatus("vault-user-bot-status", "Deleting bot...", "info");
        await vaultApiFetch("DELETE", `/api/vault-9f3c7b/users/${encodeURIComponent(vaultState.selectedUserId)}/bots/${encodeURIComponent(botId)}`);
        setVaultStatus("vault-user-bot-status", "Bot deleted.", "success");
        await loadUserBotsFallback();
      } catch (err) {
        setVaultStatus("vault-user-bot-status", String(err), "error");
      }
    });
  });
};

const loadUserBotsFallback = async () => {
  if (!vaultState.selectedUserId) {
    vaultState.userBots = [];
    renderUserBotsFallback();
    return;
  }
  try {
    setVaultStatus("vault-user-bot-status", "Loading bots...", "info");
    const bots = await vaultApiFetch("GET", `/api/vault-9f3c7b/users/${encodeURIComponent(vaultState.selectedUserId)}/bots`);
    vaultState.userBots = Array.isArray(bots) ? bots : [];
    setVaultStatus("vault-user-bot-status", "", "info");
    renderUserBotsFallback();
  } catch (err) {
    setVaultStatus("vault-user-bot-status", String(err), "error");
  }
};

const renderUsersFallback = () => {
  const countEl = document.getElementById("vault-user-count");
  const listEl = document.getElementById("vault-user-list");
  if (!countEl || !listEl) return;
  const filtered = filteredUsers();
  countEl.textContent = `${filtered.length} shown`;
  if (!filtered.length) {
    listEl.innerHTML = '<div style="color: var(--text-muted); padding: 1rem; border-radius: 16px; border: 1px dashed rgba(255,255,255,0.16); background: rgba(255,255,255,0.02);">No users match the current search/filter.</div>';
    return;
  }
  listEl.innerHTML = filtered.map((user, index) => `
    <div
      data-user-card="${index}"
      style="
        cursor: pointer;
        padding: 0.8rem;
        border-radius: 20px;
        border: 1px solid ${String(user.user_id) === String(vaultState.selectedUserId) ? "rgba(45,212,191,0.24)" : "rgba(255,255,255,0.08)"};
        background: ${String(user.user_id) === String(vaultState.selectedUserId)
          ? "linear-gradient(145deg, rgba(12,27,31,0.98), rgba(13,17,26,0.98))"
          : "linear-gradient(145deg, rgba(17,18,20,0.98), rgba(15,16,18,0.98))"};
        box-shadow: ${String(user.user_id) === String(vaultState.selectedUserId)
          ? "0 18px 34px rgba(0,0,0,0.2), inset 3px 0 0 #2dd4bf, inset 0 0 0 1px rgba(45,212,191,0.06)"
          : "0 12px 28px rgba(0,0,0,0.14), inset 3px 0 0 rgba(148,163,184,0.18)"};
      "
    >
      <div style="display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0.8rem; align-items: start;">
        <div style="display: grid; gap: 0.6rem; min-width: 0;">
          <div style="display: flex; justify-content: space-between; align-items: flex-start; gap: 0.7rem; flex-wrap: wrap;">
            <div style="display: grid; gap: 0.18rem; min-width: 0;">
              <div style="display: flex; align-items: center; gap: 0.45rem; flex-wrap: wrap;">
                <div style="color: #f3d7ac; font-weight: 760; font-size: 1rem; line-height: 1.1;">${escapeHtml(user.username || "(no username)")}</div>
                <span style="display: inline-flex; align-items: center; padding: 0.16rem 0.44rem; border-radius: 999px; border: 1px solid rgba(203,213,225,0.16); background: rgba(148,163,184,0.08); color: #e2e8f0; font-size: 0.66rem; font-weight: 700; text-transform: uppercase; letter-spacing: 0.05em;">${escapeHtml(tierLabelFromValue(user.tier))}</span>
              </div>
              <div style="color: rgba(226,232,240,0.7); font-size: 0.83rem; word-break: break-word;">${escapeHtml(user.email || user.user_id || "-")}</div>
            </div>
            <div style="display: flex; gap: 0.35rem; align-items: center; flex-wrap: wrap; justify-content: flex-end;">
              <span style="
                display: inline-flex;
                align-items: center;
                justify-content: center;
                min-height: 24px;
                padding: 0.1rem 0.5rem;
                border-radius: 999px;
                border: 1px solid ${user.is_active ? "rgba(34,197,94,0.28)" : "rgba(239,68,68,0.28)"};
                background: ${user.is_active ? "rgba(34,197,94,0.12)" : "rgba(127,29,29,0.22)"};
                color: ${user.is_active ? "#dcfce7" : "#fee2e2"};
                font-size: 0.68rem;
                font-weight: 700;
              ">${user.is_active ? "Active" : "Disabled"}</span>
              <span style="
                display: inline-flex;
                align-items: center;
                justify-content: center;
                min-height: 24px;
                padding: 0.1rem 0.5rem;
                border-radius: 999px;
                border: 1px solid ${user.email_verified ? "rgba(56,189,248,0.28)" : "rgba(148,163,184,0.18)"};
                background: ${user.email_verified ? "rgba(8,47,73,0.28)" : "rgba(51,65,85,0.18)"};
                color: ${user.email_verified ? "#e0f2fe" : "#cbd5e1"};
                font-size: 0.68rem;
                font-weight: 700;
              ">${user.email_verified ? "Verified" : "Unverified"}</span>
            </div>
          </div>
          <div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 0.45rem;">
            <div style="padding: 0.55rem 0.62rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.03); min-width: 0;">
              <div style="color: rgba(203,213,225,0.52); font-size: 0.63rem; text-transform: uppercase; letter-spacing: 0.08em;">ID</div>
              <div style="color: #f8fafc; font-size: 0.76rem; margin-top: 0.14rem; word-break: break-word;">${escapeHtml(user.user_id || "-")}</div>
            </div>
            <div style="padding: 0.55rem 0.62rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.03);">
              <div style="color: rgba(203,213,225,0.52); font-size: 0.63rem; text-transform: uppercase; letter-spacing: 0.08em;">Created</div>
              <div style="color: #f8fafc; font-size: 0.76rem; margin-top: 0.14rem;">${escapeHtml(user.created_at || "-")}</div>
            </div>
            <div style="padding: 0.55rem 0.62rem; border-radius: 14px; border: 1px solid rgba(255,255,255,0.06); background: rgba(255,255,255,0.03);">
              <div style="color: rgba(203,213,225,0.52); font-size: 0.63rem; text-transform: uppercase; letter-spacing: 0.08em;">Billing</div>
              <div style="color: #f8fafc; font-size: 0.76rem; margin-top: 0.14rem;">${escapeHtml(user.billing_model || "standard")}</div>
            </div>
          </div>
        </div>
        <div style="display: grid; gap: 0.42rem; min-width: 104px;">
          <button type="button" data-user-open="${index}" data-user-tab="audit" style="padding: 0.38rem 0.58rem; border-radius: 999px; border: 1px solid rgba(56,189,248,0.26); background: rgba(8,47,73,0.24); color: #d9f6ff; font-size: 0.72rem; font-weight: 700; width: 100%; letter-spacing: 0.02em;">Audit Log</button>
          <button type="button" data-user-open="${index}" data-user-tab="edit" style="padding: 0.38rem 0.58rem; border-radius: 999px; border: 1px solid rgba(45,212,191,0.24); background: linear-gradient(180deg, rgba(45,212,191,0.22), rgba(15,118,110,0.22)); color: #ddfff8; font-size: 0.72rem; font-weight: 800; width: 100%; letter-spacing: 0.02em;">Edit User</button>
        </div>
      </div>
    </div>
  `).join("");
  listEl.querySelectorAll("[data-user-card]").forEach((card) => {
    card.addEventListener("click", async () => {
      const idx = Number(card.getAttribute("data-user-card"));
      const user = filtered[idx];
      if (!user) return;
      populateUserEditor(user);
      showUserWorkspaceTab("edit");
      vaultState.selectedBotId = "";
      vaultState.userBots = [];
      renderUserBotsFallback();
      setVaultStatus("vault-user-bot-status", "User selected. Click Reload bots to fetch bots.", "info");
    });
  });
  listEl.querySelectorAll("[data-user-open]").forEach((button) => {
    button.addEventListener("click", async (event) => {
      event.stopPropagation();
      const idx = Number(button.getAttribute("data-user-open"));
      const tab = button.getAttribute("data-user-tab") || "edit";
      const user = filtered[idx];
      if (!user) return;
      populateUserEditor(user);
      showUserWorkspaceTab(tab);
      vaultState.selectedBotId = "";
      vaultState.userBots = [];
      renderUserBotsFallback();
      setVaultStatus("vault-user-bot-status", "User selected. Click Reload bots to fetch bots.", "info");
    });
  });
};

const loadUsersFallback = async () => {
  try {
    const users = await vaultApiFetch("GET", "/api/vault-9f3c7b/users?limit=200");
    vaultState.users = Array.isArray(users) ? users : [];
    renderUsersFallback();
    setVaultStatus("vault-user-status", "", "info");
  } catch (err) {
    setVaultStatus("vault-user-status", String(err), "error");
  }
};

const getBlogFilter = () => document.getElementById("vault-blog-filter")?.value || "all";
const getBlogQuery = () => (document.getElementById("vault-blog-search")?.value || "").trim().toLowerCase();

const filteredBlogPosts = () => {
  const mode = getBlogFilter();
  const query = getBlogQuery();
  return vaultState.blogPosts.filter((post) => {
    if (mode === "published" && !post.published) return false;
    if (mode === "drafts" && post.published) return false;
    if (!query) return true;
    return (
      String(post.slug || "").toLowerCase().includes(query) ||
      String(post.title || "").toLowerCase().includes(query) ||
      String(post.excerpt || "").toLowerCase().includes(query) ||
      (Array.isArray(post.tags) && post.tags.some((tag) => String(tag).toLowerCase().includes(query)))
    );
  });
};

const renderBlogPostsFallback = () => {
  const countEl = document.getElementById("vault-blog-count");
  const listEl = document.getElementById("vault-blog-list");
  if (!countEl || !listEl) return;

  const filtered = filteredBlogPosts();
  const published = vaultState.blogPosts.filter((post) => post.published).length;
  countEl.textContent = `${filtered.length} of ${vaultState.blogPosts.length} shown, ${published} published`;

  if (!vaultState.blogPosts.length) {
    listEl.innerHTML = '<p style="color: var(--text-muted); margin: 0;">No blog posts yet.</p>';
    return;
  }
  if (!filtered.length) {
    listEl.innerHTML = '<p style="color: var(--text-muted); margin: 0;">No posts match the current search/filter.</p>';
    return;
  }
  const selected =
    filtered.find((post) => post.slug === vaultState.selectedBlogSlug) || filtered[0];
  vaultState.selectedBlogSlug = selected.slug;

  const titleList = filtered
    .map((post) => `
      <button
        type="button"
        class="vault-blog-select-btn"
        data-blog-select="${escapeHtml(post.slug)}"
        style="text-align: left; border-radius: 14px; padding: 0.85rem 0.95rem; border: 1px solid ${
          post.slug === selected.slug ? "rgba(45,212,191,0.35)" : "var(--border-color)"
        }; background: ${
          post.slug === selected.slug ? "rgba(45,212,191,0.10)" : "rgba(255,255,255,0.015)"
        }; color: inherit;"
      >
        <div style="display: flex; justify-content: space-between; gap: 0.75rem; align-items: center;">
          <span style="color: var(--text-light); font-weight: 600;">${escapeHtml(post.title || post.slug)}</span>
          <span style="color: var(--text-muted); font-size: 0.8rem;">${post.published ? "Published" : "Draft"}</span>
        </div>
        <div style="color: var(--text-muted); font-size: 0.82rem; margin-top: 0.2rem;">${escapeHtml(post.slug)}</div>
      </button>
    `)
    .join("");

  const selectedTags = escapeHtml(Array.isArray(selected.tags) ? selected.tags.join(", ") : "");
  listEl.innerHTML = `
    <div style="display: grid; grid-template-columns: minmax(240px, 0.9fr) minmax(0, 1.5fr); gap: 1rem; align-items: start;">
      <div style="display: grid; gap: 0.55rem;">${titleList}</div>
      <div data-blog-slug="${escapeHtml(selected.slug)}" style="border: 1px solid var(--border-color); border-radius: 14px; padding: 1rem; display: grid; gap: 0.7rem; background: rgba(255,255,255,0.015);">
        <div style="display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; justify-content: space-between;">
          <div>
            <h5 style="color: var(--text-light); margin: 0;">${escapeHtml(selected.title || selected.slug)}</h5>
            <p style="color: var(--text-muted); margin: 0.2rem 0 0;">${escapeHtml(selected.slug)}</p>
          </div>
          <span style="color: var(--text-muted); font-size: 0.85rem;">${selected.published ? "Published" : "Draft"}</span>
        </div>
        <input class="form-control vault-blog-edit-title" type="text" value="${escapeHtml(selected.title)}" />
        <textarea class="form-control vault-blog-edit-excerpt" rows="3">${escapeHtml(selected.excerpt)}</textarea>
        <textarea class="form-control vault-blog-edit-content" rows="8">${escapeHtml(selected.content || "")}</textarea>
        <input class="form-control vault-blog-edit-image" type="text" placeholder="Cover image URL (optional)" value="${escapeHtml(selected.image_url || "")}" />
        <p style="color: var(--text-muted); margin: 0; font-size: 0.9rem;">Cover image URL sets the post card image. To place extra images inside the article body, add markdown like <code>![alt text](https://image-url)</code> in the content field above.</p>
        <input class="form-control vault-blog-edit-tags" type="text" placeholder="Tags (comma separated)" value="${selectedTags}" />
        <div style="display: flex; align-items: center; gap: 0.5rem;">
          <input class="vault-blog-edit-published" type="checkbox" ${selected.published ? "checked" : ""} />
          <span style="color: var(--text-muted);">Published</span>
        </div>
        <div style="display: flex; gap: 0.5rem;">
          <button class="btn btn-outline-custom vault-blog-save-btn" type="button">Save</button>
          <button class="btn btn-outline-danger vault-blog-delete-btn" type="button">Delete</button>
        </div>
      </div>
    </div>
  `;

  listEl.querySelectorAll(".vault-blog-select-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      vaultState.selectedBlogSlug = btn.getAttribute("data-blog-select") || "";
      renderBlogPostsFallback();
    });
  });

  listEl.querySelectorAll(".vault-blog-edit-content").forEach((textarea) => {
    enrichTextareaAsRichEditor(textarea, { minHeight: "340px", placeholderText: "Article body" });
  });

  listEl.querySelectorAll(".vault-blog-save-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const card = btn.closest("[data-blog-slug]");
      if (!card) return;
      const slug = card.getAttribute("data-blog-slug");
      try {
        setVaultStatus("vault-blog-status", "Saving post...", "info");
        const payload = {
          title: card.querySelector(".vault-blog-edit-title")?.value || "",
          excerpt: card.querySelector(".vault-blog-edit-excerpt")?.value || "",
          content: card.querySelector(".vault-blog-edit-content")?.value || "",
          image_url: (card.querySelector(".vault-blog-edit-image")?.value || "").trim() || null,
          tags: (card.querySelector(".vault-blog-edit-tags")?.value || "")
            .split(",")
            .map((tag) => tag.trim())
            .filter(Boolean),
          published: !!card.querySelector(".vault-blog-edit-published")?.checked,
        };
        await vaultApiFetch("PUT", `/api/vault-9f3c7b/blog/posts/${encodeURIComponent(slug)}`, payload);
        setVaultStatus("vault-blog-status", "Post saved.", "success");
        await loadBlogPostsFallback();
      } catch (err) {
        setVaultStatus("vault-blog-status", String(err), "error");
      }
    });
  });

  listEl.querySelectorAll(".vault-blog-delete-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const card = btn.closest("[data-blog-slug]");
      if (!card) return;
      const slug = card.getAttribute("data-blog-slug");
      try {
        setVaultStatus("vault-blog-status", "Deleting post...", "info");
        await vaultApiFetch("DELETE", `/api/vault-9f3c7b/blog/posts/${encodeURIComponent(slug)}`);
        setVaultStatus("vault-blog-status", "Post deleted.", "success");
        await loadBlogPostsFallback();
      } catch (err) {
        setVaultStatus("vault-blog-status", String(err), "error");
      }
    });
  });
};

const loadBlogPostsFallback = async () => {
  try {
    const posts = await vaultApiFetch("GET", "/api/vault-9f3c7b/blog/posts");
    vaultState.blogPosts = Array.isArray(posts) ? posts : [];
    if (!vaultState.blogPosts.some((post) => post.slug === vaultState.selectedBlogSlug)) {
      vaultState.selectedBlogSlug = vaultState.blogPosts[0]?.slug || "";
    }
    renderBlogPostsFallback();
  } catch (err) {
    setVaultStatus("vault-blog-status", String(err), "error");
  }
};

const renderCouponsFallback = () => {
  const listEl = document.getElementById("vault-coupon-list");
  if (!listEl) return;
  if (!vaultState.coupons.length) {
    listEl.innerHTML = '<p style="color: var(--text-muted); margin: 0;">No coupons yet.</p>';
    return;
  }
  listEl.innerHTML = vaultState.coupons
    .map((coupon) => {
      const code = escapeHtml(coupon.code);
      return `
        <div data-coupon-code="${code}" style="display: flex; flex-wrap: wrap; gap: 0.75rem; align-items: center; border: 1px solid var(--border-color); border-radius: 10px; padding: 0.75rem;">
          <div style="min-width: 160px; font-weight: 700; color: var(--text-light);">${code}</div>
          <div style="display: flex; align-items: center; gap: 0.5rem;">
            <span style="color: var(--text-muted); font-size: 0.85rem;">Discount %</span>
            <input class="form-control vault-coupon-edit-discount" type="number" min="1" max="100" style="width: 90px;" value="${Number(coupon.discount_percent || 0)}" />
          </div>
          <div style="display: flex; align-items: center; gap: 0.5rem;">
            <input class="vault-coupon-edit-active" type="checkbox" ${coupon.active ? "checked" : ""} />
            <span style="color: var(--text-muted); font-size: 0.85rem;">Active</span>
          </div>
          <div style="display: flex; gap: 0.5rem;">
            <button class="btn btn-outline-custom vault-coupon-save-btn" type="button">Save</button>
            <button class="btn btn-outline-danger vault-coupon-delete-btn" type="button">Remove</button>
          </div>
        </div>
      `;
    })
    .join("");

  listEl.querySelectorAll(".vault-coupon-save-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const row = btn.closest("[data-coupon-code]");
      if (!row) return;
      const code = row.getAttribute("data-coupon-code");
      try {
        setVaultStatus("vault-coupon-status", "Saving coupon...", "info");
        await vaultApiFetch("PUT", `/api/vault-9f3c7b/coupons/${encodeURIComponent(code)}`, {
          discount_percent: Number(row.querySelector(".vault-coupon-edit-discount")?.value || 0),
          active: !!row.querySelector(".vault-coupon-edit-active")?.checked,
        });
        setVaultStatus("vault-coupon-status", "Coupon saved.", "success");
        await loadCouponsFallback();
      } catch (err) {
        setVaultStatus("vault-coupon-status", String(err), "error");
      }
    });
  });

  listEl.querySelectorAll(".vault-coupon-delete-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const row = btn.closest("[data-coupon-code]");
      if (!row) return;
      const code = row.getAttribute("data-coupon-code");
      try {
        setVaultStatus("vault-coupon-status", "Removing coupon...", "info");
        await vaultApiFetch("DELETE", `/api/vault-9f3c7b/coupons/${encodeURIComponent(code)}`);
        setVaultStatus("vault-coupon-status", "Coupon removed.", "success");
        await loadCouponsFallback();
      } catch (err) {
        setVaultStatus("vault-coupon-status", String(err), "error");
      }
    });
  });
};

const loadCouponsFallback = async () => {
  try {
    const coupons = await vaultApiFetch("GET", "/api/vault-9f3c7b/coupons");
    vaultState.coupons = Array.isArray(coupons) ? coupons : [];
    renderCouponsFallback();
  } catch (err) {
    setVaultStatus("vault-coupon-status", String(err), "error");
  }
};

const initVaultFallback = async () => {
  if (!isVaultRoute()) return;

  document.getElementById("vault-logout")?.addEventListener("click", async () => {
    try {
      window.sessionStorage?.setItem(LOGOUT_IN_PROGRESS_STORAGE_KEY, "1");
    } catch (_) {}
    try {
      await fetchWithTimeout("/api/auth/logout", {
        method: "POST",
        credentials: "include",
        cache: "no-store",
      });
    } catch (err) {
      postLog("warn", "vault-logout-request-failed", String(err));
    }
    await clearAuthStorageFallback();
    window.location.assign(`/${currentLangFromPath()}/login?logout=1`);
  });
  document.getElementById("vault-user-search")?.addEventListener("input", renderUsersFallback);
  document.getElementById("vault-user-filter")?.addEventListener("change", renderUsersFallback);
  document.getElementById("vault-user-tab-audit")?.addEventListener("click", () => showUserWorkspaceTab("audit"));
  document.getElementById("vault-user-tab-edit")?.addEventListener("click", () => showUserWorkspaceTab("edit"));
  document.getElementById("vault-bot-search")?.addEventListener("input", renderUserBotsFallback);
  document.getElementById("vault-bot-filter")?.addEventListener("change", renderUserBotsFallback);
  document.getElementById("vault-managed-delete-user")?.addEventListener("click", async () => {
    if (!vaultState.selectedUserId) {
      setVaultStatus("vault-user-status", "Select a user first.", "error");
      return;
    }
    if (!window.confirm("Delete this user? This cannot be undone.")) {
      setVaultStatus("vault-user-status", "User deletion cancelled.", "info");
      return;
    }
    try {
      setVaultStatus("vault-user-status", "Deleting user...", "info");
      await vaultApiFetch("DELETE", `/api/vault-9f3c7b/users/${encodeURIComponent(vaultState.selectedUserId)}`);
      clearUserEditorFallback();
      setVaultStatus("vault-user-status", "User deleted.", "success");
      await loadUsersFallback();
    } catch (err) {
      setVaultStatus("vault-user-status", String(err), "error");
    }
  });
  document.getElementById("vault-managed-save-user")?.addEventListener("click", async () => {
    if (!vaultState.selectedUserId) {
      setVaultStatus("vault-user-status", "Select a user first.", "error");
      return;
    }
    try {
      setVaultStatus("vault-user-status", "Saving user...", "info");
      await vaultApiFetch("PUT", `/api/vault-9f3c7b/users/${encodeURIComponent(vaultState.selectedUserId)}`, {
        username: document.getElementById("vault-managed-username")?.value || "",
        email: document.getElementById("vault-managed-email")?.value || "",
        tier: document.getElementById("vault-managed-tier")?.value || "free",
        billing_model: document.getElementById("vault-managed-billing-model")?.value || "",
        payment_mode: document.getElementById("vault-managed-payment-mode")?.value || "",
        default_payment_method: document.getElementById("vault-managed-default-payment-method")?.value || "",
        performance_fee_bps: Number(document.getElementById("vault-managed-performance-fee-bps")?.value || 0),
        is_active: !!document.getElementById("vault-managed-active")?.checked,
        email_verified: !!document.getElementById("vault-managed-email-verified")?.checked,
        two_factor_enabled: !!document.getElementById("vault-managed-two-factor")?.checked,
        roles: JSON.parse(document.getElementById("vault-managed-roles")?.value || "[]"),
        allowed_payment_methods: JSON.parse(document.getElementById("vault-managed-allowed-payment-methods")?.value || "[]"),
        enterprise_config: JSON.parse(document.getElementById("vault-managed-enterprise-config")?.value || "null"),
        terms_accepted: !!document.getElementById("vault-managed-terms-accepted")?.checked,
        privacy_accepted: !!document.getElementById("vault-managed-privacy-accepted")?.checked,
        risk_acknowledged: !!document.getElementById("vault-managed-risk-acknowledged")?.checked,
        terms_version: document.getElementById("vault-managed-terms-version")?.value || "",
        privacy_version: document.getElementById("vault-managed-privacy-version")?.value || "",
        consent_language: document.getElementById("vault-managed-consent-language")?.value || "",
        consent_ip: document.getElementById("vault-managed-consent-ip")?.value || "",
        consent_user_agent: document.getElementById("vault-managed-consent-user-agent")?.value || "",
      });
      setVaultStatus("vault-user-status", "User saved.", "success");
      await loadUsersFallback();
      const user = selectedUser();
      if (user) populateUserEditor(user);
    } catch (err) {
      setVaultStatus("vault-user-status", String(err), "error");
    }
  });
  document.getElementById("vault-managed-load-bots")?.addEventListener("click", () => {
    loadUserBotsFallback();
  });
  document.getElementById("vault-managed-create-bot")?.addEventListener("click", async () => {
    if (!vaultState.selectedUserId) {
      setVaultStatus("vault-user-bot-status", "Select a user first.", "error");
      return;
    }
    try {
      setVaultStatus("vault-user-bot-status", "Creating bot...", "info");
      await vaultApiFetch("POST", `/api/vault-9f3c7b/users/${encodeURIComponent(vaultState.selectedUserId)}/bots`, {
        name: document.getElementById("vault-managed-new-bot-name")?.value || "",
        broker: document.getElementById("vault-managed-new-bot-broker")?.value || "",
        symbol: document.getElementById("vault-managed-new-bot-symbol")?.value || "",
        quantity: Number(document.getElementById("vault-managed-new-bot-quantity")?.value || 0),
      });
      setVaultStatus("vault-user-bot-status", "Bot created.", "success");
      await loadUserBotsFallback();
    } catch (err) {
      setVaultStatus("vault-user-bot-status", String(err), "error");
    }
  });
  document.getElementById("vault-managed-save-bot")?.addEventListener("click", async () => {
    if (!vaultState.selectedUserId || !vaultState.selectedBotId) {
      setVaultStatus("vault-user-bot-status", "Open a bot first.", "error");
      return;
    }
    try {
      setVaultStatus("vault-user-bot-status", "Saving bot...", "info");
      await vaultApiFetch("PUT", `/api/vault-9f3c7b/users/${encodeURIComponent(vaultState.selectedUserId)}/bots/${encodeURIComponent(vaultState.selectedBotId)}`, {
        name: document.getElementById("vault-managed-bot-name")?.value || "",
        quantity: Number(document.getElementById("vault-managed-bot-quantity")?.value || 0),
        timeframe: document.getElementById("vault-managed-bot-timeframe")?.value || "",
        margin_type: document.getElementById("vault-managed-bot-margin-type")?.value || "",
        leverage: Number(document.getElementById("vault-managed-bot-leverage")?.value || 0),
        watchlist: (document.getElementById("vault-managed-bot-watchlist")?.value || "")
          .split(",")
          .map((item) => item.trim())
          .filter(Boolean),
        is_active: !!document.getElementById("vault-managed-bot-active")?.checked,
        simulation_mode: !!document.getElementById("vault-managed-bot-simulation-mode")?.checked,
        only_best_signal: !!document.getElementById("vault-managed-bot-only-best-signal")?.checked,
      });
      setVaultStatus("vault-user-bot-status", "Bot saved.", "success");
      await loadUserBotsFallback();
    } catch (err) {
      setVaultStatus("vault-user-bot-status", String(err), "error");
    }
  });
  const newPostEditor = document.getElementById("vault-blog-new-content");
  if (newPostEditor instanceof HTMLTextAreaElement) {
    enrichTextareaAsRichEditor(newPostEditor, { minHeight: "260px", placeholderText: "New article" });
  }
  document.getElementById("vault-blog-refresh-btn")?.addEventListener("click", () => {
    loadBlogPostsFallback();
  });
  document.getElementById("vault-blog-search")?.addEventListener("input", renderBlogPostsFallback);
  document.getElementById("vault-blog-filter")?.addEventListener("change", renderBlogPostsFallback);
  document.getElementById("vault-blog-add-btn")?.addEventListener("click", async () => {
    try {
      setVaultStatus("vault-blog-status", "Creating post...", "info");
      await vaultApiFetch("POST", "/api/vault-9f3c7b/blog/posts", {
        slug: document.getElementById("vault-blog-new-slug")?.value || "",
        title: document.getElementById("vault-blog-new-title")?.value || "",
        excerpt: document.getElementById("vault-blog-new-excerpt")?.value || "",
        content: document.getElementById("vault-blog-new-content")?.value || "",
        image_url: (document.getElementById("vault-blog-new-image")?.value || "").trim() || null,
        tags: (document.getElementById("vault-blog-new-tags")?.value || "")
          .split(",")
          .map((tag) => tag.trim())
          .filter(Boolean),
        published: !!document.getElementById("vault-blog-new-published")?.checked,
      });
      setVaultStatus("vault-blog-status", "Post created.", "success");
      ["vault-blog-new-slug", "vault-blog-new-title", "vault-blog-new-excerpt", "vault-blog-new-content", "vault-blog-new-image", "vault-blog-new-tags"]
        .forEach((id) => {
          const el = document.getElementById(id);
          if (el) el.value = "";
        });
      const published = document.getElementById("vault-blog-new-published");
      if (published) published.checked = false;
      await loadBlogPostsFallback();
    } catch (err) {
      setVaultStatus("vault-blog-status", String(err), "error");
    }
  });

  document.getElementById("vault-coupon-add-btn")?.addEventListener("click", async () => {
    try {
      setVaultStatus("vault-coupon-status", "Creating coupon...", "info");
      await vaultApiFetch("POST", "/api/vault-9f3c7b/coupons", {
        code: document.getElementById("vault-coupon-new-code")?.value || "",
        discount_percent: Number(document.getElementById("vault-coupon-new-discount")?.value || 0),
        active: !!document.getElementById("vault-coupon-new-active")?.checked,
      });
      setVaultStatus("vault-coupon-status", "Coupon created.", "success");
      const code = document.getElementById("vault-coupon-new-code");
      if (code) code.value = "";
      const discount = document.getElementById("vault-coupon-new-discount");
      if (discount) discount.value = "10";
      const active = document.getElementById("vault-coupon-new-active");
      if (active) active.checked = true;
      await loadCouponsFallback();
    } catch (err) {
      setVaultStatus("vault-coupon-status", String(err), "error");
    }
  });

  showUserWorkspaceTab("audit");
  await Promise.all([loadUsersFallback(), loadBlogPostsFallback(), loadCouponsFallback()]);
};

document.addEventListener("submit", async (evt) => {
  if (evt.defaultPrevented) return;
  const form = evt.target;
  if (!(form instanceof HTMLFormElement)) return;
  const id = form.id || "";
  if (id !== "register-form" && id !== "login-form") return;

  form.dataset.eqSubmitTs = String(Date.now());
  // After Dioxus has hydrated, it handles the submit via its own onsubmit.
  // Don't run the JS fallback or we'll race two parallel auth requests.
  if (window.__eqHydrated) return;
  evt.preventDefault();
  await runAuthFallback(form, id, "submit");
}, false);

document.addEventListener("click", (evt) => {
  const target = evt.target;
  if (!(target instanceof Element)) return;
  const submitControl = target.closest('button[type="submit"], input[type="submit"]');
  if (!(submitControl instanceof HTMLElement)) return;
  const form = submitControl.closest("form");
  if (!(form instanceof HTMLFormElement)) return;
  const id = form.id || "";
  if (id !== "register-form" && id !== "login-form") return;
  // Once Dioxus is hydrated it owns the form lifecycle. The fallback only
  // exists for the brief pre-hydration window where the WASM module hasn't
  // loaded yet — running it after hydration would race with the Rust handler.
  if (window.__eqHydrated) return;

  const clickTs = Date.now();
  form.dataset.eqClickTs = String(clickTs);
  // If Dioxus prevents native submit, execute fallback manually.
  setTimeout(() => {
    if (window.__eqHydrated) return;
    const submitTs = Number(form.dataset.eqSubmitTs || "0");
    if (submitTs >= clickTs) return;
    runAuthFallback(form, id, "click-fallback");
  }, 120);
}, true);

window.addEventListener("error", (evt) => {
  const msg = evt && evt.error
    ? (evt.error.stack || evt.error.message || String(evt.error))
    : String((evt && evt.message) || "window error");
  // Anything thrown before hydration completes is a candidate boot-failure cause; keep the
  // first one so the failure log can name it instead of just reporting a timeout.
  if (!window.__eqHydrated) window.__eqBootError = window.__eqBootError || msg;
  postLog("error", "window-error", msg);
});

window.addEventListener("unhandledrejection", (evt) => {
  const r = evt ? evt.reason : null;
  const msg = r && r.stack ? r.stack : (r && r.message ? r.message : String(r));
  if (!window.__eqHydrated) window.__eqBootError = window.__eqBootError || msg;
  postLog("error", "unhandledrejection", msg);
});

(async () => {
  window.__eqBootStage = "start";
  syncCookieConsentFallback();
  document.getElementById("eq-cookie-accept")?.addEventListener("click", () => {
    setCookieConsentFallback("accepted");
    syncCookieConsentFallback();
  });
  document.getElementById("eq-cookie-reject")?.addEventListener("click", () => {
    setCookieConsentFallback("rejected");
    syncCookieConsentFallback();
  });
  removeCookieReopenFallback();
  postLog("info", "version", BOOTSTRAP_VERSION);
  const hydrationSlowMs = 8000;
  const hydrationWatchdogMs = 30000;
  setTimeout(() => {
    if (!window.__eqHydrated) {
      window.__eqBootStage = "hydration_slow";
      showBootNotice("Still loading… large assets may take a moment on slow connections.");
      postLog("warn", "init-slow", `hydration still pending after ${hydrationSlowMs}ms`);
    }
  }, hydrationSlowMs);
  setTimeout(() => {
    if (!window.__eqHydrated) {
      window.__eqBootStage = "watchdog_timeout";
      showBootNotice("Application did not initialize (timeout). Check JS/WASM loading and backend connectivity.");
      postLog("error", "init-timeout", `hydration watchdog exceeded ${hydrationWatchdogMs}ms`);
    }
  }, hydrationWatchdogMs);
  let ssrHtml = "";
  try {
    // Kick the auth route guard off in parallel with the WASM module load (already in flight
    // from `frontendModulePromise` at the top of this file). The auth guard was previously
    // serialized *before* the dynamic import, which put `/api/users/me` and `/api/auth/refresh`
    // on the critical path before the 1.9MB WASM blob even started downloading. Running them
    // concurrently shaves the longer of the two off LCP.
    const authGuardPromise = bootstrapAuthRouteGuard();
    initRegisterStepFallback();
    const main = document.getElementById("main");
    ssrHtml = main ? main.innerHTML : "";
    const clientRoot = ensureClientRoot();
    clientRoot.setAttribute("aria-busy", "true");
    const startedAt = performance.now();
    window.__eqBootStage = "importing_module";
    if (BOOT_MODE === "dx") {
      // dx's own `<script type="module">` boots the Dioxus app and lazy-loads route chunks. We
      // don't import/init the wasm here — just await the auth guard, then wait for dx to render
      // into #eq-client-root and run the SSR→client-root swap (same MutationObserver path).
      await authGuardPromise;
      window.__eqBootStage = "awaiting_dx_render";
    } else {
      const [mod] = await Promise.all([frontendModulePromise, authGuardPromise]);
      const init = mod && (mod.default || mod.init);
      if (typeof init !== "function") {
        throw new Error("frontend module loaded but did not expose init()");
      }
      window.__eqBootStage = "running_init";
      // CRITICAL: pass the cache-busted WASM URL explicitly. Called with no argument the
      // wasm-bindgen glue defaults to `new URL('epochalquant_frontend_bg.wasm', import.meta.url)`,
      // which DROPS the `?v=` query — so the actual instantiation fetch hits the bare
      // `/epochalquant_frontend_bg.wasm` URL. That URL is served `immutable, max-age=1y`, so a CDN
      // pins whatever WASM it first cached: after a deploy that ships a new glue (+ new versioned
      // WASM) the bare URL still serves the PREVIOUS build's WASM, and new-glue + old-WASM dies with
      // `wasm.__wasm_bindgen_func_elem_NNN is not a function`. Passing the versioned URL (object form
      // avoids the deprecation warning) routes the fetch through the same `?v=<wasm-hash>` string as
      // the SSG's `<link rel=preload>`, so the cache-bust actually applies to the WASM and the
      // preload is reused instead of double-fetched.
      await init({ module_or_path: cacheBust("/epochalquant_frontend_bg.wasm") });
      window.__eqBootStage = "awaiting_client_tree";
    }

    // The return value of showClientRootWhenReady() is LOAD-BEARING. Both branches used to
    // discard it and then set __eqHydrated = true unconditionally, so a page whose client
    // tree never appeared reported `init-ok elapsed_ms=1801` — the 1800ms give-up timeout
    // dressed up as success — and permanently disarmed the watchdogs below.
    if (await showClientRootWhenReady()) {
      await markHydrated(startedAt, ssrHtml, "first-paint");
    } else if (window.__eqGlueLoadError) {
      // A script/link 404 is terminal; no point waiting out the full deadline.
      throw new BootFailure("glue-load-error", window.__eqGlueLoadError);
    } else {
      postLog(
        "warn",
        "init-pending",
        `no client tree after ${REVEAL_UNBLOCK_MS}ms mode=${BOOT_MODE} ` +
          `wasm_booted=${!!window.__eqWasmBooted}`
      );
      showBootNotice("Still starting… this is taking longer than usual.");
      if (await waitForClientTree(BOOT_FAIL_MS - REVEAL_UNBLOCK_MS)) {
        await markHydrated(startedAt, ssrHtml, "late");
      } else {
        // __eqWasmBooted is set by boot_web_app() in frontend/src/lib.rs just before
        // launch, so it cleanly separates "the wasm never ran at all" (module 404, MIME
        // failure, instantiate error) from "the app launched but rendered nothing".
        throw new BootFailure(
          window.__eqWasmBooted ? "client-root-empty" : "wasm-never-booted",
          window.__eqBootError || `no render within ${BOOT_FAIL_MS}ms`
        );
      }
    }
  } catch (err) {
    const reason = err instanceof BootFailure ? err.reason : "exception";
    // Leave __eqHydrated false so the 8s/30s watchdogs above stay armed rather than being
    // silently disarmed by a premature success flag.
    window.__eqHydrated = false;
    window.__eqBootStage = "failed";
    document.documentElement.setAttribute("data-eq-boot", "failed");
    // Signals the CSS backstop to stop hiding the SSR shell. Emptying the client root also
    // stops `body:has(#eq-client-root > *)` from matching, so either mechanism alone
    // restores the fallback page.
    document.body.setAttribute("data-eq-boot-failed", "");
    try {
      ensureClientRoot().replaceChildren();
    } catch (_) {}
    const main = document.getElementById("main");
    if (main) {
      // Must be setProperty(..., "important"): the SSR shell is hidden by
      // `[data-eq-ssr-root] { display: none !important }` from CRITICAL_BOOT_CSS, and a
      // plain inline `display: ""` loses to it — which is why this recovery path could
      // never actually un-hide the shell before.
      main.style.setProperty("display", "block", "important");
      main.removeAttribute("aria-hidden");
      if (!main.innerHTML.trim() && typeof ssrHtml === "string" && ssrHtml.trim()) {
        main.innerHTML = ssrHtml;
      }
    }
    showBootNotice(
      "The application failed to start. Reload the page — if this persists, the deployment is broken."
    );
    // `init-failed` with a machine-greppable reason= lands in the backend /api/log sink, so
    // a broken deploy is visible server-side within seconds of the first visitor, without
    // anyone needing to open a browser console.
    postLog(
      "error",
      "init-failed",
      `reason=${reason} stage=${window.__eqBootStage} mode=${BOOT_MODE} ` +
        `wasm_booted=${!!window.__eqWasmBooted} ` +
        `glue_error=${window.__eqGlueLoadError || "none"} | ` +
        (err && err.stack ? err.stack : String(err))
    );
    try {
      await initVaultFallback();
    } catch (_) {}
  }
})();
