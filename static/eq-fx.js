/* =====================================================================
   eq-fx.js — EpochalQuant motion + shader layer
   ---------------------------------------------------------------------
   Vanilla, dependency-free, CSP-safe (`script-src 'self'`). Loaded with
   `defer` from both the SSG-generated documents and frontend/index.html.

   Why this is JavaScript and not Rust: the WASM bundle is already the
   critical path for first paint, and a WebGL renderer plus a pointer
   spring solver would add build weight and web-sys features to every
   route for something that is pure decoration on three marketing pages.
   As a deferred 20 KB script it costs nothing until after the document
   is parsed, and it degrades to "no effects" if it fails outright.

   Contract with Dioxus. Dioxus owns the DOM. This file therefore only:
     - appends a <canvas> inside elements the app rendered *empty* and
       marked `data-eq-shader` (Dioxus does not diff into empty static
       children, so the canvas survives re-renders),
     - adds attributes and CSS custom properties to existing elements,
       which Dioxus never removes because it never declared them.
   It never inserts a node into a subtree the app populates, and it
   disposes GL contexts when a mount leaves the document.

   Everything here is decorative. Every canvas is aria-hidden, nothing
   is focusable, and `prefers-reduced-motion` renders one still frame
   and stops the loop rather than removing the art.
   ===================================================================== */
(function () {
  "use strict";

  if (typeof window === "undefined" || window.__eqFx) return;

  var reduceQ = window.matchMedia("(prefers-reduced-motion: reduce)");
  var fineQ = window.matchMedia("(hover: hover) and (pointer: fine)");
  var reduced = function () { return reduceQ.matches; };
  var fine = function () { return fineQ.matches; };

  var root = document.documentElement;
  var now = function () { return performance.now(); };
  var clamp = function (v, a, b) { return v < a ? a : v > b ? b : v; };
  var lerp = function (a, b, t) { return a + (b - a) * t; };

  /* ------------------------------------------------------------------
     Auto-attach table.

     Effects are attached by selector rather than by hand-authored
     attributes so that a card gains a spotlight by being a card, not by
     every call site remembering to opt in. The attribute the scanner
     stamps on is what the CSS actually targets, which keeps the styling
     inert until the runtime is alive — no half-lit cards if JS fails.
     ------------------------------------------------------------------ */
  var AUTO = {
    /* Pointer-tracked sheen + reactive edge. The sheen is drawn on the
       host's `::after`, so anything that already owns that pseudo-element
       has to stay out of this list: `.biz-timeline-step` uses it for its
       step marker (the sheen erased all four of them), while
       `.market-mover-card` only uses `::before` and is safe here. */
    "data-eq-spot": [
      ".biz-card", ".biz-tile", ".biz-item", ".biz-cap-card",
      ".biz-tailored-card", ".biz-driver-card", ".biz-sdk-card",
      ".biz-meta-card", ".biz-stat",
      ".biz-compare-row:not(.biz-compare-head)", ".biz-faq-item",
      ".feature-card", ".pricing-card", ".trust-chip",
      ".engine-gate", ".eq-surface", ".market-mover-card"
    ],
    // Parallax rotation. Reserved for a handful of large hero objects;
    // tilting a grid of twelve cards reads as a gimmick, tilting the
    // one instrument in the hero reads as depth.
    "data-eq-tilt": [".hero-terminal", ".biz-hero-panel"],
    // Buttons that lean toward the cursor before it arrives.
    "data-eq-magnet": [
      ".hero-actions .btn", ".biz-hero-actions .btn",
      ".biz-cta-actions .btn", ".cta-section .btn"
    ],
    // Count-up on first reveal.
    "data-eq-odometer": [".biz-stat-value", ".biz-gain-metric"],
    // Scroll-linked progress rail.
    "data-eq-rail": [".biz-timeline-grid"]
  };

  /* Sections that get a shader field, and which preset. Declared here as
     a fallback for pages that have not been given an explicit
     `data-eq-shader` mount in their rsx!; the explicit mount always wins
     because it controls where in the stacking order the canvas lands. */
  var SHADER_SECTIONS = [
    [".biz-hero .biz-hero-bg", "depth"],
    [".biz-cta", "aurora"],
    [".biz-band.biz-funds", "aurora"]
  ];

  /* ==================================================================
     1. Shaders
     ================================================================== */

  var VERT = [
    "attribute vec2 aPos;",
    "void main(){ gl_Position = vec4(aPos, 0.0, 1.0); }"
  ].join("\n");

  /* One source, three presets, selected with a #define prepended at
     compile time so no preset pays for the branches of the others. */
  var FRAG_COMMON = [
    "precision highp float;",
    "uniform vec2  uRes;",
    "uniform float uTime;",
    "uniform vec2  uMouse;",   // 0..1, canvas space, y up
    "uniform float uHover;",   // 0..1 pointer presence
    "uniform float uFade;",    // master opacity
    "",
    "float hash(vec2 p){ return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123); }",
    "",
    "float vnoise(vec2 p){",
    "  vec2 i = floor(p); vec2 f = fract(p);",
    "  vec2 u = f * f * (3.0 - 2.0 * f);",
    "  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),",
    "             mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);",
    "}",
    "",
    "float fbm(vec2 p){",
    "  float v = 0.0; float a = 0.5;",
    "  mat2 m = mat2(1.62, 1.2, -1.2, 1.62);",
    "  for (int i = 0; i < 5; i++){ v += a * vnoise(p); p = m * p; a *= 0.5; }",
    "  return v;",
    "}",
    "",
    "const vec3 MINT = vec3(0.247, 0.812, 0.608);",
    "const vec3 GOLD = vec3(0.906, 0.753, 0.471);",
    "const vec3 ICE  = vec3(0.553, 0.890, 0.733);",
    ""
  ].join("\n");

  var FRAG_MAIN = [
    "void main(){",
    "  vec2 uv = gl_FragCoord.xy / uRes.xy;",
    "  vec2 p  = (gl_FragCoord.xy - 0.5 * uRes.xy) / uRes.y;",
    "  vec2 m  = (uMouse * uRes.xy - 0.5 * uRes.xy) / uRes.y;",
    "  vec2 d  = p - m;",
    "  float r = length(d);",
    "  vec3 col = vec3(0.0);",
    "",
    "#ifdef PRESET_FLOW",
    /* Capital flow field. A domain-warped fbm read as filaments, with the
       pointer acting as a lens: it pulls the field toward itself and puts
       a shear on it, so moving the cursor visibly stirs the liquid rather
       than just parking a glow on top of it. */
    "  float t = uTime * 0.045;",
    "  float lens = uHover * exp(-r * 2.3);",
    /* `normalize` blows up as r approaches zero and printed a hard
       star-shaped artefact directly under the cursor. Dividing by
       (r + eps) is the same direction with the singularity removed. */
    "  vec2 dir = d / (r + 0.10);",
    "  p -= dir * lens * 0.19;",
    "  p += vec2(-d.y, d.x) * lens * 0.30;",
    "  vec2 q = vec2(fbm(p * 1.55 + vec2(0.0, t)), fbm(p * 1.55 + vec2(5.2, -t)));",
    "  vec2 w = vec2(fbm(p * 2.05 + 2.8 * q + vec2(1.7, 9.2) + t * 1.4),",
    "                fbm(p * 2.05 + 2.8 * q + vec2(8.3, 2.8) - t * 1.1));",
    "  float f = fbm(p * 1.85 + 2.3 * w);",
    "  float body  = smoothstep(0.40, 0.66, f);",
    "  float ridge = pow(1.0 - abs(f * 2.0 - 1.0), 3.5);",
    "  col += MINT * body * 0.150 * (0.62 + 0.38 * uv.x);",
    "  col += ICE  * ridge * 0.150 * (0.62 + 0.38 * uv.x);",
    "  col += GOLD * pow(smoothstep(0.58, 0.96, f), 2.0) * 0.105 * (0.30 + 0.70 * uv.x);",
    /* No lattice in the shader. An earlier pass drew a dot grid here
       and it was the one element that read as wrong: the canvas
       renders at 0.62 scale, so high-frequency detail arrives on
       screen as soft blobs. `.gradient-bg::before` already draws a
       crisp 80px CSS lattice over this hero at full device
       resolution; the shader owns the low frequencies under it. */
    "  col += mix(MINT, GOLD, 0.22) * uHover * exp(-r * 4.6) * 0.22;",
    "  float vig = smoothstep(1.30, 0.20, length(p * vec2(0.82, 1.0)));",
    "  col *= vig;",
    "#endif",
    "",
    "#ifdef PRESET_DEPTH",
    /* Liquidity strata. Rows of horizontal depth bars growing out of a
       mid line — asks above in gold, bids below in mint — with the
       pointer sending a ring ripple through the ladder and lighting the
       row it is over. It is the one piece of decoration on the business
       page that is also a picture of what the product does. */
    "  float t = uTime * 0.16;",
    "  float ripple = sin(r * 22.0 - uTime * 1.9) * exp(-r * 3.0) * uHover;",
    "  vec2 sp = p + vec2(ripple * 0.006, ripple * 0.011);",
    "  float rows = 22.0;",
    "  float ry = sp.y * rows;",
    "  float row = floor(ry);",
    "  float fy = fract(ry) - 0.5;",
    "  float seed = vnoise(vec2(row * 0.37, 11.3));",
    "  float wdt = 0.30 + 0.62 * (0.5 + 0.5 * sin(row * 1.9 + t * 2.6 + seed * 8.0))",
    "            * (0.55 + 0.45 * fbm(vec2(row * 0.21, t * 0.7)));",
    "  float bar  = smoothstep(wdt, wdt - 0.035, abs(sp.x * 1.05));",
    "  float slab = smoothstep(0.44, 0.16, abs(fy));",
    "  vec3 side = mix(MINT, GOLD, step(0.0, sp.y));",
    "  col += side * bar * slab * 0.150;",
    /* Leading edge of each bar, so the ladder reads as lit rather than painted. */
    "  float edge = smoothstep(0.012, 0.0, abs(abs(sp.x * 1.05) - wdt));",
    "  col += mix(side, ICE, 0.45) * edge * slab * 0.32;",
    "  float mid = smoothstep(0.010, 0.0, abs(sp.y));",
    "  col += ICE * mid * 0.16;",
    /* The row under the pointer. */
    "  float hot = uHover * exp(-abs(sp.y - m.y) * 26.0);",
    "  col += mix(side, ICE, 0.5) * hot * (bar * 0.22 + 0.03);",
    "  col += ICE * uHover * exp(-r * 6.0) * 0.09;",
    "  float vigd = smoothstep(1.35, 0.15, length(p * vec2(0.72, 1.0)));",
    "  col *= vigd;",
    "#endif",
    "",
    "#ifdef PRESET_AURORA",
    /* A single slow band sweeping the section. Deliberately the cheapest
       of the three: it sits behind closing copy, where anything busier
       would compete with the call to action. */
    "  float t = uTime * 0.030;",
    "  float band = fbm(vec2(p.x * 1.05 + t, p.y * 2.1 - t * 0.55));",
    "  float shape = smoothstep(0.30, 0.78, band + 0.34 - abs(p.y) * 1.25);",
    "  col += mix(MINT, GOLD, clamp(uv.x * 1.15 - 0.10, 0.0, 1.0)) * shape * 0.145;",
    "  col += ICE * pow(shape, 3.0) * 0.065;",
    "  col += mix(GOLD, MINT, 0.4) * uHover * exp(-r * 3.4) * 0.12;",
    "  col *= smoothstep(1.15, 0.25, length(p * vec2(0.60, 1.25)));",
    "#endif",
    "",
    /* Feather the top and bottom edges so the canvas dissolves into the
       section instead of ending on a seam. */
    "  float fade = smoothstep(0.0, 0.16, uv.y) * smoothstep(1.0, 0.84, uv.y);",
    "  col *= fade * uFade;",
    "  float a = clamp(max(col.r, max(col.g, col.b)) * 2.6, 0.0, 1.0);",
    "  gl_FragColor = vec4(col, a);",
    "}"
  ].join("\n");

  var PRESET_DEFINE = {
    flow: "#define PRESET_FLOW 1\n",
    depth: "#define PRESET_DEPTH 1\n",
    aurora: "#define PRESET_AURORA 1\n"
  };

  /* Resolution scale per preset. The flow field is the most expensive
     read and also the most forgiving of being upsampled, because it has
     no hard edges. */
  var PRESET_SCALE = { flow: 0.62, depth: 0.72, aurora: 0.52 };

  function compile(gl, type, src) {
    var sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      if (window.console) console.warn("[eq-fx] shader:", gl.getShaderInfoLog(sh));
      gl.deleteShader(sh);
      return null;
    }
    return sh;
  }

  function makeShader(mount, preset) {
    if (mount.__eqShader) return mount.__eqShader;

    var canvas = document.createElement("canvas");
    canvas.className = "eq-fx-canvas";
    canvas.setAttribute("aria-hidden", "true");

    var gl = null;
    try {
      var opts = {
        alpha: true,
        premultipliedAlpha: false,
        antialias: false,
        depth: false,
        stencil: false,
        powerPreference: "low-power",
        failIfMajorPerformanceCaveat: false
      };
      gl = canvas.getContext("webgl", opts) || canvas.getContext("experimental-webgl", opts);
    } catch (e) { gl = null; }

    if (!gl) {
      /* No WebGL: the section keeps whatever CSS gradient it already had.
         Marking the mount lets the stylesheet turn a richer static wash
         on for exactly this case. */
      mount.setAttribute("data-eq-shader-state", "unavailable");
      return null;
    }

    var define = PRESET_DEFINE[preset] || PRESET_DEFINE.aurora;
    var vs = compile(gl, gl.VERTEX_SHADER, VERT);
    var fs = compile(gl, gl.FRAGMENT_SHADER, define + FRAG_COMMON + FRAG_MAIN);
    if (!vs || !fs) {
      mount.setAttribute("data-eq-shader-state", "unavailable");
      return null;
    }

    var prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.bindAttribLocation(prog, 0, "aPos");
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      mount.setAttribute("data-eq-shader-state", "unavailable");
      return null;
    }
    gl.useProgram(prog);

    var buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

    var s = {
      mount: mount,
      canvas: canvas,
      gl: gl,
      prog: prog,
      preset: preset,
      scale: PRESET_SCALE[preset] || 0.6,
      u: {
        res: gl.getUniformLocation(prog, "uRes"),
        time: gl.getUniformLocation(prog, "uTime"),
        mouse: gl.getUniformLocation(prog, "uMouse"),
        hover: gl.getUniformLocation(prog, "uHover"),
        fade: gl.getUniformLocation(prog, "uFade")
      },
      w: 0, h: 0,
      visible: false,
      lost: false,
      reticle: null,
      /* Reticle position is kept in raw CSS pixels and unsmoothed: a
         crosshair that lags the cursor reads as broken, where the field
         behind it is supposed to lag. */
      rx: 0, ry: 0, rk: 0,
      mx: 0.5, my: 0.55,     // smoothed, canvas space
      tmx: 0.5, tmy: 0.55,   // target
      hover: 0, thover: 0,
      /* Phase offset for the idle autopilot, derived from the mount's
         position rather than Math.random() so two sections on one page
         never drift into lockstep and a reload looks the same twice. */
      phase: (mount.offsetTop % 977) * 0.031,
      drawnOnce: false
    };

    canvas.addEventListener("webglcontextlost", function (ev) {
      ev.preventDefault();
      s.lost = true;
    }, false);
    canvas.addEventListener("webglcontextrestored", function () {
      s.lost = true; // force a full re-init on next scan
      disposeShader(s);
      mount.removeAttribute("data-eq-shader-state");
      scanSoon();
    }, false);

    mount.appendChild(canvas);

    /* The reticle. The shader field alone answers the pointer only by
       bending, which at this (deliberately low) amplitude is easy to
       miss — and a fragment shader cannot draw the crisp thin lines a
       crosshair needs, because the canvas renders at ~0.6 scale and any
       high-frequency detail arrives on screen blurred. So the crosshair
       is DOM: full device resolution, one composited transform per
       frame, and it costs nothing when the pointer is elsewhere.

       It is also the right picture. Every chart this product renders has
       a crosshair on it; putting one over the hero field is the same
       instrument language the rest of the site already speaks. */
    if (fine()) {
      var ret = document.createElement("div");
      ret.className = "eq-fx-reticle";
      ret.setAttribute("aria-hidden", "true");
      ret.innerHTML =
        '<span class="eq-fx-reticle__ring"></span>' +
        '<span class="eq-fx-reticle__h"></span>' +
        '<span class="eq-fx-reticle__v"></span>';
      mount.appendChild(ret);
      s.reticle = ret;
    }

    mount.setAttribute("data-eq-shader-state", "live");
    mount.__eqShader = s;

    if (io) io.observe(mount);
    return s;
  }

  function disposeShader(s) {
    if (!s) return;
    try {
      var lose = s.gl && s.gl.getExtension("WEBGL_lose_context");
      if (lose) lose.loseContext();
    } catch (e) { /* nothing useful to do */ }
    if (s.canvas && s.canvas.parentNode) s.canvas.parentNode.removeChild(s.canvas);
    if (s.reticle && s.reticle.parentNode) s.reticle.parentNode.removeChild(s.reticle);
    if (s.mount) { delete s.mount.__eqShader; }
    var i = shaders.indexOf(s);
    if (i >= 0) shaders.splice(i, 1);
  }

  function sizeShader(s) {
    var rect = s.mount.getBoundingClientRect();
    if (!rect.width || !rect.height) return false;
    /* DPR is capped hard. A retina laptop at full DPR on a 1400x700 hero
       is 3.9 M pixels of fbm per frame for a background nobody looks at
       directly; at 1.5 it is indistinguishable and a third of the cost. */
    var dpr = Math.min(window.devicePixelRatio || 1, 1.5) * s.scale;
    var w = Math.max(2, Math.round(rect.width * dpr));
    var h = Math.max(2, Math.round(rect.height * dpr));
    if (w === s.w && h === s.h) return true;
    s.w = w; s.h = h;
    s.canvas.width = w;
    s.canvas.height = h;
    return true;
  }

  function drawShader(s, tSec) {
    if (s.lost || !s.gl) return;
    if (!sizeShader(s)) return;
    var gl = s.gl;
    gl.viewport(0, 0, s.w, s.h);
    gl.useProgram(s.prog);
    gl.uniform2f(s.u.res, s.w, s.h);
    gl.uniform1f(s.u.time, tSec);
    gl.uniform2f(s.u.mouse, s.mx, s.my);
    gl.uniform1f(s.u.hover, s.hover);
    gl.uniform1f(s.u.fade, 1.0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    s.drawnOnce = true;
  }

  /* ==================================================================
     2. Pointer
     ================================================================== */

  var ptr = { x: 0, y: 0, has: false };

  function onPointer(ev) {
    ptr.x = ev.clientX;
    ptr.y = ev.clientY;
    ptr.has = true;
    /* Viewport-normalised pointer, published once for anything that
       wants it in CSS without its own listener. */
    root.style.setProperty("--eq-ptr-x", (ptr.x / Math.max(1, window.innerWidth)).toFixed(4));
    root.style.setProperty("--eq-ptr-y", (ptr.y / Math.max(1, window.innerHeight)).toFixed(4));
    start();
  }

  function onPointerLeave() { ptr.has = false; }

  /* ==================================================================
     3. Element effects
     ================================================================== */

  var spots = [];    // pointer sheen
  var tilts = [];    // 3D lean
  var mags = [];     // magnetic buttons
  var rails = [];    // scroll-linked progress
  var odos = [];     // count-up
  var shaders = [];

  function attachSpot(el) {
    var s = { el: el, x: 0.5, y: 0.5, tx: 0.5, ty: 0.5, k: 0, tk: 0, live: false };
    el.addEventListener("pointerenter", function () { s.tk = 1; start(); }, { passive: true });
    el.addEventListener("pointerleave", function () { s.tk = 0; start(); }, { passive: true });
    el.addEventListener("pointermove", function (ev) {
      var r = el.getBoundingClientRect();
      if (!r.width || !r.height) return;
      s.tx = clamp((ev.clientX - r.left) / r.width, 0, 1);
      s.ty = clamp((ev.clientY - r.top) / r.height, 0, 1);
      s.tk = 1;
      start();
    }, { passive: true });
    spots.push(s);
  }

  function attachTilt(el) {
    var s = { el: el, rx: 0, ry: 0, trx: 0, try_: 0, k: 0, tk: 0 };
    /* The `eq-tilt-on` class is what lets the stylesheet raise the
       transform to `!important` only while the element is actually being
       tilted — see the comment on `[data-eq-tilt].eq-tilt-on` in
       eq-fx.css. It is removed again in the loop once the spring has
       returned to rest, so a card's own reveal animation owns its
       transform at every other moment. */
    el.addEventListener("pointerenter", function () {
      s.tk = 1;
      el.classList.add("eq-tilt-on");
      start();
    }, { passive: true });
    el.addEventListener("pointerleave", function () {
      s.tk = 0; s.trx = 0; s.try_ = 0; start();
    }, { passive: true });
    el.addEventListener("pointermove", function (ev) {
      var r = el.getBoundingClientRect();
      if (!r.width || !r.height) return;
      var nx = (ev.clientX - r.left) / r.width - 0.5;
      var ny = (ev.clientY - r.top) / r.height - 0.5;
      /* 5 degrees is the ceiling. Past that the text on the panel starts
         to shear visibly and the depth stops being free. */
      s.try_ = nx * 5.0;
      s.trx = -ny * 5.0;
      s.tk = 1;
      start();
    }, { passive: true });
    tilts.push(s);
  }

  function attachMagnet(el) {
    var s = { el: el, x: 0, y: 0, tx: 0, ty: 0 };
    /* The listener is on the element's parent-ish region rather than the
       element, so the button starts leaning before the cursor is on it —
       which is the whole point of the effect. */
    el.addEventListener("pointermove", function (ev) {
      var r = el.getBoundingClientRect();
      s.tx = clamp((ev.clientX - (r.left + r.width / 2)) / Math.max(1, r.width) * 14, -9, 9);
      s.ty = clamp((ev.clientY - (r.top + r.height / 2)) / Math.max(1, r.height) * 10, -7, 7);
      start();
    }, { passive: true });
    el.addEventListener("pointerleave", function () { s.tx = 0; s.ty = 0; start(); }, { passive: true });
    mags.push(s);
  }

  function attachRail(el) {
    rails.push({ el: el, v: 0, tv: 0 });
  }

  /* Count-up. The original string is captured once and restored exactly
     at the end of the animation, so an i18n value like "<50 ms" or
     "99.9%" survives intact — only the first numeric run is animated. */
  var NUM_RE = /-?\d[\d,]*(?:\.\d+)?/;

  function attachOdometer(el) {
    var text = (el.textContent || "").trim();
    var match = text.match(NUM_RE);
    if (!match) return;
    var raw = match[0];
    var target = parseFloat(raw.replace(/,/g, ""));
    if (!isFinite(target) || target === 0) return;
    var dot = raw.indexOf(".");
    var decimals = dot < 0 ? 0 : raw.length - dot - 1;
    var grouped = /,/.test(raw);
    odos.push({
      el: el, text: text, raw: raw, target: target,
      decimals: decimals, grouped: grouped, t0: 0, done: false, started: false
    });
  }

  function renderOdometer(o, p) {
    var v = o.target * (1 - Math.pow(1 - p, 3));
    var str = v.toFixed(o.decimals);
    if (o.grouped) str = str.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
    o.el.textContent = o.text.replace(o.raw, str);
  }

  /* ==================================================================
     4. Visibility
     ================================================================== */

  var io = null;
  if ("IntersectionObserver" in window) {
    io = new IntersectionObserver(function (entries) {
      for (var i = 0; i < entries.length; i++) {
        var e = entries[i];
        var s = e.target.__eqShader;
        if (s) { s.visible = e.isIntersecting; if (e.isIntersecting) start(); }
      }
    }, { rootMargin: "120px 0px" });
  }

  var odoIo = null;
  if ("IntersectionObserver" in window) {
    odoIo = new IntersectionObserver(function (entries) {
      for (var i = 0; i < entries.length; i++) {
        if (!entries[i].isIntersecting) continue;
        var o = entries[i].target.__eqOdo;
        if (o && !o.started) { o.started = true; o.t0 = now(); start(); }
        odoIo.unobserve(entries[i].target);
      }
    }, { threshold: 0.35 });
  }

  /* ==================================================================
     5. The loop
     ================================================================== */

  var running = false;
  var rafId = 0;
  var idleFrames = 0;
  var t0 = now();

  function start() {
    idleFrames = 0;
    if (running || document.hidden) return;
    running = true;
    rafId = requestAnimationFrame(frame);
  }

  function stop() {
    running = false;
    if (rafId) cancelAnimationFrame(rafId);
    rafId = 0;
  }

  function frame() {
    rafId = 0;
    if (!running) return;

    var t = now();
    var tSec = (t - t0) / 1000;
    var still = reduced();
    var busy = false;

    /* --- shaders --- */
    for (var i = 0; i < shaders.length; i++) {
      var s = shaders[i];
      if (!s.mount.isConnected) { disposeShader(s); i--; continue; }
      if (!s.visible) continue;

      var rect = s.mount.getBoundingClientRect();
      if (ptr.has && rect.width && rect.height) {
        var inside =
          ptr.x >= rect.left - 60 && ptr.x <= rect.right + 60 &&
          ptr.y >= rect.top - 60 && ptr.y <= rect.bottom + 60;
        if (inside) {
          s.tmx = clamp((ptr.x - rect.left) / rect.width, -0.2, 1.2);
          /* GL's y axis points up; the DOM's points down. */
          s.tmy = clamp(1 - (ptr.y - rect.top) / rect.height, -0.2, 1.2);
          s.thover = 1;
          s.rx = ptr.x - rect.left;
          s.ry = ptr.y - rect.top;
        } else {
          s.thover = 0;
        }
      } else {
        s.thover = 0;
      }

      if (!fine() && !still) {
        /* Touch and pen. Rather than freezing the pointer term at zero,
           a slow Lissajous keeps the field breathing so the section is
           not visibly deader on a phone than on a desktop. */
        s.tmx = 0.5 + 0.30 * Math.sin(tSec * 0.21 + s.phase);
        s.tmy = 0.5 + 0.22 * Math.cos(tSec * 0.17 + s.phase * 1.7);
        s.thover = 0.55;
      }

      s.mx = lerp(s.mx, s.tmx, 0.07);
      s.my = lerp(s.my, s.tmy, 0.07);
      s.hover = lerp(s.hover, s.thover, 0.06);

      if (s.reticle) {
        /* Presence fades, position does not.

           The idle test compares against `rkTarget`, not `s.thover`. Under
           reduced motion the target is pinned to 0 while `s.thover` stays
           1 for as long as the pointer is inside the section, so testing
           the wrong one left the difference permanently above threshold
           and the rAF loop never parked — the exact opposite of what the
           preference asks for. */
        var rkTarget = still ? 0 : s.thover;
        s.rk = lerp(s.rk, rkTarget, 0.16);
        s.reticle.style.transform =
          "translate3d(" + s.rx.toFixed(1) + "px," + s.ry.toFixed(1) + "px,0)";
        s.reticle.style.opacity = s.rk.toFixed(3);
        if (Math.abs(s.rk - rkTarget) > 0.004) busy = true;
      }

      if (still) {
        /* One frame, then never again. The art stays, the motion goes. */
        if (!s.drawnOnce) { s.hover = 0; drawShader(s, 8.0); }
      } else {
        drawShader(s, tSec);
        busy = true;
      }
    }

    /* --- spotlights --- */
    for (var j = 0; j < spots.length; j++) {
      var sp = spots[j];
      if (!sp.el.isConnected) { spots.splice(j, 1); j--; continue; }
      sp.x = lerp(sp.x, sp.tx, 0.22);
      sp.y = lerp(sp.y, sp.ty, 0.22);
      sp.k = lerp(sp.k, sp.tk, 0.14);
      var moving = Math.abs(sp.k - sp.tk) > 0.002 ||
                   Math.abs(sp.x - sp.tx) > 0.002 ||
                   Math.abs(sp.y - sp.ty) > 0.002;
      if (!moving && !sp.live) continue;
      sp.live = moving;
      var st = sp.el.style;
      st.setProperty("--eq-sx", (sp.x * 100).toFixed(2) + "%");
      st.setProperty("--eq-sy", (sp.y * 100).toFixed(2) + "%");
      st.setProperty("--eq-sk", sp.k.toFixed(3));
      if (moving) busy = true;
    }

    /* --- tilt --- */
    for (var k = 0; k < tilts.length; k++) {
      var ti = tilts[k];
      if (!ti.el.isConnected) { tilts.splice(k, 1); k--; continue; }
      var f = still || !fine() ? 0 : 1;
      ti.rx = lerp(ti.rx, ti.trx * f, 0.10);
      ti.ry = lerp(ti.ry, ti.try_ * f, 0.10);
      ti.k = lerp(ti.k, ti.tk * f, 0.10);
      if (Math.abs(ti.rx - ti.trx * f) > 0.01 || Math.abs(ti.ry - ti.try_ * f) > 0.01 ||
          Math.abs(ti.k - ti.tk * f) > 0.005) busy = true;
      ti.el.style.setProperty("--eq-rx", ti.rx.toFixed(3) + "deg");
      ti.el.style.setProperty("--eq-ry", ti.ry.toFixed(3) + "deg");
      ti.el.style.setProperty("--eq-tk", ti.k.toFixed(3));
      /* Hand the transform back once the lean has fully unwound. */
      if (ti.tk === 0 && Math.abs(ti.rx) < 0.02 && Math.abs(ti.ry) < 0.02 && ti.k < 0.02) {
        ti.el.classList.remove("eq-tilt-on");
      }
    }

    /* --- magnets --- */
    for (var l = 0; l < mags.length; l++) {
      var mg = mags[l];
      if (!mg.el.isConnected) { mags.splice(l, 1); l--; continue; }
      var mf = still || !fine() ? 0 : 1;
      mg.x = lerp(mg.x, mg.tx * mf, 0.16);
      mg.y = lerp(mg.y, mg.ty * mf, 0.16);
      if (Math.abs(mg.x - mg.tx * mf) > 0.05 || Math.abs(mg.y - mg.ty * mf) > 0.05) busy = true;
      mg.el.style.setProperty("--eq-mx", mg.x.toFixed(2) + "px");
      mg.el.style.setProperty("--eq-my", mg.y.toFixed(2) + "px");
    }

    /* --- rails --- */
    for (var n = 0; n < rails.length; n++) {
      var ra = rails[n];
      if (!ra.el.isConnected) { rails.splice(n, 1); n--; continue; }
      var rr = ra.el.getBoundingClientRect();
      var vh = window.innerHeight || 1;
      /* Fills across the reading of the block: 0 when its top is at 85%
         of the viewport, 1 once it has been read.

         The denominator is the part worth explaining. Driving it purely
         off the block's own height meant a short block — the timeline is
         one ~120px row on desktop — needed the page to scroll most of a
         viewport past it before the rail completed, and on a page where
         that block sits near the end there simply is not that much
         scroll left. The final node then never lit. Taking the max with
         half a viewport gives short blocks a fixed, reachable travel
         while tall ones still fill in proportion to their own length. */
      var span = Math.max(vh * 0.5, rr.height + vh * 0.25);
      var prog = clamp((vh * 0.85 - rr.top) / span, 0, 1);
      ra.tv = prog;
      ra.v = lerp(ra.v, ra.tv, still ? 1 : 0.16);
      if (Math.abs(ra.v - ra.tv) > 0.002) busy = true;
      ra.el.style.setProperty("--eq-rail", ra.v.toFixed(4));
    }

    /* --- odometers --- */
    for (var o = 0; o < odos.length; o++) {
      var od = odos[o];
      if (!od.el.isConnected) { odos.splice(o, 1); o--; continue; }
      if (od.done || !od.started) continue;
      if (still) { od.el.textContent = od.text; od.done = true; continue; }
      var pr = clamp((t - od.t0) / 1100, 0, 1);
      renderOdometer(od, pr);
      if (pr >= 1) { od.el.textContent = od.text; od.done = true; }
      else busy = true;
    }

    /* Idle-out. Two seconds of nothing moving parks the loop entirely,
       so a page left open on a static section costs zero frames until
       the pointer or the scrollbar wakes it. */
    if (busy) idleFrames = 0; else idleFrames++;
    if (idleFrames > 120) { stop(); return; }

    rafId = requestAnimationFrame(frame);
  }

  /* ==================================================================
     6. Scanning
     ================================================================== */

  function eachNew(selector, attr, fn) {
    var nodes;
    try { nodes = document.querySelectorAll(selector); }
    catch (e) { return; }
    for (var i = 0; i < nodes.length; i++) {
      var el = nodes[i];
      if (el.hasAttribute(attr)) continue;
      el.setAttribute(attr, "");
      fn(el);
    }
  }

  function scan() {
    /* Explicit mounts first: `data-eq-shader="<preset>"` in the rsx!
       decides both the preset and where the canvas sits in the stack. */
    var mounts = document.querySelectorAll("[data-eq-shader]");
    for (var i = 0; i < mounts.length; i++) {
      var mount = mounts[i];
      if (mount.__eqShader || mount.getAttribute("data-eq-shader-state")) continue;
      var s = makeShader(mount, mount.getAttribute("data-eq-shader") || "aurora");
      if (s) shaders.push(s);
    }

    /* Then the selector fallbacks, for sections that have no mount of
       their own. The canvas goes in first so it sits under the content
       without needing z-index on every child. */
    for (var g = 0; g < SHADER_SECTIONS.length; g++) {
      var sel = SHADER_SECTIONS[g][0], preset = SHADER_SECTIONS[g][1];
      var hosts;
      try { hosts = document.querySelectorAll(sel); } catch (e) { continue; }
      for (var h = 0; h < hosts.length; h++) {
        var host = hosts[h];
        if (host.__eqShader || host.getAttribute("data-eq-shader-state")) continue;
        if (host.querySelector("[data-eq-shader]")) continue;
        host.setAttribute("data-eq-shader", preset);
        host.classList.add("eq-fx-host");
        var sh = makeShader(host, preset);
        if (sh) shaders.push(sh);
      }
    }

    if (fine() || !reduced()) {
      eachNew(AUTO["data-eq-spot"].join(","), "data-eq-spot", attachSpot);
      eachNew(AUTO["data-eq-tilt"].join(","), "data-eq-tilt", attachTilt);
      eachNew(AUTO["data-eq-magnet"].join(","), "data-eq-magnet", attachMagnet);
    }
    eachNew(AUTO["data-eq-rail"].join(","), "data-eq-rail", attachRail);
    eachNew(AUTO["data-eq-odometer"].join(","), "data-eq-odometer", function (el) {
      var before = odos.length;
      attachOdometer(el);
      if (odos.length > before && odoIo) {
        el.__eqOdo = odos[odos.length - 1];
        odoIo.observe(el);
      }
    });

    start();
  }

  var scanTimer = 0;
  var lastScan = 0;

  /* `throttled` is for scans triggered by DOM mutations rather than by a
     navigation. The dashboard mutates continuously — live candles, a
     ticking P&L, streaming rows — and an unthrottled observer would run
     six `querySelectorAll`s over a very large tree every 200ms for the
     entire time that page is open, to discover nothing. Navigations are
     never throttled, because those are exactly the moments when there is
     new work to find. */
  function scanSoon(delay, throttled) {
    var wait = delay || 140;
    if (throttled) {
      var since = now() - lastScan;
      if (since < 1200) wait = Math.max(wait, 1200 - since);
    }
    if (scanTimer) clearTimeout(scanTimer);
    scanTimer = setTimeout(function () {
      scanTimer = 0;
      lastScan = now();
      scan();
    }, wait);
  }

  /* ==================================================================
     7. Wiring
     ================================================================== */

  window.addEventListener("pointermove", onPointer, { passive: true });
  window.addEventListener("pointerdown", onPointer, { passive: true });
  document.addEventListener("pointerleave", onPointerLeave, { passive: true });
  window.addEventListener("scroll", start, { passive: true });
  window.addEventListener("resize", function () {
    for (var i = 0; i < shaders.length; i++) { shaders[i].w = 0; shaders[i].h = 0; }
    start();
  }, { passive: true });

  document.addEventListener("visibilitychange", function () {
    if (document.hidden) stop(); else start();
  });

  reduceQ.addEventListener
    ? reduceQ.addEventListener("change", function () {
        for (var i = 0; i < shaders.length; i++) shaders[i].drawnOnce = false;
        start();
      })
    : reduceQ.addListener && reduceQ.addListener(function () { start(); });

  /* Route changes. Dioxus navigates with the History API, so patching it
     is a far cheaper wake-up than a MutationObserver over the whole
     document — the observer below is scoped to the router outlet and
     only exists to catch content that arrives asynchronously. */
  ["pushState", "replaceState"].forEach(function (fn) {
    var orig = history[fn];
    if (typeof orig !== "function") return;
    history[fn] = function () {
      var out = orig.apply(this, arguments);
      scanSoon(60);
      return out;
    };
  });
  window.addEventListener("popstate", function () { scanSoon(60); });

  function observeOutlet() {
    if (!("MutationObserver" in window)) return;
    var target = document.getElementById("eq-main") || document.body;
    if (!target) return;
    var mo = new MutationObserver(function () { scanSoon(200, true); });
    mo.observe(target, { childList: true, subtree: true });
  }

  function boot() {
    lastScan = now();
    scan();
    observeOutlet();
    /* The WASM tree replaces the prerendered body once it hydrates, and
       the hero's live chart resolves later still. Two cheap re-scans
       cover both without polling. */
    setTimeout(scan, 900);
    setTimeout(scan, 2600);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", boot);
  } else {
    boot();
  }

  window.__eqFx = {
    scan: scan,
    stats: function () {
      return {
        shaders: shaders.length,
        live: shaders.filter(function (s) { return s.drawnOnce; }).length,
        spots: spots.length,
        tilts: tilts.length,
        magnets: mags.length,
        rails: rails.length,
        odometers: odos.length,
        running: running,
        reduced: reduced(),
        fine: fine()
      };
    }
  };
})();
