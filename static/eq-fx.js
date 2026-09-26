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
   scene, in one place, that is *about* the product: coins and a
   candlestick chip that slide into the opening of the landing page.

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
     Coins and a candlestick chip that slide into the top of the landing
     page. Built here rather than in the rsx! for three reasons: it is
     ~6 KB of SVG that nobody needs in the WASM bundle or in the SSR
     body, it is entirely decorative, and mounting it into an element the
     app renders empty is what keeps it out of Dioxus's diff.

     The discs are real CSS 3D cylinders — two faces and a milled rim of
     `RIM_SEGMENTS` strips — sharing ONE perspective that lives on
     `.eq-scene`. That shared space is the whole point: a nearer coin is
     genuinely larger, and the arrangement below can put a coin exactly
     on a candle at any depth by inverting the projection.

     Each coin is three nested elements, one transform each, so nothing
     fights anything: the outer holds depth and drift (written by the
     loop), the middle holds the entrance (a CSS animation), the inner
     holds the rotation (custom properties written by the loop).

     Three pieces to read in order: the material (`faceSvg`, `buildRim`),
     the arrangement (`FORMATIONS`, `seriesFor`, `buildTape`,
     `layoutScene`), and the motion (`COIN_MOTION` and the scene block of
     `frame`).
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

  /* The candlestick chip. Not a coin: a dark instrument face with three
     candles on it. It is the piece that makes the scene about trading
     rather than about owning tokens, which is the actual product. */
  function candleGroup() {
    var g = svgEl("g", { transform: "translate(100 100) scale(3.25) translate(-12 -12)" });
    var candles = [
      [6.2, 4.6, 19.4, 7.6, 15.4, "#5fe3b4"],
      [12.0, 3.2, 17.2, 6.2, 12.4, "#ff6b81"],
      [17.8, 7.0, 21.0, 9.6, 18.6, "#5fe3b4"]
    ];
    for (var i = 0; i < candles.length; i++) {
      var c = candles[i];
      g.appendChild(svgEl("path", {
        d: "M" + c[0] + " " + c[1] + "V" + c[2],
        stroke: c[5], "stroke-width": 1.1, "stroke-linecap": "round"
      }));
      g.appendChild(svgEl("rect", {
        x: c[0] - 1.7, y: c[3], width: 3.4, height: Math.max(1.2, c[4] - c[3]),
        rx: 0.7, fill: c[5]
      }));
    }
    return g;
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
  var RIM_SEGMENTS = 64;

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
    chart: { a: "#41627c", b: "#132433", c: "#03080e", rim: "#5fcfa4", glyph: null, ticker: "EQ" }
  };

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
      var t = svgEl("text", {
        x: 100, y: 100, "text-anchor": "middle", "dominant-baseline": "central",
        "font-family": '"IBM Plex Sans", system-ui, sans-serif',
        "font-weight": "700",
        "font-size": pal.ticker.length > 3 ? 40 : 52,
        "letter-spacing": "2",
        fill: pal.glyph || "#8de3bb", "fill-opacity": "0.92"
      });
      t.textContent = pal.ticker;
      svg.appendChild(t);
    } else if (kind === "chart") {
      svg.appendChild(candleGroup());
    } else {
      svg.appendChild(glyphGroup(kind === "usdc" ? "usd" : kind, pal.glyph));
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
  function buildRim(kind) {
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

  function buildCoin(kind, uid) {
    var body = document.createElement("div");
    body.className = "eq-coin__body";

    var front = document.createElement("div");
    front.className = "eq-coin__face eq-coin__face--front";
    front.appendChild(faceSvg(kind, uid, false));

    var back = document.createElement("div");
    back.className = "eq-coin__face eq-coin__face--back";
    back.appendChild(faceSvg(kind, uid, true));

    body.appendChild(buildRim(kind));
    body.appendChild(front);
    body.appendChild(back);
    return body;
  }

  /* ==================================================================
     The arrangement: a price series, and the coins are its marks
     ------------------------------------------------------------------
     The coins used to orbit on independent circles. That is a pretty
     screensaver and it says nothing — five tokens drifting in a void is
     the stock illustration for "crypto", not for what this product
     does. They are plotted now: a candle tape runs across the scene and
     each coin sits exactly on the CLOSE of one of its candles, at its
     own depth, largest and nearest at the right. The scene reads
     left-to-right as a series, which is the shape of every instrument
     anyone here has ever looked at.

     The walk deliberately is NOT a line going up. It rises, gives back,
     rises again and closes below its high. A hero that promises a chart
     going up is the exact claim this product refuses to make (see the
     positioning work in the copy audit), and a mixed walk is also just
     more convincing — a monotone ramp reads as a logo, not as a market.

     GEOMETRY. The scene is one shared perspective, so a coin's position
     on SCREEN is not where CSS put it: perspective projects it away from
     `perspective-origin` by P / (P - z). Placing a coin at "62% of the
     scene" therefore does not put it on the tape unless it happens to
     sit at z = 0. So the tables below give where each coin must APPEAR
     — a fraction of the scene box, and a width in final screen pixels —
     and `layoutScene` inverts the projection to find the CSS values
     that land there. Same trick on the tape itself, which is pushed to
     z = TAPE_Z (behind every coin, so no candle can paint over one) and
     pre-scaled by exactly the amount the projection is about to shrink
     it, so it still maps 1:1 to the scene box.

     PERSP and ORIGIN must agree with `perspective` / `perspective-origin`
     on `.eq-scene` in eq-fx.css. They are the one duplicated pair of
     numbers in the file; changing one without the other silently slides
     every coin off the tape. */
  var PERSP = 1150;
  var ORIGIN = { x: 0.64, y: 0.42 };
  var TAPE_Z = -420;

  /* Positions and sizes live HERE now, not in eq-fx.css.

     That reverses the earlier rule, and deliberately: an inline custom
     property beats any stylesheet rule that is not `!important`, which
     is why an earlier pass that wrote layout from JS silently killed
     every breakpoint. The fix then was to move layout to CSS. It cannot
     stay there now, because the correct CSS position depends on the
     coin's depth and on the size of the scene box, and CSS cannot invert
     a perspective projection. So JS owns layout completely — including
     the breakpoints, which is what `FORMATIONS` is — and `layoutScene`
     re-runs on every resize. One owner, either way; the bug was two. */
  var FORMATIONS = [
    /* max: the widest viewport this formation applies to.
       x0/x1: the tape's span across the scene box.
       n: candles. marks: which candles carry a coin.
       y: the close of that candle, as a fraction of the scene box.
       w: the coin's width in FINAL screen pixels. z: its depth. */
    { max: 99999, x0: 0.495, x1: 0.955, n: 32, wick: 0.032, noise: 0.028,
      marks: [
        { k: "eth",   i: 3,  y: 0.690, w:  76, z: -300 },
        { k: "usdc",  i: 10, y: 0.505, w:  88, z: -170 },
        { k: "sol",   i: 16, y: 0.625, w: 104, z:  -30 },
        { k: "btc",   i: 23, y: 0.290, w: 134, z:  110 },
        { k: "chart", i: 28, y: 0.475, w: 112, z:  200 }
      ] },
    { max: 1240, x0: 0.475, x1: 0.975, n: 26, wick: 0.034, noise: 0.030,
      marks: [
        { k: "eth",   i: 2,  y: 0.690, w:  64, z: -300 },
        { k: "usdc",  i: 8,  y: 0.505, w:  74, z: -170 },
        { k: "sol",   i: 13, y: 0.625, w:  88, z:  -30 },
        { k: "btc",   i: 19, y: 0.295, w: 114, z:  110 },
        { k: "chart", i: 24, y: 0.480, w:  94, z:  200 }
      ] },
    /* Narrow: the scene is a band under the copy, so the tape runs the
       full width and the two furthest coins are dropped — at this size
       they were four millimetres of blurred colour and read as dirt on
       the screen. The candles stay: they are what makes the band read as
       an instrument rather than as leftover space. */
    { max: 991, x0: 0.045, x1: 0.955, n: 22, wick: 0.050, noise: 0.044,
      marks: [
        { k: "sol",   i: 4,  y: 0.700, w:  84, z: -150 },
        { k: "btc",   i: 12, y: 0.300, w: 112, z:   60 },
        { k: "chart", i: 19, y: 0.545, w:  92, z:  170 }
      ] },
    { max: 560, x0: 0.055, x1: 0.945, n: 16, wick: 0.055, noise: 0.048,
      marks: [
        { k: "sol",   i: 3,  y: 0.700, w:  68, z: -150 },
        { k: "btc",   i: 8,  y: 0.310, w:  94, z:   60 },
        { k: "chart", i: 13, y: 0.550, w:  76, z:  170 }
      ] }
  ];

  /* Motion, per token. What is left after the orbits: the coin holds its
     mark and breathes around it. `sway`/`heave` are amplitudes in final
     screen pixels and `push` is a swing in depth, all small enough that
     the series never stops being legible as a series; `spin` is the
     continuous turn about Y that carries the face through edge-on to
     show the milled rim, and `rock` an oscillation about X around the
     resting angle `ax`.

     Neither axis completes a revolution, and that is the whole reason
     the arrangement survives. Y used to spin continuously, on the
     argument that a turn is what shows the milled rim off. It does — and
     it also carries the face through edge-on twice per turn, where a
     coin is a sliver you cannot identify. With five of them turning at
     unrelated rates, the odds that all five are readable in any given
     glance are poor, and a hero is mostly seen as a still. So Y swings
     instead, `yaw` degrees either side of the resting angle `at`. At
     52-60° the coin still turns far enough to open its rim right up and
     never reaches the 90° where it disappears; the EQ chip swings least
     because it is the one face with something to read on it.

     A throw still spins a coin all the way over and it settles back into
     the swing, so nothing was lost at the one moment the reader is
     looking at a single coin on purpose. */
  var COIN_MOTION = {
    btc:   { yaw: 52, wy: 0.20, rock:  7, at: -16, ax:  5, sway: 11, heave: 13, push: 40,
             ws: 0.29, wh: 0.42, wp: 0.23, wt: 0.35, ph: 0.0, d: 180, fx:  90, fy:  120 },
    sol:   { yaw: 58, wy: 0.15, rock:  8, at:  14, ax: -5, sway: 13, heave: 11, push: 46,
             ws: 0.24, wh: 0.33, wp: 0.31, wt: 0.52, ph: 1.7, d: 120, fx:  70, fy:  150 },
    /* The EQ chip turns at a third of the rate of the tokens, and it is
       the one that matters: it is the last mark in the series, the
       nearest object in the scene, and the only face carrying something
       a reader has not seen a thousand times. A coin passes through
       edge-on twice a revolution and an edge-on disc is an
       unidentifiable sliver — fine for a token whose colour alone names
       it, useless for the piece that is supposed to be read. */
    chart: { yaw: 26, wy: 0.13, rock:  5, at:   8, ax:  7, sway:  9, heave: 15, push: 34,
             ws: 0.36, wh: 0.27, wp: 0.19, wt: 0.44, ph: 3.1, d: 260, fx: -60, fy:  140 },
    eth:   { yaw: 60, wy: 0.23, rock:  9, at:  18, ax: -6, sway: 14, heave: 10, push: 52,
             ws: 0.33, wh: 0.49, wp: 0.27, wt: 0.61, ph: 4.4, d:  60, fx:  60, fy: -110 },
    usdc:  { yaw: 55, wy: 0.18, rock:  9, at: -20, ax:  4, sway: 12, heave: 12, push: 48,
             ws: 0.21, wh: 0.37, wp: 0.35, wt: 0.29, ph: 5.6, d:  20, fx:  80, fy:  -90 }
  };

  /* Build order. Left to right along the series, so the entrance
     staggers the way the eye reads the tape. Every coin is built; the
     narrow formations simply do not mark all of them, and `layoutScene`
     hides the ones with no candle. */
  var ORDER = ["eth", "usdc", "sol", "btc", "chart"];

  /* ---- The signal ---------------------------------------------------
     The scene runs one repeating sequence, and it is the product in
     miniature: a signal runs along the price line, and every mark it
     reaches acts on it. Each coin jumps and turns over as the pulse
     arrives, alternating between turning sideways (`y`) and end over
     end (`x`) so the wave does not look like five copies of one move,
     and leaves a ripple on the tape behind it. The EQ chip is the last
     mark and the one that answers loudest: a higher jump, a mint ripple
     and a flash on the last-price line.

     Times are in seconds. The first run waits for the entrance to land;
     after that the cycle leaves a few quiet seconds between runs, which
     is what keeps it an event rather than a screensaver. */
  var SIGNAL = { intro: 2.4, travel: 3.4, cycle: 7.5, seg: 90, hop: 1.05 };
  var FLIP_AXIS = { eth: "y", usdc: "x", sol: "y", btc: "x", chart: "x" };

  function easeInOutCubic(p) {
    return p < 0.5 ? 4 * p * p * p : 1 - Math.pow(-2 * p + 2, 3) / 2;
  }

  /* Runs once per frame per visible scene, before the coins are written:
     ticks the live last candle, moves the pulse, lights the candles it
     passes, and starts a coin's hop the moment the pulse reaches it. */
  function runSignal(sc, tSec, dt, still) {
    var T = sc.tape && sc.tape.__eq;
    if (!T) return;
    if (sc.sig0 == null) sc.sig0 = tSec + SIGNAL.intro;

    /* The live candle. The last bar has no coin on it, so it is free to
       tick the way the chart above it does: its close wanders on three
       non-commensurate waves and the dashed last-price line follows. */
    var lc = T.candles[T.candles.length - 1];
    if (!still) {
      var b = lc.bar;
      var wig = (Math.sin(tSec * 2.3) * 0.6 + Math.sin(tSec * 5.1 + 1.3) * 0.25 +
                 Math.sin(tSec * 0.7 + 0.4) * 0.5) * T.noise * 0.9;
      var c = b.c + wig;
      var topY = Math.min(b.o, c) * T.h, botY = Math.max(b.o, c) * T.h;
      lc.body.setAttribute("y", topY.toFixed(1));
      lc.body.setAttribute("height", Math.max(1.5, botY - topY).toFixed(1));
      lc.wick.setAttribute("y1", Math.min(b.hi * T.h, topY - 2).toFixed(1));
      lc.wick.setAttribute("y2", Math.max(b.lo * T.h, botY + 2).toFixed(1));
      /* SVG y grows downward: a close above the open is the smaller y. */
      var upNow = c <= b.o;
      if (upNow !== lc.up) {
        lc.up = upNow;
        var dest = sc.tape.querySelector(upNow ? ".eq-tape__up" : ".eq-tape__dn");
        if (dest) dest.appendChild(lc.g);
      }
      var ly = (c * T.h).toFixed(1);
      T.lastLine.setAttribute("y1", ly);
      T.lastLine.setAttribute("y2", ly);
    }

    var local = tSec - sc.sig0;
    var cyc = Math.floor(local / SIGNAL.cycle);
    var p = (local - cyc * SIGNAL.cycle) / SIGNAL.travel;
    var headX = -Infinity;

    if (still || local < 0 || !T.len || p > 1) {
      T.pulse.style.opacity = "0";
      T.head.style.opacity = "0";
      T.halo.style.opacity = "0";
      if (!still && local >= 0 && p > 1) headX = Infinity;
    } else {
      var at = p * T.len;
      var pt = T.pulse.getPointAtLength(at);
      headX = pt.x;
      var fade = clamp(Math.min(p * 10, (1 - p) * 10), 0, 1);
      T.pulse.style.strokeDasharray = SIGNAL.seg + " " + (T.len + SIGNAL.seg);
      T.pulse.style.strokeDashoffset = (SIGNAL.seg - at).toFixed(1);
      T.pulse.style.opacity = fade.toFixed(3);
      T.head.setAttribute("cx", pt.x.toFixed(1));
      T.head.setAttribute("cy", pt.y.toFixed(1));
      T.halo.setAttribute("cx", pt.x.toFixed(1));
      T.halo.setAttribute("cy", pt.y.toFixed(1));
      T.head.style.opacity = fade.toFixed(3);
      T.halo.style.opacity = fade.toFixed(3);
    }

    /* Candles light as the head passes and cool off behind it, which is
       what makes the pulse read as travelling THROUGH the series. */
    var cool = Math.exp(-dt * 1.9);
    for (var i = 0; i < T.candles.length; i++) {
      var cd = T.candles[i];
      if (headX >= cd.x && cd.lit !== cyc && headX !== Infinity) { cd.lit = cyc; cd.heat = 1; }
      else cd.heat *= cool;
      if (cd.heat < 0.004) cd.heat = 0;
      if (Math.abs(cd.heat - cd.shown) < 0.01) continue;
      cd.shown = cd.heat;
      cd.body.style.fillOpacity = (0.30 + 0.62 * cd.heat).toFixed(3);
      cd.wick.style.strokeOpacity = (0.42 + 0.52 * cd.heat).toFixed(3);
    }

    if (still || headX === -Infinity) return;
    for (var j = 0; j < sc.coins.length; j++) {
      var coin = sc.coins[j];
      if (!coin.mark || coin.hopCyc === cyc || headX < coin.ax) continue;
      coin.hopCyc = cyc;
      /* A pulse that already passed (a tab returning mid-cycle) marks
         the coin as done without a late jump. */
      if (headX === Infinity || coin.drag) continue;
      coin.hop = { t: tSec, sign: cyc % 2 ? -1 : 1 };
      var mint = coin.k === "chart";
      spawnRing(sc.tape, coin.ax, coin.ay, coin.mark.w * (mint ? 0.5 : 0.42), mint);
      if (mint) {
        var ll = T.lastLine;
        ll.classList.remove("is-flash");
        ll.getBoundingClientRect();
        ll.classList.add("is-flash");
      }
    }
  }

  function formationFor(w) {
    var f = FORMATIONS[0];
    for (var i = 0; i < FORMATIONS.length; i++) {
      if (w <= FORMATIONS[i].max && FORMATIONS[i].max <= f.max) f = FORMATIONS[i];
    }
    return f;
  }

  /* The series itself. A fixed seed, so the tape is the same shape on
     every load and on every render of the page — a hero that reshuffles
     its own chart on reload is a hero nobody trusts twice.

     The walk is built by interpolating between the marked closes and
     adding noise that is forced to ZERO at every mark (the `sin(pi t)`
     envelope), which is what guarantees a coin sits exactly on its own
     candle's close however the noise falls. */
  function seriesFor(f) {
    var seed = 0x5eed;
    function rnd() { seed = (seed * 1103515245 + 12345) & 0x7fffffff; return seed / 0x7fffffff; }
    var closes = new Array(f.n);
    var m = f.marks;
    for (var i = 0; i < f.n; i++) {
      /* Which pair of marks this candle falls between, extended flat
         past the ends so the tape does not fly off before the first
         coin or after the last. */
      var a = m[0], b = m[m.length - 1], j;
      for (j = 0; j < m.length - 1; j++) {
        if (i >= m[j].i && i <= m[j + 1].i) { a = m[j]; b = m[j + 1]; break; }
      }
      if (i < m[0].i) { a = b = m[0]; }
      else if (i > m[m.length - 1].i) { a = b = m[m.length - 1]; }
      var span = b.i - a.i;
      var t = span ? (i - a.i) / span : 0;
      var base = a.y + (b.y - a.y) * t;
      var env = span ? Math.sin(Math.PI * t) : 0;
      closes[i] = base + (rnd() - 0.5) * 2 * f.noise * env;
    }
    var bars = [];
    for (i = 0; i < f.n; i++) {
      var o = i ? closes[i - 1] : closes[0] + f.noise * 0.6;
      var c = closes[i];
      /* SVG y grows downward and price does not, so a candle is UP when
         its close is the SMALLER number. Getting this backwards paints a
         tape where every green bar falls. */
      var up = c <= o;
      var hi = Math.min(o, c) - rnd() * f.wick;
      var lo = Math.max(o, c) + rnd() * f.wick;
      bars.push({ o: o, c: c, hi: hi, lo: lo, up: up });
    }
    return bars;
  }

  /* The tape, drawn in CSS pixels.

     Sized to the scene box and pushed back to TAPE_Z with a compensating
     scale about the same origin the perspective uses, so one user unit
     is one screen pixel after projection. That is why stroke widths here
     can be authored as the widths they will actually have.

     It is a sibling of the coins, not an ancestor, so it is allowed the
     `opacity` that everything between `.eq-scene` and `.eq-coin__body`
     is forbidden. */
  function buildTape(w, h, f) {
    var svg = svgEl("svg", {
      class: "eq-scene__tape", viewBox: "0 0 " + w + " " + h,
      width: w, height: h, "aria-hidden": "true", focusable: "false"
    });
    var k = PERSP / (PERSP - TAPE_Z);
    svg.style.transform = "translateZ(" + TAPE_Z + "px) scale(" + (1 / k).toFixed(5) + ")";
    svg.style.transformOrigin = (ORIGIN.x * 100) + "% " + (ORIGIN.y * 100) + "%";

    var bars = seriesFor(f);
    var x0 = f.x0 * w, x1 = f.x1 * w;
    var step = bars.length > 1 ? (x1 - x0) / (bars.length - 1) : 0;
    var bw = Math.max(3, step * 0.52);

    /* Price rules, on the levels the series actually turns at rather
       than on an even grid: an evenly tiled line field is the most
       recognisable generated-background signature there is, and levels
       are what a trader would have drawn anyway. */
    var g = svgEl("g", { class: "eq-tape__grid" });
    var levels = [f.marks[0].y, f.marks[f.marks.length - 1].y];
    for (var i = 1; i < f.marks.length - 1; i++) levels.push(f.marks[i].y);
    for (i = 0; i < levels.length; i++) {
      g.appendChild(svgEl("line", {
        x1: x0 - step, y1: (levels[i] * h).toFixed(1),
        x2: Math.min(w, x1 + step * 1.6), y2: (levels[i] * h).toFixed(1)
      }));
    }
    svg.appendChild(g);

    /* The last close, dashed all the way out to the edge — the one line
       every trading screen has. It follows the live last candle below. */
    var last = bars[bars.length - 1].c * h;
    var lastLine = svgEl("line", {
      class: "eq-tape__last", x1: x0 - step, y1: last.toFixed(1), x2: w, y2: last.toFixed(1)
    });
    svg.appendChild(lastLine);

    /* Every candle is its own group, so the signal pulse can light the
       one it is passing without touching the rest. */
    var up = svgEl("g", { class: "eq-tape__up" });
    var dn = svgEl("g", { class: "eq-tape__dn" });
    var candles = [];
    for (i = 0; i < bars.length; i++) {
      var b = bars[i];
      var x = x0 + step * i;
      var cg = svgEl("g", {});
      var wickEl = svgEl("line", {
        x1: x.toFixed(1), y1: (b.hi * h).toFixed(1),
        x2: x.toFixed(1), y2: (b.lo * h).toFixed(1)
      });
      var top = Math.min(b.o, b.c) * h;
      var bodyEl = svgEl("rect", {
        x: (x - bw / 2).toFixed(1), y: top.toFixed(1),
        width: bw.toFixed(1),
        height: Math.max(1.5, Math.abs(b.c - b.o) * h).toFixed(1)
      });
      cg.appendChild(wickEl);
      cg.appendChild(bodyEl);
      (b.up ? up : dn).appendChild(cg);
      candles.push({ x: x, bar: b, g: cg, wick: wickEl, body: bodyEl, up: b.up, heat: 0, shown: -1 });
    }
    svg.appendChild(dn);
    svg.appendChild(up);

    /* The price line through every close, and the signal that travels it.
       The pulse is a short dash of the same path; the head is a bright
       point with a soft halo, drawn as two circles rather than with an
       SVG filter so a moving element never costs a filter repaint. */
    var d = "";
    for (i = 0; i < bars.length; i++) {
      d += (i ? "L" : "M") + (x0 + step * i).toFixed(1) + " " + (bars[i].c * h).toFixed(1);
    }
    svg.appendChild(svgEl("path", { class: "eq-tape__line", d: d }));
    var pulse = svgEl("path", { class: "eq-tape__pulse", d: d });
    svg.appendChild(pulse);
    var halo = svgEl("circle", { class: "eq-tape__halo", r: 16, cx: -99, cy: -99 });
    var head = svgEl("circle", { class: "eq-tape__head", r: 3.2, cx: -99, cy: -99 });
    svg.appendChild(halo);
    svg.appendChild(head);
    var rings = svgEl("g", { class: "eq-tape__rings" });
    svg.appendChild(rings);

    var len = 0;
    try { len = pulse.getTotalLength(); } catch (e) { len = 0; }

    svg.__eq = {
      h: h, candles: candles, lastLine: lastLine, pulse: pulse, head: head,
      halo: halo, rings: rings, len: len, step: step, bw: bw,
      noise: f.noise
    };
    return svg;
  }

  /* A ripple on the tape where a coin takes off. It lives in the tape —
     behind every coin — so it reads as the chart reacting to the mark
     rather than as a halo stuck to the coin. Removed when it finishes. */
  function spawnRing(tape, x, y, size, mint) {
    if (!tape || !tape.__eq) return;
    var c = svgEl("circle", {
      class: "eq-tape__ring" + (mint ? " eq-tape__ring--mint" : ""),
      cx: x.toFixed(1), cy: y.toFixed(1), r: size.toFixed(1)
    });
    c.addEventListener("animationend", function () {
      if (c.parentNode) c.parentNode.removeChild(c);
    });
    tape.__eq.rings.appendChild(c);
  }

  /* Invert the projection: given where a coin must APPEAR and how big it
     must appear, work out what CSS has to say. */
  function layoutScene(sc) {
    /* Measure `.eq-scene`, NOT the mount. They are the same box on wide
       viewports — both `inset: 0` — and they are emphatically not below
       992px, where the scene becomes a short band at the foot of a
       section several times its height. Measuring the mount there sized
       the tape to the whole section and placed every coin in section
       coordinates inside a band that starts most of the way down it, so
       the entire arrangement was laid out below the fold of its own
       container. The perspective origin is a percentage of the same
       element, which is the other reason it has to be this one. */
    var r = sc.wrap.getBoundingClientRect();
    if (!r.width || !r.height) return;
    var f = formationFor(window.innerWidth);
    if (sc.tape && (sc.tapeW !== r.width || sc.tapeH !== r.height || sc.form !== f)) {
      sc.wrap.removeChild(sc.tape);
      sc.tape = null;
    }
    if (!sc.tape) {
      sc.tape = buildTape(Math.round(r.width), Math.round(r.height), f);
      sc.wrap.insertBefore(sc.tape, sc.wrap.firstChild);
      sc.tapeW = r.width; sc.tapeH = r.height;
    }
    sc.form = f;

    var ox = ORIGIN.x * r.width, oy = ORIGIN.y * r.height;
    var x0 = f.x0 * r.width, x1 = f.x1 * r.width;
    var step = f.n > 1 ? (x1 - x0) / (f.n - 1) : 0;

    for (var i = 0; i < sc.coins.length; i++) {
      var coin = sc.coins[i];
      var mark = null;
      for (var j = 0; j < f.marks.length; j++) if (f.marks[j].k === coin.k) mark = f.marks[j];
      if (!mark) { coin.el.style.display = "none"; coin.mark = null; continue; }
      coin.el.style.display = "";
      coin.mark = mark;
      coin.z = mark.z;
      /* P / (P - z): how much the projection is about to magnify this
         depth. Everything the composition asks for is in screen pixels
         and gets divided by it — position offset from the vanishing
         point, size, and the drift amplitudes in the loop. */
      coin.k3 = PERSP / (PERSP - mark.z);
      var ax = x0 + step * mark.i, ay = mark.y * r.height;
      /* Where the coin sits in TAPE coordinates: the pulse triggers the
         hop when it reaches this x, and the ripple is drawn here. */
      coin.ax = ax; coin.ay = ay;
      var cw = mark.w / coin.k3;
      var st = coin.el.style;
      st.setProperty("--eq-cx", (ox + (ax - ox) / coin.k3).toFixed(2) + "px");
      st.setProperty("--eq-cy", (oy + (ay - oy) / coin.k3).toFixed(2) + "px");
      st.setProperty("--eq-cw", cw.toFixed(2) + "px");
    }
  }

  /* ---- Grab and spin ------------------------------------------------
     The one thing the old scene could not do: answer. A coin can now be
     picked up and thrown, and it keeps spinning with the momentum you
     gave it before settling back to its idle rate.

     Deliberately pointer-only. The scene is decorative and `aria-hidden`,
     nothing here is focusable, and no information lives on the back that
     is not already on the front — so this is a toy, not a control, and
     it owes nobody a keyboard path. On coarse pointers the CSS keeps
     `pointer-events: none` so a drag over the hero still scrolls the
     page instead of being swallowed by a coin. */
  function attachCoinDrag(coin) {
    var el = coin.el;

    el.addEventListener("pointerdown", function (ev) {
      if (!fine() || ev.button !== 0) return;
      ev.preventDefault();
      try { el.setPointerCapture(ev.pointerId); } catch (e) { /* not fatal */ }
      coin.drag = {
        id: ev.pointerId, x: ev.clientX, y: ev.clientY,
        spin0: coin.spin, tumb0: coin.tumb, moved: 0, last: 0, lastT: 0
      };
      coin.vel = 0;
      coin.tvel = 0;
      el.classList.add("is-grabbed");
      start();
    });

    el.addEventListener("pointermove", function (ev) {
      var d = coin.drag;
      if (!d || ev.pointerId !== d.id) return;
      var dx = ev.clientX - d.x;
      var dy = ev.clientY - d.y;
      d.moved = Math.max(d.moved, Math.abs(dx), Math.abs(dy));
      /* Both axes: drag across to turn the coin, drag up and down to
         tip it. 0.6 deg per pixel puts a full revolution at about 600px
         of travel, roughly the width the coin has to move in. */
      var nextS = d.spin0 + dx * 0.6;
      var nextT = d.tumb0 - dy * 0.6;
      d.last = nextS - coin.spin;
      d.lastT = nextT - coin.tumb;
      coin.spin = nextS;
      coin.tumb = nextT;
      start();
    });

    function release(ev) {
      var d = coin.drag;
      if (!d || (ev && ev.pointerId !== d.id)) return;
      coin.drag = null;
      el.classList.remove("is-grabbed");
      /* A tap that never moved is a flick: give it a shove so the coin
         turns over and shows its reverse. */
      if (d.moved < 5) {
        /* A tap that never moved is a flick: shove it hard enough to
           turn over and show its reverse. */
        coin.vel = 26;
        coin.tvel = 0;
      } else {
        coin.vel = clamp(d.last, -34, 34);
        coin.tvel = clamp(d.lastT, -18, 18);
        /* Both throws are nudges to an oscillation, not free spins: hand
           back where the coin was left AS AN OFFSET from the angle its
           idle swing wants, and the decay carries it home. Setting the
           angle itself instead makes the coin jump the moment the loop
           next writes the swing. */
        coin.yoff = coin.spin - coin.swing;
        coin.toff = coin.tumb - coin.rock;
      }
      if (reduced()) { coin.vel = 0; coin.tvel = 0; }
      start();
    }
    el.addEventListener("pointerup", release);
    el.addEventListener("pointercancel", release);

    el.addEventListener("pointerenter", function () { coin.tlift = 1; start(); }, { passive: true });
    el.addEventListener("pointerleave", function () { coin.tlift = 0; start(); }, { passive: true });
  }

  function makeScene(mount) {
    if (mount.__eqScene) return mount.__eqScene;

    /* Skip a mount that is not being rendered.

       The app ships prerendered HTML and then hydrates a second copy of
       the tree over it; until hydration finishes BOTH are in the
       document, and afterwards the server-rendered one is left in place
       under a `display: none` wrapper. Measured on the built page: two
       `.home-page` roots, so an unguarded scan built the whole scene
       twice and left five coins animating inside a hidden subtree. A
       later scan picks up the live mount once it is rendered. */
    if (mount.offsetParent === null) return null;

    var uid = "eqs" + (scenes.length + 1) + "-";

    var wrap = document.createElement("div");
    wrap.className = "eq-scene";
    wrap.setAttribute("aria-hidden", "true");

    /* No lamp. There used to be a `.eq-scene__lamp` here — a soft glow
       parked deep in Z so the shading "had a cause you can see". On the
       page it read as a grey smudge sitting on the ground of the
       section, which is the opposite of what a light does: a light is
       known by what it lands on. The direction now lives in `KEY` and
       every gradient on every coin, and the rim shading, are built from
       it, so the objects agree about where the source is without the
       source being an object. */

    var coins = [];
    for (var i = 0; i < ORDER.length; i++) {
      var kind = ORDER[i];
      var L = COIN_MOTION[kind];
      var outer = document.createElement("div");
      outer.className = "eq-coin eq-coin--" + kind;
      outer.style.cssText =
        "--eq-fx:" + L.fx + "px;--eq-fy:" + L.fy + "px;" +
        "--eq-cd:" + L.d + "ms";
      var mid = document.createElement("div");
      mid.className = "eq-coin__in";
      /* Exactly three elements deep: parallax, entrance, rotation. There
         was a fourth wrapper here for the idle bob; the bob is part of
         the drift now, and an element with the default
         `transform-style: flat` sitting in this chain would collapse the
         scene's perspective before it ever reached the coin. */
      var body = buildCoin(kind, uid + i + "-");
      mid.appendChild(body);
      outer.appendChild(mid);
      wrap.appendChild(outer);

      var coin = {
        el: outer, body: body, k: kind, L: L,
        /* Filled by `layoutScene`, which is the only thing that knows
           how big the scene is and therefore where this coin's candle
           is: `mark` (its place in the series), `z`, and `k3` (the
           projection factor at that depth). */
        mark: null, z: 0, k3: 1,
        /* Degrees. `spin` is the continuous turn about Y and `rate` its
           speed in deg/sec. `tumb` is the angle about X, made of `rock`
           (an oscillation around the resting angle) plus `toff`
           (whatever the reader last threw, decaying back to zero).
           `vel`/`tvel` are the momentum from a throw. */
        spin: L.at, swing: L.at, yoff: 0, vel: 0,
        /* The signal's jump: `hop` is {t, sign} while one is running and
           `hopCyc` the last cycle that triggered one. `ax`/`ay` are where
           the coin sits in tape coordinates (set by `layoutScene`). */
        hop: null, hopCyc: -1, ax: 0, ay: 0,
        tumb: L.ax, rock: L.ax, toff: 0, tvel: 0,
        lift: 0, tlift: 0,
        drag: null
      };
      attachCoinDrag(coin);
      coins.push(coin);
    }

    mount.appendChild(wrap);
    mount.setAttribute("data-eq-scene-state", "live");

    var sc = {
      mount: mount, wrap: wrap, tape: null, coins: coins,
      tapeW: 0, tapeH: 0, form: null,
      px: 0, py: 0, rect: null, visible: false
    };
    mount.__eqScene = sc;
    /* Position before the entrance is allowed to start: the coins have
       to be on their candles in the frame the animation reads its
       from-state from, or the first one arrives at the wrong place. */
    layoutScene(sc);
    if (io) io.observe(mount);
    /* The class is what starts the entrance, and it is added on the next
       frame rather than inline: the elements have to be in the document
       with their from-state applied before the animation is allowed to
       run, or the first coin jumps straight to its resting place. */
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

      /* A dropped rect means the viewport changed, and the whole
         arrangement is derived from the size of the scene box — where
         each candle falls, and therefore where each coin has to be put
         for the projection to land it on one. So a relayout is not an
         optimisation here, it is the only thing keeping the coins on
         the tape. */
      if (!sc.rect) {
        layoutScene(sc);
        sc.rect = sc.mount.getBoundingClientRect();
      }
      var rect = sc.rect;
      if (!rect.width || !rect.height) { sc.rect = null; continue; }

      /* The opening art is intentionally static with respect to the
         mouse. It frames the product instead of behaving like a cursor
         toy — and it is a chart now, which is a thing you read, not a
         thing that follows you around. */
      var scrolled = clamp(-rect.top / Math.max(1, rect.height), -0.4, 1.2);

      runSignal(sc, tSec, dt, still);

      for (var c = 0; c < sc.coins.length; c++) {
        var coin = sc.coins[c];
        var L = coin.L;
        if (!coin.mark) continue;

        /* Breathing, not orbiting. The coin holds its close and moves a
           little around it — a sway across, a heave up and down and a
           slow swing in depth, all on non-commensurate periods so the
           row never falls into step. The amplitudes are in FINAL screen
           pixels, so they are divided by the projection factor at this
           coin's depth; without that the far coins drift visibly less
           than the near ones and the row shears. */
        var sway = 0, heave = 0, push = 0;
        if (!still) {
          sway  = Math.sin(tSec * L.ws + L.ph) * L.sway;
          heave = Math.sin(tSec * L.wh + L.ph * 1.7) * L.heave;
          push  = Math.sin(tSec * L.wp + L.ph * 0.6) * L.push;
        }

        var x = sway / coin.k3;
        /* Scroll parallax: as the section leaves, the near coins ride up
           faster than the far ones, so the depth stays legible on a
           phone where there is no pointer to show it with. */
        /* The signal's jump: a ballistic arc up and toward the viewer,
           with one full turn over the same second, eased so it leaves
           and lands slowly and turns fastest at the top. */
        var hopY = 0, hopZ = 0, hopK = 0, hopSpin = 0, hopTumb = 0;
        if (coin.hop) {
          var hp = (tSec - coin.hop.t) / SIGNAL.hop;
          if (hp >= 1 || coin.drag || still) {
            coin.hop = null;
          } else {
            var arc = 4 * hp * (1 - hp);
            hopY = arc * coin.mark.w * (coin.k === "chart" ? 0.62 : 0.46);
            hopZ = arc * 70;
            hopK = arc;
            var turn = 360 * easeInOutCubic(hp) * coin.hop.sign;
            if (FLIP_AXIS[coin.k] === "x") hopTumb = turn; else hopSpin = turn;
          }
        }
        var y = (heave - hopY - scrolled * coin.k3 * 70) / coin.k3;
        /* The coin's real depth in the shared space. `layoutScene` has
           already divided its position and size by the projection factor
           at this z, so applying it here is what puts the coin back
           exactly on its candle — at the size the composition asked for,
           in front of everything further away. Leaving it out (or having
           a stylesheet reset this transform) leaves the compensation
           applied with nothing to compensate for, and the whole row
           slides toward the vanishing point. */
        var z = coin.z + push + hopZ;

        coin.el.style.transform =
          "translate3d(" + x.toFixed(1) + "px," + y.toFixed(1) + "px," + z.toFixed(1) + "px)";

        /* Rotation. The two axes are deliberately different KINDS of
           motion, not just different rates: Y spins continuously, which
           is the coin-like one and what carries the face round through
           edge-on twice a revolution to show the milled rim off; X only
           rocks around the resting angle, which keeps every coin
           readable as itself.

           A throw adds a decaying offset on top of both, so the reader
           can always override the idle motion and it always settles. */
        if (!coin.drag) {
          if (!still) {
            /* Both axes are the same shape now: a resting oscillation
               plus whatever the reader last threw, decaying back into
               it. The throw is what still lets a coin turn all the way
               over; the swing is what it always comes home to. */
            coin.swing = L.at + Math.sin(tSec * L.wy + L.ph) * L.yaw;
            coin.spin = coin.swing + coin.yoff;
            coin.yoff += coin.vel;
            coin.yoff *= 0.965;

            coin.rock = L.ax + Math.sin(tSec * L.wt + L.ph * 1.3) * L.rock;
            coin.tumb = coin.rock + coin.toff;
            coin.toff += coin.tvel;
            coin.toff *= 0.94;
          }
          coin.vel *= 0.955;
          coin.tvel *= 0.955;
          if (Math.abs(coin.vel) < 0.02) coin.vel = 0;
          if (Math.abs(coin.tvel) < 0.02) coin.tvel = 0;
          if (Math.abs(coin.yoff) < 0.05) coin.yoff = 0;
          if (Math.abs(coin.toff) < 0.05) coin.toff = 0;
        }

        coin.lift = lerp(coin.lift, coin.tlift, 0.12);

        /* Rotation-aware specular. The face carries a fixed anisotropic
           streak that turns with the metal; this layer is the reflection
           of the key, and a reflection must NOT turn with the surface.
           Offsetting it by -sin(spin) walks it back across the disc as
           the coin rotates, which keeps it pinned to the direction in
           `KEY` — the same direction the rim, the lip and the tape are
           all lit from. */
        var b = coin.body.style;
        b.setProperty("--eq-spec",
          (-Math.sin((coin.spin + hopSpin) * Math.PI / 180) * 24).toFixed(1) + "%");
        b.setProperty("--eq-spin", (coin.spin + hopSpin).toFixed(2) + "deg");
        b.setProperty("--eq-tiltx", (coin.tumb + hopTumb).toFixed(2) + "deg");
        /* `--eq-lift` goes on the OUTER element, not the body: custom
           properties inherit downward only, and the contact shadow is
           drawn by `.eq-coin::after`, which is a sibling context to the
           body rather than a descendant of it. */
        coin.el.style.setProperty("--eq-lift", Math.max(coin.lift, hopK * 0.8).toFixed(3));

        if (!still) busy = true;
        else if (coin.drag || Math.abs(coin.lift - coin.tlift) > 0.004) busy = true;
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
