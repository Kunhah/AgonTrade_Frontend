/* =====================================================================
   eq-fx.js — EpochalQuant motion layer
   ---------------------------------------------------------------------
   Vanilla, dependency-free, CSP-safe (`script-src 'self'`). Loaded with
   `defer` from both the SSG-generated documents and frontend/index.html.

   There used to be a WebGL shader layer here. It is gone. It painted
   noise fields behind three sections and the honest read on it was that
   it decorated pages that did not need decorating — it did not help
   anyone understand or do anything, and a fragment shader behind a
   pricing table is just expensive wallpaper. What replaced it is one
   scene, in one place, that is *about* the product: an orbital system
   of coins — the exchanges and the pairs they list — around the Agon coin,
   in the landing page's "pairs and exchanges" section.

   Why this is JavaScript and not Rust: the WASM bundle is already the
   critical path for first paint, and a scene graph plus a pointer spring
   solver would add build weight to every route for decoration on one
   page. As a deferred script it costs nothing until the document is
   parsed, and it degrades to "no effects" if it fails outright.

   Contract with Dioxus. Dioxus owns the DOM. This file therefore only:
     - appends the scene inside an element the app rendered *empty* and
       marked `data-eq-scene` (Dioxus does not diff into empty static
       children, so the scene survives re-renders),
     - adds attributes and CSS custom properties to existing elements,
       which Dioxus never removes because it never declared them.
   It never inserts a node into a subtree the app populates, and it
   disposes GL contexts when a mount leaves the document.

   Everything here is decorative. The scene is aria-hidden, nothing is
   focusable, and `prefers-reduced-motion` settles it into its final
   composed frame and stops the loop rather than removing the art.
   ===================================================================== */
(function () {
  "use strict";

  if (typeof window === "undefined" || window.__eqFx) return;

  var reduceQ = window.matchMedia("(prefers-reduced-motion: reduce)");
  var fineQ = window.matchMedia("(hover: hover) and (pointer: fine)");
  var reduced = function () { return reduceQ.matches; };
  var fine = function () { return fineQ.matches; };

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


  /* ==================================================================
     2. The opening scene
     ------------------------------------------------------------------
     The orbit of exchanges and pairs around the Agon coin on the landing
     page. Built here rather than in the rsx! for three reasons: it is
     ~6 KB of SVG that nobody needs in the WASM bundle or in the SSR
     body, it is entirely decorative, and mounting it into an element the
     app renders empty is what keeps it out of Dioxus's diff.

     The discs are real CSS 3D cylinders — two faces and a milled rim of
     `RIM_SEGMENTS` strips — sharing ONE perspective that lives on
     `.eq-scene`. That shared space is the whole point: a nearer coin is
     genuinely larger, and an orbiting coin passes in front of the core
     and behind it.

     Each coin is three nested elements, one transform each, so nothing
     fights anything: the outer holds the orbit position (written by the
     loop), the middle holds the entrance (a CSS animation), the inner
     holds the rotation (custom properties written by the loop).

     Three pieces to read in order: the material (`faceSvg`, `buildRim`),
     the arrangement (`ORBITS`, `makeScene`, `layoutScene`), and the
     motion (`frameScene`).
     ================================================================== */

  var SVG_NS = "http://www.w3.org/2000/svg";

  /* Glyphs on a 24 unit grid, centred on (12,12). `s` entries are
     stroked, `f` entries filled — mixing the two keeps the marks at a
     consistent optical weight, which one or the other alone would not. */
  var GLYPHS = {
    btc: {
      w: 2.5,
      s: [
        "M8.4 3.0V21.0",
        "M8.4 5.0h5.1a3.25 3.25 0 0 1 0 6.5H8.4",
        "M8.4 11.5h5.9a3.45 3.45 0 0 1 0 6.9H8.4",
        "M11.1 1.3v3.4", "M14.7 1.3v3.4", "M11.1 19.3v3.4", "M14.7 19.3v3.4"
      ]
    },
    eth: {
      f: [
        "M12 1.6 18.4 12.1 12 15.9 5.6 12.1Z",
        "M12 17.4 18.4 13.6 12 22.4 5.6 13.6Z"
      ]
    },
    sol: {
      f: [
        "M4.6 7.2 7.0 4.8H19.4L17.0 7.2Z",
        "M7.0 13.3 4.6 10.9H17.0L19.4 13.3Z",
        "M4.6 19.4 7.0 17.0H19.4L17.0 19.4Z"
      ]
    },
    usd: {
      w: 1.9,
      s: [
        "M12 3.9V20.1",
        "M15.9 8.4a3.5 3.5 0 0 0-3.9-2.3c-2.1 0-3.8 1.1-3.8 2.9s1.7 2.7 3.8 3.1 4 1.2 4 3.2-1.8 3-4 3a3.7 3.7 0 0 1-4-2.5"
      ]
    }
  };

  function svgEl(name, attrs) {
    var el = document.createElementNS(SVG_NS, name);
    for (var k in attrs) if (attrs.hasOwnProperty(k)) el.setAttribute(k, attrs[k]);
    return el;
  }

  /* A glyph is drawn three times: a dark copy pushed down-right into the
     recess, a light copy pulled up-left along the lit edge, then the
     glyph itself. That is what a struck coin looks like — the mark is
     cut INTO metal and the relief catches the key — and it is the
     single biggest reason the old flat-filled marks read as stickers
     printed on a disc rather than as part of the object. */
  var RELIEF = [
    { dx: 0.34, dy: 0.42, color: "#000000", op: 0.50 },
    { dx: -0.30, dy: -0.36, color: "#ffffff", op: 0.28 },
    { dx: 0, dy: 0, color: null, op: 1 }
  ];

  function glyphGroup(kind, color) {
    var outer = svgEl("g", {
      /* 24 grid → the 156px-wide face of a 200 unit coin. */
      transform: "translate(100 100) scale(3.25) translate(-12 -12)"
    });
    var def = GLYPHS[kind];
    for (var pass = 0; pass < RELIEF.length; pass++) {
      var r = RELIEF[pass];
      var g = svgEl("g", {
        transform: "translate(" + r.dx + " " + r.dy + ")",
        opacity: r.op
      });
      var paint = r.color || color;
      var i;
      if (def.f) {
        for (i = 0; i < def.f.length; i++) {
          g.appendChild(svgEl("path", { d: def.f[i], fill: paint }));
        }
      }
      if (def.s) {
        for (i = 0; i < def.s.length; i++) {
          g.appendChild(svgEl("path", {
            d: def.s[i], fill: "none", stroke: paint,
            "stroke-width": def.w || 2.2,
            "stroke-linecap": "round", "stroke-linejoin": "round"
          }));
        }
      }
      outer.appendChild(g);
    }
    return outer;
  }

  /* The Agon mark: the three strokes of the "A", in the logo kit's own
     coordinates (LogosAgonTrade/02_Simbolo, viewBox 104 103 500 500).
     The two long strokes are white on the blue coin, the short one keeps
     the brand cyan. Same relief passes as every other glyph, so the mark
     is struck into the metal instead of printed on it. */
  var AGON_MARK = [
    { c: "#ffffff", d: "M381,192L380,192 378,190 376,190 373,188 370,188 369,187 360,187 359,188 356,188 353,190 351,190 345,195 344,195 341,199 341,200 335,207 334,210 331,213 331,214 329,216 329,217 327,219 325,223 319,230 319,231 317,233 315,237 312,240 310,244 302,254 302,255 300,257 298,261 295,264 293,268 290,271 290,272 288,274 286,278 283,281 281,285 273,295 273,296 271,298 271,299 269,301 267,305 264,308 264,309 259,315 257,319 254,322 254,323 252,325 250,329 247,332 247,333 245,335 243,339 235,349 235,350 233,352 233,353 231,355 229,359 221,369 221,370 219,372 217,376 214,379 214,380 212,382 210,386 207,389 207,390 205,392 203,396 200,399 200,400 195,406 195,407 193,409 191,413 183,423 183,424 181,426 179,430 176,433 174,437 171,440 171,441 168,444 166,448 163,451 163,452 161,454 159,458 156,461 156,462 154,464 152,468 146,475 145,477 145,479 144,480 144,482 143,483 143,496 148,506 155,512 159,514 162,514 163,515 177,515 178,514 180,514 184,512 186,510 187,510 192,505 192,504 194,502 196,498 199,495 201,491 204,488 204,487 206,485 208,481 214,474 215,471 221,464 221,463 223,461 225,457 228,454 228,453 230,451 232,447 238,440 238,439 243,433 245,429 248,426 248,425 250,423 252,419 255,416 255,415 260,409 262,405 265,402 265,401 267,399 269,395 272,392 272,391 274,389 276,385 282,378 282,377 287,371 287,370 289,368 291,364 294,361 294,360 299,354 299,353 301,351 303,347 306,344 306,343 308,341 310,337 313,334 315,330 318,327 320,323 328,313 328,312 330,310 332,306 335,303 335,302 337,300 337,299 339,297 341,293 349,283 349,282 351,280 353,276 356,273 356,272 358,270 360,266 363,263 365,259 368,256 368,255 373,249 375,245 378,242 380,238 386,231 386,230 389,226 389,224 391,220 391,208 390,207 390,204 388,200 386,198 386,197Z" },
    { c: "#00b2fc", d: "M373,362L372,362 368,359 366,359 365,358 362,358 361,357 352,357 351,358 348,358 342,361 340,363 339,363 334,368 334,369 332,371 330,375 327,378 325,382 317,392 317,393 315,395 313,399 310,402 308,406 305,409 303,413 297,420 297,421 295,423 293,427 290,430 288,434 280,444 280,445 278,447 276,451 273,454 273,455 268,461 268,462 266,464 266,465 264,467 264,468 262,470 260,474 257,477 257,478 255,480 253,484 250,487 250,488 246,493 245,495 245,497 244,498 244,509 247,515 250,518 258,522 285,522 286,521 291,520 293,518 297,516 301,512 301,511 304,508 304,507 306,505 308,501 311,498 311,497 313,495 315,491 318,488 318,487 320,485 322,481 325,478 327,474 335,464 335,463 337,461 337,460 339,458 341,454 344,451 346,447 349,444 349,443 354,437 354,436 356,434 358,430 364,423 366,419 369,416 371,412 374,409 374,408 379,402 379,401 382,397 382,395 384,391 384,379 383,378 383,376 382,375 382,373 381,371 379,369 379,368Z" },
    { c: "#ffffff", d: "M397,276L391,282 386,292 386,297 385,298 385,302 386,303 386,307 387,308 387,310 389,314 399,328 400,331 408,342 409,345 411,347 411,348 413,350 413,351 423,365 424,368 430,376 431,379 433,381 433,382 443,396 444,399 448,404 449,407 454,413 455,416 461,424 462,427 464,429 464,430 466,432 466,433 468,435 468,436 470,438 470,439 472,441 472,442 474,444 474,445 476,447 476,448 478,450 478,451 480,453 480,454 482,456 482,457 484,459 484,460 494,474 495,477 497,479 499,483 502,486 503,489 511,500 512,503 514,505 516,509 521,514 529,518 532,518 533,519 544,519 545,518 548,518 554,515 560,510 560,509 564,504 565,502 565,500 566,499 566,486 565,485 564,480 559,473 558,470 552,462 551,459 549,457 549,456 547,454 547,453 545,451 545,450 535,436 534,433 526,422 525,419 523,417 523,416 513,402 512,399 504,388 503,385 501,383 501,382 491,368 490,365 480,351 479,348 477,346 477,345 475,343 475,342 473,340 473,339 471,337 471,336 461,322 460,319 450,305 449,302 443,294 442,291 440,289 438,285 435,282 435,281 431,277 430,277 428,275 424,273 422,273 421,272 418,272 417,271 411,271 410,272 406,272 405,273 403,273Z" }
  ];

  function agonGroup() {
    /* The mark's box is 143..566 x 187..522; centred, ~118 units wide on
       the 200 unit face. The relief offsets are in face units, so they
       are divided by the scale to land at the same depth as the glyphs. */
    var k = 0.28;
    var outer = svgEl("g", {
      transform: "translate(100 101) scale(" + k + ") translate(-354.5 -354.5)"
    });
    for (var pass = 0; pass < RELIEF.length; pass++) {
      var r = RELIEF[pass];
      var g = svgEl("g", {
        transform: "translate(" + (r.dx * 3.25 / k).toFixed(2) + " " + (r.dy * 3.25 / k).toFixed(2) + ")",
        opacity: r.op
      });
      for (var i = 0; i < AGON_MARK.length; i++) {
        g.appendChild(svgEl("path", { d: AGON_MARK[i].d, fill: r.color || AGON_MARK[i].c }));
      }
      outer.appendChild(g);
    }
    return outer;
  }

  /* Palette per token. These hues are the reason the scene earns its
     place on a page that is otherwise mint on near-black: they are the
     colours the assets actually have, so the page gets real chromatic
     range without inventing a decorative palette for it. */
  /* Number of segments in the milled rim. Forty is the point where the
     silhouette stops reading as a polygon at the largest coin we draw
     (200px) — but the SHADING is banded on the same cell, and at 64 the
     tonal steps around the rim fall under the eye's threshold, which is
     the thing that was making the edge look faceted. */
  var RIM_SEGMENTS_MAX = 64;

  /* The three stops are a lit face, a body colour and a shadow side. The
     shadow ends are deliberately near-black: the earlier palettes bottomed
     out around 30% lightness, which is why the coins read as flat plastic
     — a metal object under one hard source has a genuinely dark side. */
  var COIN_KINDS = {
    btc:   { a: "#ffe6b8", b: "#e08a1e", c: "#341802", rim: "#ffc978", glyph: "#2a1401", ticker: "BTC" },
    eth:   { a: "#c0b0f5", b: "#5a44bd", c: "#120a30", rim: "#a892f5", glyph: "#f6f3ff", ticker: "ETH" },
    /* `m` moves the gradient's middle stop. Solana's identity is the
       teal-to-violet run, and this number decides how much of the disc
       each end gets. Too high and the violet eats the lot; too low —
       0.26, the previous value — and the violet starts at the lit edge,
       so the whole face is one flat purple with nowhere for the light
       to travel, which is the plastic-counter look. */
    sol:   { a: "#79edc8", b: "#7442e0", c: "#170637", rim: "#a97cf5", glyph: "#06101a", m: 0.44, ticker: "SOL" },
    usdc:  { a: "#a8d3fb", b: "#1f66b5", c: "#041a34", rim: "#6aa8e6", glyph: "#ffffff", ticker: "USDC" },
    /* The core: Agon blue (#002B86) with the brand cyan on the lip. */
    agon:  { a: "#5c8df5", b: "#0a3a9e", c: "#010a24", rim: "#00b2fc", glyph: "#ffffff", m: 0.5, ticker: "AGON" },
    /* Tokens with no drawn glyph carry their ticker on both faces. */
    bnb:   { a: "#fff0b3", b: "#e0ad1c", c: "#3a2a02", rim: "#ffd966", glyph: "#2a1d00", ticker: "BNB" },
    xrp:   { a: "#e3e8ee", b: "#5b6773", c: "#0d1116", rim: "#b3bdc7", glyph: "#0b0f14", ticker: "XRP" },
    ada:   { a: "#a9c4ff", b: "#2a55c9", c: "#061437", rim: "#7ea2ff", glyph: "#ffffff", ticker: "ADA" },
    doge:  { a: "#fff0c2", b: "#c9a13b", c: "#33260a", rim: "#ecd08a", glyph: "#2a1f06", ticker: "DOGE" },
    avax:  { a: "#ffb8b8", b: "#d63a3a", c: "#360808", rim: "#ff8a8a", glyph: "#ffffff", ticker: "AVAX" },
    link:  { a: "#b8ccff", b: "#2f5bd8", c: "#07143a", rim: "#8fabff", glyph: "#ffffff", ticker: "LINK" },
    /* The exchanges. Their names, in type, in colours close to their own —
       never their logos: the scene names who we connect to, it does not
       wear anyone's brand. */
    x_binance:  { a: "#fff1b8", b: "#e9b20c", c: "#3b2c00", rim: "#ffd84d", glyph: "#1a1400", ticker: "Binance" },
    x_coinbase: { a: "#b8ccff", b: "#1652f0", c: "#03123d", rim: "#7fa2ff", glyph: "#ffffff", ticker: "Coinbase" },
    x_kraken:   { a: "#d2c2ff", b: "#6c3cf0", c: "#16063d", rim: "#a88bff", glyph: "#ffffff", ticker: "Kraken" },
    x_bybit:    { a: "#5d6270", b: "#1d2028", c: "#050608", rim: "#f7a600", glyph: "#f7a600", ticker: "Bybit" }
  };

  /* Type size that fits a label across the 156-unit face of a coin. */
  function labelSize(label) {
    return Math.min(56, Math.floor(150 / (label.length * 0.64)));
  }

  function labelText(label, color, opacity) {
    var t = svgEl("text", {
      x: 100, y: 100, "text-anchor": "middle", "dominant-baseline": "central",
      "font-family": '"Inter", "Inter Fallback", system-ui, sans-serif',
      "font-weight": "700",
      "font-size": labelSize(label),
      "letter-spacing": label.length > 4 ? "0.5" : "2",
      fill: color, "fill-opacity": opacity
    });
    t.textContent = label;
    return t;
  }

  /* The scene's key light, as ONE vector, stated once.

     There is no lamp object any more. A visible glow behind the coins
     put a grey smudge on the ground of the section and read as a lens
     artefact rather than as a light — and a light you can see is not a
     light, it is a thing. What makes an object look lit is that every
     gradient on it, and on every object beside it, runs along the same
     axis. So the direction lives here as a pair of numbers and every
     gradient below is built from them: down and to the right, from a
     source above the reader's left shoulder.

     `KEY` is that axis in objectBoundingBox units; `KEYPT` is where the
     highlight sits on the disc. The rim shading in `buildRim` is the
     same direction expressed the only way a rotating cylinder can hold
     it (see the note there). */
  var KEY = { x1: 0.10, y1: 0.00, x2: 0.84, y2: 0.98 };
  var KEYPT = { x: 0.31, y: 0.215, ang: -41 };

  /* Named `gstop`, not `stop`: there is already a module-level `stop()`
     that parks the rAF loop, and two function declarations in one scope
     means the later one silently wins for the whole scope — including
     every call made above it. */
  function gstop(off, color, op) {
    var a = { offset: off, "stop-color": color };
    if (op !== undefined) a["stop-opacity"] = op;
    return svgEl("stop", a);
  }

  /* ---- Faces -------------------------------------------------------
     Both faces are flat circles. Nothing here fakes depth: the thickness
     is real geometry built out of `RIM_SEGMENTS` strips, so the disc is
     correct from every angle the coin turns through instead of only the
     one it used to be drawn at.

     What this pass changed is the MATERIAL. The old face was a single
     wide gradient under a white wash across half the disc, which is what
     polished plastic looks like — a big soft reflection of a big soft
     source. Metal has a small hot highlight, a fast falloff, a genuinely
     dark side, and a bright bounce crawling back along the far edge; and
     the lip is a separate surface at a different angle to the light, so
     it must be lit separately rather than stroked in one flat colour.
     That is the list below. */
  function faceSvg(kind, uid, back) {
    var pal = COIN_KINDS[kind] || COIN_KINDS.btc;
    var svg = svgEl("svg", { viewBox: "0 0 200 200", focusable: "false", "aria-hidden": "true" });
    var defs = svgEl("defs", {});
    svg.appendChild(defs);
    var gid = uid + (back ? "b" : "f");
    var mid = back ? 0.58 : (pal.m || 0.46);

    /* The field. Four stops, not three: the fourth is a hint of the rim
       colour at the very bottom edge, the light that has bounced off
       whatever the coin is over. Without it the dark side closes to a
       flat black hole and the disc stops being metal. */
    var field = svgEl("linearGradient", {
      id: gid, x1: KEY.x1, y1: KEY.y1, x2: KEY.x2, y2: KEY.y2
    });
    if (back) {
      field.appendChild(gstop("0", mixHex(pal.b, pal.a, 0.30)));
      field.appendChild(gstop(mid, pal.b));
      field.appendChild(gstop("0.93", pal.c));
      field.appendChild(gstop("1", mixHex(pal.c, pal.rim, 0.13)));
    } else {
      field.appendChild(gstop("0", pal.a));
      field.appendChild(gstop(mid, pal.b));
      field.appendChild(gstop("0.88", pal.c));
      field.appendChild(gstop("1", mixHex(pal.c, pal.rim, 0.20)));
    }
    defs.appendChild(field);
    svg.appendChild(svgEl("circle", { cx: 100, cy: 100, r: 99, fill: "url(#" + gid + ")" }));

    /* The lip. A raised annulus is a surface of its own, tilted away from
       the field on both sides, so along the light axis it runs
       hot -> mid -> near-black -> bounce. Stroking it in one flat colour
       at 55% — the previous pass — is the single most plastic thing that
       was on the coin. */
    var lip = svgEl("linearGradient", {
      id: gid + "l", x1: KEY.x1, y1: KEY.y1, x2: KEY.x2, y2: KEY.y2
    });
    lip.appendChild(gstop("0", "#ffffff", back ? "0.50" : "0.72"));
    lip.appendChild(gstop("0.18", pal.rim, "0.80"));
    lip.appendChild(gstop("0.52", pal.rim, "0.22"));
    lip.appendChild(gstop("0.80", "#000000", "0.42"));
    lip.appendChild(gstop("1", pal.rim, "0.34"));
    defs.appendChild(lip);
    svg.appendChild(svgEl("circle", {
      cx: 100, cy: 100, r: 94.5, fill: "none",
      stroke: "url(#" + gid + "l)", "stroke-width": 8
    }));

    /* The step down from the lip into the field. A raised edge casts a
       thin shadow on the lit side and catches light on the far one — the
       gradient is therefore INVERTED with respect to the lip above it,
       which is the detail that makes the field read as recessed rather
       than as a circle drawn inside another circle. */
    var stepg = svgEl("linearGradient", {
      id: gid + "e", x1: KEY.x1, y1: KEY.y1, x2: KEY.x2, y2: KEY.y2
    });
    stepg.appendChild(gstop("0", "#000000", "0.42"));
    stepg.appendChild(gstop("0.46", "#000000", "0.06"));
    stepg.appendChild(gstop("1", "#ffffff", "0.20"));
    defs.appendChild(stepg);
    svg.appendChild(svgEl("circle", {
      cx: 100, cy: 100, r: 88, fill: "none",
      stroke: "url(#" + gid + "e)", "stroke-width": 3.5
    }));

    if (back) {
      /* Reverse: concentric guilloché plus the ticker. The ticker is the
         same identity the front already states as a glyph, so nothing is
         said on the back that a reader who never turns a coin misses. */
      for (var r = 26; r <= 74; r += 8) {
        svg.appendChild(svgEl("circle", {
          cx: 100, cy: 100, r: r, fill: "none",
          stroke: "#ffffff", "stroke-opacity": "0.055", "stroke-width": 1.2
        }));
      }
      svg.appendChild(labelText(pal.ticker, pal.glyph || "#8de3bb", "0.92"));
    } else if (kind === "agon") {
      svg.appendChild(agonGroup());
    } else {
      var gk = kind === "usdc" ? "usd" : kind;
      if (GLYPHS[gk]) svg.appendChild(glyphGroup(gk, pal.glyph));
      else svg.appendChild(labelText(pal.ticker, pal.glyph, "1"));
    }

    /* Terminator shadow: the whole dark half, deepened. Painted over the
       relief so the mark goes dark with the metal it is cut into —
       a glyph that stays legible across the shadow is a decal. */
    var term = svgEl("linearGradient", {
      id: gid + "t", x1: KEY.x1, y1: KEY.y1, x2: KEY.x2, y2: KEY.y2
    });
    term.appendChild(gstop("0.30", "#000000", "0"));
    term.appendChild(gstop("1", "#000000", back ? "0.34" : "0.46"));
    defs.appendChild(term);
    svg.appendChild(svgEl("circle", {
      cx: 100, cy: 100, r: 99, fill: "url(#" + gid + "t)"
    }));

    /* Wrap light: the bounce crawling back along the shadowed edge. It is
       what stops the dark half of a metal object from reading as a hole. */
    var wrap = svgEl("radialGradient", { id: gid + "w", cx: "0.5", cy: "0.5", r: "0.5" });
    wrap.appendChild(gstop("0.86", pal.rim, "0"));
    wrap.appendChild(gstop("1", pal.rim, "0.42"));
    defs.appendChild(wrap);
    var wrapMask = svgEl("linearGradient", {
      id: gid + "wm", x1: KEY.x1, y1: KEY.y1, x2: KEY.x2, y2: KEY.y2
    });
    wrapMask.appendChild(gstop("0.34", "#000000"));
    wrapMask.appendChild(gstop("1", "#ffffff"));
    defs.appendChild(wrapMask);
    var mask = svgEl("mask", { id: gid + "wk" });
    mask.appendChild(svgEl("rect", { x: 0, y: 0, width: 200, height: 200, fill: "url(#" + gid + "wm)" }));
    defs.appendChild(mask);
    svg.appendChild(svgEl("circle", {
      cx: 100, cy: 100, r: 99, fill: "url(#" + gid + "w)", mask: "url(#" + gid + "wk)"
    }));

    /* Specular. An ELLIPSE along the light axis, not a wash across half
       the disc: a small source in a polished surface reflects as a tight
       anisotropic streak, and the size of that streak is most of what the
       eye reads as "how polished is this". The travelling hotspot is a
       separate layer in CSS (`--eq-spec`) because a highlight painted on
       the face turns with the metal, and a reflection must not. */
    var spec = svgEl("radialGradient", { id: gid + "s" });
    spec.appendChild(gstop("0", "#ffffff", back ? "0.24" : "0.46"));
    spec.appendChild(gstop("0.55", "#ffffff", back ? "0.05" : "0.10"));
    spec.appendChild(gstop("1", "#ffffff", "0"));
    defs.appendChild(spec);
    var ex = KEYPT.x * 200, ey = KEYPT.y * 200;
    svg.appendChild(svgEl("ellipse", {
      cx: ex, cy: ey, rx: 62, ry: 30,
      transform: "rotate(" + KEYPT.ang + " " + ex + " " + ey + ")",
      fill: "url(#" + gid + "s)", "pointer-events": "none"
    }));

    return svg;
  }

  /* ---- Rim ---------------------------------------------------------
     Forty strips wrapped into a cylinder. Each is placed with
     `rotateZ(a) translateX(r) rotateY(90deg)`: the rotateZ puts it at its
     angle on the disc, the translateX pushes it out to the edge, and the
     rotateY turns it to face radially outward — which maps the strip's
     width onto the coin's thickness and its height onto the arc.

     The shading is per-strip and constant, so the highlight travels
     around the edge as the coin turns. That is what a milled edge
     actually does, and it is the detail that sells the rotation as a
     solid object rather than a texture. */
  function buildRim(kind, segs) {
    var RIM_SEGMENTS = segs || RIM_SEGMENTS_MAX;
    var pal = COIN_KINDS[kind] || COIN_KINDS.btc;
    var rim = document.createElement("div");
    rim.className = "eq-coin__rim";
    for (var i = 0; i < RIM_SEGMENTS; i++) {
      var a = (360 / RIM_SEGMENTS) * i;
      /* Lighting that survives the rotation.

         A strip at disc-angle `a` has outward normal (cos a, sin a, 0)
         before the coin turns; after a rotation of θ about Y it is
         (cos a cos θ, sin a, −cos a sin θ). The `sin a` term does not
         contain θ at all — so shading the strips by `sin a` gives a rim
         that stays lit from above no matter how the coin is turned,
         which is what a real coin under a fixed source does. The
         previous pass shaded by `cos(a − 125°)`, so the highlight rode
         around with the coin and the light appeared to orbit it.

         This is also the one place the direction in `KEY` cannot be
         written as a gradient: a cylinder's rim turns, so the shading
         has to be expressed in the term that survives the turn.

         CSS +Y points down, so the top of the disc is a = 270°. */
      var k = 0.05 + 0.95 * Math.pow(0.5 - 0.5 * Math.sin(a * Math.PI / 180), 1.5);
      /* One-strip alternation: the reeding. */
      if (i % 2) k *= 0.86;
      var seg = document.createElement("i");
      seg.style.cssText =
        "--a:" + a.toFixed(2) + "deg;" +
        "background:" + mixHex(pal.c, pal.rim, k) + ";";
      rim.appendChild(seg);
    }
    return rim;
  }

  function mixHex(lo, hi, t) {
    t = clamp(t, 0, 1);
    function ch(h, i) { return parseInt(h.slice(1 + i * 2, 3 + i * 2), 16); }
    var out = "#";
    for (var i = 0; i < 3; i++) {
      var v = Math.round(ch(lo, i) + (ch(hi, i) - ch(lo, i)) * t);
      out += ("0" + v.toString(16)).slice(-2);
    }
    return out;
  }

  function buildCoin(kind, uid, segs) {
    var body = document.createElement("div");
    body.className = "eq-coin__body";

    var front = document.createElement("div");
    front.className = "eq-coin__face eq-coin__face--front";
    front.appendChild(faceSvg(kind, uid, false));

    var back = document.createElement("div");
    back.className = "eq-coin__face eq-coin__face--back";
    back.appendChild(faceSvg(kind, uid, true));

    body.appendChild(buildRim(kind, segs));
    body.appendChild(front);
    body.appendChild(back);
    return body;
  }

  /* ==================================================================
     The arrangement: every market, one engine
     ------------------------------------------------------------------
     The section this scene sits in is about reach — four exchanges and
     the pairs they list — so the scene is an orbital system. The Agon coin
     is the core, held inside two gyroscope rings. The four exchanges ride
     a tight inner orbit and stay turned toward the reader so their names
     can be read; the pairs ride a wide outer orbit in the other direction
     and spin as they go. Data links run from the core to each exchange,
     with packets flowing both ways: prices in, orders out.

     All of it lives in ONE perspective (on `.eq-scene`), so an orbiting
     coin is genuinely larger on the near side, passes in front of the
     core and behind it, and the rings are real 3D circles the coins
     travel exactly along. The coin positions are computed here with the
     same rotations the rings are drawn with in CSS, which is what keeps
     every coin on its ring.

     PERSP and ORIGIN must agree with `perspective` / `perspective-origin`
     on `.eq-scene` in eq-fx.css. The link overlay is drawn by projecting
     3D points through them. */
  var PERSP = 1600;
  var ORIGIN = { x: 0.5, y: 0.5 };

  /* `r` and `size` are fractions of the scene's scale S (see `layoutScene`);
     `tx`/`tz` are the ring's tilt about X and Z in degrees; `speed` is in
     radians per second of orbit time; `segs` is the rim resolution, lower
     on small coins because nobody can count 64 strips on a 60px coin.
     `narrow: false` drops a coin below 600px, where ten tokens on one ring
     turn into a traffic jam. */
  var ORBITS = [
    { name: "venues", r: 0.25, tx: 58, tz: -12, speed: 0.20, size: 0.104, segs: 40, face: "swing",
      coins: [{ k: "x_binance" }, { k: "x_coinbase" }, { k: "x_kraken" }, { k: "x_bybit" }] },
    { name: "pairs", r: 0.47, tx: 66, tz: 8, speed: -0.09, size: 0.068, segs: 28, face: "spin",
      coins: [
        { k: "btc" }, { k: "eth" }, { k: "sol" }, { k: "usdc" }, { k: "bnb" },
        { k: "xrp" }, { k: "ada", narrow: false }, { k: "doge", narrow: false },
        { k: "avax", narrow: false }, { k: "link", narrow: false }
      ] }
  ];
  var CORE = { k: "agon", size: 0.15, segs: 64 };
  var LINK_PACKETS = 2;

  var D2R = Math.PI / 180;

  /* CSS rotations, as the spec defines them for column vectors (y down,
     +z toward the viewer). Using the spec's own matrices is the entire
     trick: a ring drawn with `rotateZ(tz) rotateX(tx)` and a coin placed
     with these two functions in the same order land on the same circle. */
  function rotX(p, a) {
    var c = Math.cos(a), s = Math.sin(a);
    return { x: p.x, y: p.y * c - p.z * s, z: p.y * s + p.z * c };
  }
  function rotY(p, a) {
    var c = Math.cos(a), s = Math.sin(a);
    return { x: p.x * c + p.z * s, y: p.y, z: -p.x * s + p.z * c };
  }
  function rotZ(p, a) {
    var c = Math.cos(a), s = Math.sin(a);
    return { x: p.x * c - p.y * s, y: p.x * s + p.y * c, z: p.z };
  }

  function orbitPoint(o, R, theta) {
    var p = { x: R * Math.cos(theta), y: R * Math.sin(theta), z: 0 };
    return rotZ(rotX(p, o.tx * D2R), o.tz * D2R);
  }

  function makeCoinEl(kind, uid, segs, delay) {
    var outer = document.createElement("div");
    outer.className = "eq-coin eq-coin--" + kind;
    outer.style.cssText = "--eq-fx:0px;--eq-fy:0px;--eq-cd:" + delay + "ms";
    var mid = document.createElement("div");
    mid.className = "eq-coin__in";
    var body = buildCoin(kind, uid, segs);
    mid.appendChild(body);
    outer.appendChild(mid);
    return { outer: outer, body: body };
  }

  /* Recompute every size from the scene box. Runs on build and resize. */
  function layoutScene(sc) {
    var r = sc.wrap.getBoundingClientRect();
    if (!r.width || !r.height) return;
    sc.w = r.width; sc.h = r.height;
    /* The scale everything is measured in. The outer ring is ~0.94 S wide
       (more on its near side, which the perspective magnifies) and, tilted,
       about 0.4 S tall plus the coins on it, so the width binds on a wide
       box and the height on a short one. The stage on the landing is a
       full-width band, so on desktop it is the width that binds and the
       orbit spans the band. */
    var S = Math.min(r.width * 0.98, r.height * 1.75);
    sc.S = S;
    sc.narrow = r.width < 600;
    /* On a phone the rings are bound by the screen width, which leaves the
       coins too small to read; they grow instead of the rings. */
    var boost = sc.narrow ? 1.4 : 1;

    for (var i = 0; i < sc.rings.length; i++) {
      var ring = sc.rings[i];
      var R = ring.o.r * S;
      ring.R = R;
      var st = ring.el.style;
      st.width = st.height = (2 * R).toFixed(1) + "px";
      st.margin = (-R).toFixed(1) + "px 0 0 " + (-R).toFixed(1) + "px";
    }
    for (var j = 0; j < sc.coins.length; j++) {
      var coin = sc.coins[j];
      var hide = sc.narrow && coin.spec.narrow === false;
      coin.el.style.display = hide ? "none" : "";
      coin.hidden = hide;
      coin.w = coin.size * S * (coin.isCore ? Math.sqrt(boost) : boost);
      coin.el.style.setProperty("--eq-cw", coin.w.toFixed(2) + "px");
    }
    /* Re-space each ring over the coins it is actually showing, so the
       narrow layout has no gap where the dropped coins were. */
    for (i = 0; i < sc.rings.length; i++) {
      var shown = [];
      for (j = 0; j < sc.coins.length; j++) {
        if (sc.coins[j].ring === sc.rings[i] && !sc.coins[j].hidden) shown.push(sc.coins[j]);
      }
      for (j = 0; j < shown.length; j++) shown[j].theta0 = (j / shown.length) * Math.PI * 2 + i * 0.6;
    }
    var gs = (CORE.size * S * Math.sqrt(boost) * 1.5).toFixed(1) + "px";
    for (i = 0; i < sc.gyros.length; i++) {
      sc.gyros[i].style.width = sc.gyros[i].style.height = gs;
      sc.gyros[i].style.margin = "calc(" + gs + " / -2) 0 0 calc(" + gs + " / -2)";
    }
    sc.links.setAttribute("viewBox", "0 0 " + r.width.toFixed(0) + " " + r.height.toFixed(0));
  }

  /* ---- Pointer --------------------------------------------------------
     Over the scene, the orbit slows to a crawl (so the names can be read)
     and the whole system leans toward the cursor. A click on a coin flips
     it once. Pointer-only and decorative, like everything else here: the
     scene is aria-hidden and nothing is focusable. On coarse pointers the
     CSS keeps the coins inert so a swipe over them still scrolls. */
  function attachScenePointer(sc) {
    var host = sc.mount.parentElement || sc.mount;
    host.addEventListener("pointermove", function (ev) {
      if (!fine()) return;
      var r = sc.mount.getBoundingClientRect();
      if (!r.width || !r.height) return;
      var nx = (ev.clientX - r.left) / r.width - 0.5;
      var ny = (ev.clientY - r.top) / r.height - 0.5;
      var inside = Math.abs(nx) <= 0.5 && Math.abs(ny) <= 0.5;
      sc.tSlow = inside ? 1 : 0;
      sc.tLeanX = inside ? clamp(-ny * 16, -8, 8) : 0;
      sc.tLeanY = inside ? clamp(nx * 20, -10, 10) : 0;
      start();
    }, { passive: true });
    host.addEventListener("pointerleave", function () {
      sc.tSlow = 0; sc.tLeanX = 0; sc.tLeanY = 0; start();
    }, { passive: true });
  }

  function attachCoinFlip(coin) {
    coin.el.addEventListener("pointerdown", function (ev) {
      if (!fine() || ev.button !== 0 || reduced()) return;
      ev.preventDefault();
      coin.flip = { t: now() / 1000, sign: coin.flipSign = -(coin.flipSign || 1) };
      start();
    });
    coin.el.addEventListener("pointerenter", function () { coin.tlift = 1; start(); }, { passive: true });
    coin.el.addEventListener("pointerleave", function () { coin.tlift = 0; start(); }, { passive: true });
  }

  function makeScene(mount) {
    if (mount.__eqScene) return mount.__eqScene;

    /* Skip a mount that is not being rendered.

       The app ships prerendered HTML and then hydrates a second copy of
       the tree over it; until hydration finishes BOTH are in the
       document, and afterwards the server-rendered one is left in place
       under a `display: none` wrapper. An unguarded scan built the whole
       scene twice and animated one of them inside a hidden subtree. A
       later scan picks up the live mount once it is rendered. */
    if (mount.offsetParent === null) return null;

    var uid = "eqs" + (scenes.length + 1) + "-";

    var wrap = document.createElement("div");
    wrap.className = "eq-scene eq-scene--orbit";
    wrap.setAttribute("aria-hidden", "true");

    /* The link overlay is flat, in the scene's z = 0 plane, OUTSIDE the
       leaning system: it is drawn from projected screen positions, so it
       must not be transformed a second time. Being a plane at z = 0 is
       also what occludes it correctly — coins on the near side of the
       orbit pass over the links, coins on the far side pass under. */
    var links = svgEl("svg", { class: "eq-orbit__links", "aria-hidden": "true", focusable: "false" });
    wrap.appendChild(links);

    var sys = document.createElement("div");
    sys.className = "eq-orbit";
    wrap.appendChild(sys);

    var glow = document.createElement("div");
    glow.className = "eq-orbit__glow";
    sys.appendChild(glow);

    var gyros = [];
    for (var g = 0; g < 2; g++) {
      var gy = document.createElement("div");
      gy.className = "eq-orbit__gyro eq-orbit__gyro--" + g;
      sys.appendChild(gy);
      gyros.push(gy);
    }

    var rings = [];
    for (var i = 0; i < ORBITS.length; i++) {
      var ringEl = document.createElement("div");
      ringEl.className = "eq-orbit__ring eq-orbit__ring--" + ORBITS[i].name;
      ringEl.style.transform = "rotateZ(" + ORBITS[i].tz + "deg) rotateX(" + ORBITS[i].tx + "deg)";
      ringEl.style.animationDelay = (120 + i * 160) + "ms";
      sys.appendChild(ringEl);
      rings.push({ el: ringEl, o: ORBITS[i], R: 0 });
    }

    var coins = [];
    var core = makeCoinEl(CORE.k, uid + "core-", CORE.segs, 0);
    core.outer.classList.add("eq-coin--core");
    sys.appendChild(core.outer);
    coins.push({
      el: core.outer, body: core.body, k: CORE.k, spec: CORE, size: CORE.size,
      ring: null, theta0: 0, isCore: true
    });

    var delay = 260;
    for (i = 0; i < ORBITS.length; i++) {
      var o = ORBITS[i];
      for (var j = 0; j < o.coins.length; j++) {
        var spec = o.coins[j];
        var made = makeCoinEl(spec.k, uid + i + "-" + j + "-", o.segs, delay);
        delay += i === 0 ? 110 : 55;
        sys.appendChild(made.outer);
        coins.push({
          el: made.outer, body: made.body, k: spec.k, spec: spec, size: o.size,
          ring: rings[i], theta0: 0,
          /* Per-coin variety so the ring never moves in lockstep. */
          ph: (j * 2.399) % (Math.PI * 2),
          rate: 38 + ((j * 17) % 5) * 9
        });
      }
    }

    /* One link per exchange, each with a few packets. */
    var linkEls = [];
    for (i = 0; i < coins.length; i++) {
      if (!coins[i].ring || coins[i].ring.o.name !== "venues") continue;
      var line = svgEl("line", { class: "eq-orbit__link" });
      links.appendChild(line);
      var pk = [];
      for (var q = 0; q < LINK_PACKETS; q++) {
        var dot = svgEl("circle", { class: "eq-orbit__packet", r: 3 });
        links.appendChild(dot);
        pk.push(dot);
      }
      linkEls.push({ coin: coins[i], line: line, packets: pk, inbound: linkEls.length % 2 === 0 });
    }

    for (i = 0; i < coins.length; i++) {
      var c = coins[i];
      c.lift = 0; c.tlift = 0; c.flip = null; c.pos = { x: 0, y: 0, z: 0 };
      attachCoinFlip(c);
    }

    mount.appendChild(wrap);
    mount.setAttribute("data-eq-scene-state", "live");

    var sc = {
      mount: mount, wrap: wrap, sys: sys, links: links, linkEls: linkEls,
      rings: rings, gyros: gyros, coins: coins,
      S: 0, w: 0, h: 0, narrow: false,
      phase: 0, slow: 0, tSlow: 0, leanX: 0, leanY: 0, tLeanX: 0, tLeanY: 0,
      rect: null, visible: false
    };
    mount.__eqScene = sc;
    layoutScene(sc);
    attachScenePointer(sc);
    if (io) io.observe(mount);
    /* The class starts the entrance, a frame after the elements are in the
       document with their from-state applied — or the first coin skips its
       arrival. */
    requestAnimationFrame(function () {
      requestAnimationFrame(function () { wrap.classList.add("is-in"); });
    });
    return sc;
  }

  function disposeScene(sc) {
    if (!sc) return;
    if (sc.wrap && sc.wrap.parentNode) sc.wrap.parentNode.removeChild(sc.wrap);
    if (sc.mount) {
      delete sc.mount.__eqScene;
      sc.mount.removeAttribute("data-eq-scene-state");
      if (io) io.unobserve(sc.mount);
    }
    var i = scenes.indexOf(sc);
    if (i >= 0) scenes.splice(i, 1);
  }

  function easeInOutCubic(p) {
    return p < 0.5 ? 4 * p * p * p : 1 - Math.pow(-2 * p + 2, 3) / 2;
  }

  /* One frame of the orbit. Returns true while anything is moving. */
  function frameScene(sc, tSec, dt, still) {
    if (!sc.rect) {
      layoutScene(sc);
      sc.rect = sc.mount.getBoundingClientRect();
    }
    var rect = sc.rect;
    if (!rect.width || !rect.height) { sc.rect = null; return false; }

    /* Scrolling through the section tips the system over a little, so
       it keeps moving on a phone where there is no pointer to lean it. */
    var scrolled = clamp(-rect.top / Math.max(1, rect.height), -0.6, 1.2);

    sc.slow = lerp(sc.slow, sc.tSlow, 0.05);
    sc.leanX = lerp(sc.leanX, sc.tLeanX, 0.06);
    sc.leanY = lerp(sc.leanY, sc.tLeanY, 0.06);
    if (!still) sc.phase += dt * (1 - 0.8 * sc.slow);

    var lx = (sc.leanX - scrolled * 7) * D2R;
    var ly = sc.leanY * D2R;
    sc.sys.style.transform =
      "rotateX(" + (lx / D2R).toFixed(2) + "deg) rotateY(" + sc.leanY.toFixed(2) + "deg)";

    /* Gyroscope rings around the core: two great circles turning on
       different axes. Time is the orbit phase, so they slow with it. */
    var gp = still ? 0.6 : sc.phase;
    sc.gyros[0].style.transform = "rotateY(" + (gp * 34).toFixed(1) + "deg) rotateX(62deg)";
    sc.gyros[1].style.transform = "rotateX(" + (gp * -27).toFixed(1) + "deg) rotateY(58deg)";

    var P = PERSP, cx = sc.w * ORIGIN.x, cy = sc.h * ORIGIN.y;
    function project(p) {
      /* The system's lean, then the scene's perspective about its centre. */
      var w = rotX(rotY(p, ly), lx);
      var k = P / (P - w.z);
      return { x: cx + w.x * k, y: cy + w.y * k, z: w.z, k: k };
    }

    var core = null;
    for (var i = 0; i < sc.coins.length; i++) {
      var coin = sc.coins[i];
      if (coin.hidden) continue;
      var L = coin;
      var pos, spin, tilt;

      if (coin.isCore) {
        core = coin;
        pos = { x: 0, y: 0, z: 0 };
        spin = still ? -14 : Math.sin(tSec * 0.35) * 24 - 6;
        tilt = still ? 6 : 6 + Math.sin(tSec * 0.27 + 1.1) * 7;
      } else {
        var o = coin.ring.o;
        var theta = coin.theta0 + (still ? 0 : sc.phase * o.speed);
        pos = orbitPoint(o, coin.ring.R, theta);
        if (o.face === "swing") {
          /* Exchanges keep their names turned to the reader. */
          spin = still ? 0 : Math.sin(tSec * 0.5 + L.ph) * 28;
          tilt = -8 + (still ? 0 : Math.sin(tSec * 0.4 + L.ph) * 6);
        } else {
          /* Pairs spin freely as they travel. */
          spin = still ? L.ph / D2R : (L.ph / D2R + tSec * L.rate);
          tilt = 10 + (still ? 0 : Math.sin(tSec * 0.6 + L.ph) * 12);
        }
      }
      coin.pos = pos;

      if (coin.flip) {
        var fp = (tSec - coin.flip.t) / 0.9;
        if (fp >= 1 || still) coin.flip = null;
        else spin += 360 * easeInOutCubic(fp) * coin.flip.sign;
      }
      coin.lift = lerp(coin.lift, coin.tlift, 0.12);

      coin.el.style.transform =
        "translate3d(" + pos.x.toFixed(1) + "px," + pos.y.toFixed(1) + "px," + pos.z.toFixed(1) + "px)";
      var b = coin.body.style;
      b.setProperty("--eq-spec", (-Math.sin(spin * D2R) * 24).toFixed(1) + "%");
      b.setProperty("--eq-spin", spin.toFixed(2) + "deg");
      b.setProperty("--eq-tiltx", tilt.toFixed(2) + "deg");
      coin.el.style.setProperty("--eq-lift", coin.lift.toFixed(3));
      /* Depth cue: the far side of an orbit is darker. Applied as a
         brightness filter on the faces (see eq-fx.css), and only written
         when it moves enough to see, since each write repaints. */
      var dim = coin.isCore ? 1 : clamp(0.78 + pos.z / (sc.S || 1) * 0.9, 0.5, 1.08);
      if (Math.abs(dim - (coin.dim || 0)) > 0.02) {
        coin.dim = dim;
        coin.el.style.setProperty("--eq-dim", dim.toFixed(2));
      }
    }

    /* Links and packets, in screen space. Depth fades them: a link to an
       exchange on the far side of the orbit is dimmer than one on the near
       side, which is most of what makes the overlay read as 3D. */
    var c0 = project({ x: 0, y: 0, z: 0 });
    for (var j = 0; j < sc.linkEls.length; j++) {
      var le = sc.linkEls[j];
      var q = project(le.coin.pos);
      var depth = clamp(0.55 + le.coin.pos.z / (sc.S || 1) * 1.1, 0.18, 1);
      le.line.setAttribute("x1", c0.x.toFixed(1));
      le.line.setAttribute("y1", c0.y.toFixed(1));
      le.line.setAttribute("x2", q.x.toFixed(1));
      le.line.setAttribute("y2", q.y.toFixed(1));
      le.line.style.opacity = depth.toFixed(3);
      for (var n = 0; n < le.packets.length; n++) {
        var dot = le.packets[n];
        if (still) { dot.style.opacity = "0"; continue; }
        var u = (sc.phase * 0.55 + n / le.packets.length + j * 0.23) % 1;
        if (!le.inbound) u = 1 - u;
        /* Start a little outside the core and stop at the coin's edge. */
        var e = 0.14 + u * 0.72;
        dot.setAttribute("cx", (c0.x + (q.x - c0.x) * e).toFixed(1));
        dot.setAttribute("cy", (c0.y + (q.y - c0.y) * e).toFixed(1));
        dot.style.opacity = (depth * Math.sin(Math.PI * u)).toFixed(3);
      }
    }

    if (still) {
      for (var m = 0; m < sc.coins.length; m++) {
        if (sc.coins[m].flip || Math.abs(sc.coins[m].lift - sc.coins[m].tlift) > 0.004) return true;
      }
      return Math.abs(sc.leanX - sc.tLeanX) > 0.02 || Math.abs(sc.leanY - sc.tLeanY) > 0.02;
    }
    return true;
  }

  /* ==================================================================
     3. Pointer
     ================================================================== */

  /* ==================================================================
     4. Element effects
     ================================================================== */

  var spots = [];    // pointer sheen
  var tilts = [];    // 3D lean
  var mags = [];     // magnetic buttons
  var rails = [];    // scroll-linked progress
  var odos = [];     // count-up
  var scenes = [];   // the landing page's opening scene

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
     5. Visibility
     ================================================================== */

  var io = null;
  if ("IntersectionObserver" in window) {
    io = new IntersectionObserver(function (entries) {
      for (var i = 0; i < entries.length; i++) {
        var e = entries[i];
        var s = e.target.__eqScene;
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
     6. The loop
     ================================================================== */

  var running = false;
  var rafId = 0;
  var idleFrames = 0;
  var t0 = now();
  var tPrev = t0;

  function start() {
    idleFrames = 0;
    if (running || document.hidden) return;
    tPrev = now();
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
    /* Seconds since the previous frame, clamped so a backgrounded tab
       returning after ten seconds does not snap every coin a full turn
       forward. */
    var dt = clamp((t - tPrev) / 1000, 0, 0.05);
    tPrev = t;
    var still = reduced();
    var busy = false;

    /* --- opening scene --- */
    for (var i = 0; i < scenes.length; i++) {
      var sc = scenes[i];
      /* Disposed when the mount leaves the document *or* stops being
         rendered — hydration hides the server-rendered copy rather than
         removing it, so `isConnected` alone never goes false for it. */
      if (!sc.mount.isConnected || sc.mount.offsetParent === null) {
        disposeScene(sc); i--; continue;
      }
      if (!sc.visible) continue;
      if (frameScene(sc, tSec, dt, still)) busy = true;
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
     7. Scanning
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
    /* One mount, one scene. The element is rendered empty by the app and
       marked `data-eq-scene`, which is what keeps this out of Dioxus's
       way — see the contract at the top of the file. */
    var mounts = document.querySelectorAll("[data-eq-scene]");
    for (var i = 0; i < mounts.length; i++) {
      var mount = mounts[i];
      if (mount.__eqScene || mount.getAttribute("data-eq-scene-state")) continue;
      var sc = makeScene(mount);
      if (sc) scenes.push(sc);
    }

    // Decorative cursor tracking is intentionally not attached. Hover remains
    // available for real controls through their normal CSS states.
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
     8. Wiring
     ================================================================== */

  window.addEventListener("scroll", start, { passive: true });
  window.addEventListener("resize", function () {
    for (var i = 0; i < scenes.length; i++) scenes[i].rect = null;
    start();
  }, { passive: true });

  document.addEventListener("visibilitychange", function () {
    if (document.hidden) stop(); else start();
  });

  reduceQ.addEventListener
    ? reduceQ.addEventListener("change", function () { start(); })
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

    /* Observe `document.body`, not `#eq-main`.

       Hydration leaves the server-rendered tree in the document under a
       hidden wrapper and mounts a second copy alongside it, so there are
       two elements with id `eq-main` on the built page (measured).
       `getElementById` returns the first — the dead one — and an
       observer bound to it never sees a single mutation in the tree the
       user is actually looking at. Body is the only node guaranteed to
       contain whichever copy is live; the 1200ms throttle on
       mutation-driven scans is what keeps that affordable. */
    if (!document.body) return;
    var mo = new MutationObserver(function () { scanSoon(200, true); });
    mo.observe(document.body, { childList: true, subtree: true });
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
        scenes: scenes.length,
        coins: scenes.reduce(function (n, s) { return n + s.coins.length; }, 0),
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
