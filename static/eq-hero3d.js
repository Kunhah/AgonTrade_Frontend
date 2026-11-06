/* ==========================================================================
   eq-hero3d.js: the landing hero's 3D object.

   One WebGL2 fragment shader, no library. It raymarches three things:
     - the Agon coin: a hexagonal prism (the logo's outline) with the
       logo's "G" raised on both faces, in dark chrome;
     - a glass ribbon with a half twist (a Moebius band) that the coin
       stands inside, with a cyan grid and packets of light running along
       it, the data moving between venues;
     - two small coins (a USDT "T" and an ETH diamond) riding the ribbon.

   Lighting is a procedural studio environment (a cyan key light, an Agon
   blue rim and a white top strip), so the metal reads as metal without any
   texture download. The canvas is transparent: the page ground shows
   through and the CSS light field behind the mount does the atmosphere.

   Budget and courtesy:
     - renders only while the mount is on screen and the tab is visible;
     - drops its render scale when frames run slow, down to a floor;
     - prefers-reduced-motion renders one still frame and stops;
     - no WebGL2 (or a lost context) leaves `is-fallback` on the mount and
       the CSS still picture stands in.

   Mounts: any element with `data-eq-hero3d`. Dioxus renders the page after
   this script runs, so mounts are found on boot, after History navigations
   and by a throttled MutationObserver, the same way eq-fx.js finds its own.
   ========================================================================== */
(function () {
  "use strict";

  var reduceQ = window.matchMedia ? window.matchMedia("(prefers-reduced-motion: reduce)") : { matches: false };

  var VERT = "#version 300 es\n" +
    "in vec2 aPos;\n" +
    "void main(){ gl_Position = vec4(aPos, 0.0, 1.0); }\n";

  var FRAG = [
    "#version 300 es",
    "precision highp float;",
    "uniform vec2 uRes;",
    "uniform float uTime;",
    "uniform vec2 uPtr;",
    "uniform float uScroll;",
    "out vec4 outColor;",

    "#define PI 3.14159265",
    "const float RIB_R = 1.62;",

    "mat2 rot(float a){ float c = cos(a), s = sin(a); return mat2(c, -s, s, c); }",

    /* 2D distances */
    "float sdHex(vec2 p, float r){",
    "  const vec3 k = vec3(-0.866025404, 0.5, 0.577350269);",
    "  p = abs(p);",
    "  p -= 2.0 * min(dot(k.xy, p), 0.0) * k.xy;",
    "  p -= vec2(clamp(p.x, -k.z * r, k.z * r), r);",
    "  return length(p) * sign(p.y);",
    "}",
    "float sdBox2(vec2 p, vec2 b){ vec2 d = abs(p) - b; return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0); }",
    "float extrude(float d2, float z, float h){ vec2 w = vec2(d2, abs(z) - h); return min(max(w.x, w.y), 0.0) + length(max(w, 0.0)); }",

    /* The Agon mark, flattened to two strokes: a hexagonal "G" open at
       the upper right, and its crossbar running in from the right. */
    "float sdMark(vec2 p){",
    "  float ring = max(sdHex(p, 0.50), -sdHex(p, 0.355));",
    "  ring = max(ring, -sdBox2(p - vec2(0.36, 0.20), vec2(0.22, 0.13)));",
    "  float bar = sdBox2(p - vec2(0.17, -0.035), vec2(0.21, 0.068));",
    "  float arrow = sdBox2(rot(-0.785) * (p - vec2(0.43, 0.30)), vec2(0.13, 0.05));",
    "  return min(min(ring, bar), arrow);",
    "}",
    "float sdT(vec2 p){",
    "  float top = sdBox2(p - vec2(0.0, 0.42), vec2(0.40, 0.085));",
    "  float stem = sdBox2(p - vec2(0.0, -0.05), vec2(0.09, 0.42));",
    "  float hoop = abs(length(p * vec2(1.0, 2.6) - vec2(0.0, 0.25)) - 0.36) - 0.05;",
    "  return min(min(top, stem), hoop);",
    "}",
    "float sdDiamond(vec2 p){",
    "  vec2 q = abs(p);",
    "  float d = (q.x * 0.82 + q.y * 0.55 - 0.40) * 0.9;",
    "  float cut = abs(p.y + 0.06) - 0.035;",
    "  return max(d, -cut);",
    "}",

    /* Scene transforms, shared by the distance field and the shading. */
    "mat3 rotX(float a){ float c = cos(a), s = sin(a); return mat3(1.,0.,0., 0.,c,s, 0.,-s,c); }",
    "mat3 rotY(float a){ float c = cos(a), s = sin(a); return mat3(c,0.,-s, 0.,1.,0., s,0.,c); }",
    "mat3 rotZ(float a){ float c = cos(a), s = sin(a); return mat3(c,s,0., -s,c,0., 0.,0.,1.); }",

    "mat3 gWorld;",      /* pointer + scroll tilt of the whole object */
    "mat3 gRib;",        /* ribbon frame */
    "mat3 gCoin;",       /* hex coin frame */
    "vec3 gC1; mat3 gM1;",
    "vec3 gC2; mat3 gM2;",
    "float gTwist;",

    "float sdRibbon(vec3 p){",
    "  vec3 q = gRib * p;",
    "  float a = atan(q.z, q.x);",
    "  vec2 c = vec2(length(q.xz) - RIB_R, q.y);",
    "  c = rot(a * 0.5 + gTwist) * c;",
    "  return (sdBox2(c, vec2(0.40, 0.012)) - 0.006) * 0.82;",
    "}",
    "float sdHexCoin(vec3 p){",
    "  vec3 q = gCoin * (p - vec3(0.0, 0.12, 0.0));",
    "  float b = length(q) - 1.15;",
    "  if (b > 0.2) return b;",
    "  float body = extrude(sdHex(q.xy, 0.86) + 0.05, q.z, 0.10) - 0.05;",
    "  float rimCut = extrude(sdHex(q.xy, 0.70), q.z - sign(q.z) * 0.16, 0.035);",
    "  body = max(body, -rimCut);",
    "  float mark = extrude(sdMark(q.xy * 1.18) / 1.18, q.z, 0.145) - 0.008;",
    "  return min(body, mark);",
    "}",
    "float sdSmallCoin(vec3 p, vec3 c, mat3 m, float kind){",
    "  vec3 q = m * (p - c);",
    "  float b = length(q) - 0.42;",
    "  if (b > 0.15) return b;",
    "  float body = extrude(length(q.xy) - 0.30, q.z, 0.035) - 0.03;",
    "  float rim = extrude(abs(length(q.xy) - 0.285) - 0.018, q.z, 0.062) - 0.004;",
    "  float g = kind < 0.5 ? sdT(q.xy / 0.20) * 0.20 : sdDiamond(q.xy / 0.22) * 0.22;",
    "  float mark = extrude(g, q.z, 0.058) - 0.004;",
    "  return min(min(body, rim), mark);",
    "}",

    /* id: 1 ribbon, 2 hex coin, 3 small coin A, 4 small coin B */
    "vec2 mapAll(vec3 p){",
    "  p = gWorld * p;",
    "  vec2 r = vec2(sdRibbon(p), 1.0);",
    "  float h = sdHexCoin(p); if (h < r.x) r = vec2(h, 2.0);",
    "  float a = sdSmallCoin(p, gC1, gM1, 0.0); if (a < r.x) r = vec2(a, 3.0);",
    "  float b = sdSmallCoin(p, gC2, gM2, 1.0); if (b < r.x) r = vec2(b, 4.0);",
    "  return r;",
    "}",
    "vec2 mapSolid(vec3 p){",
    "  p = gWorld * p;",
    "  vec2 r = vec2(sdHexCoin(p), 2.0);",
    "  float a = sdSmallCoin(p, gC1, gM1, 0.0); if (a < r.x) r = vec2(a, 3.0);",
    "  float b = sdSmallCoin(p, gC2, gM2, 1.0); if (b < r.x) r = vec2(b, 4.0);",
    "  return r;",
    "}",

    "vec3 nAll(vec3 p){",
    "  const vec2 e = vec2(0.0012, -0.0012);",
    "  return normalize(e.xyy * mapAll(p + e.xyy).x + e.yyx * mapAll(p + e.yyx).x + e.yxy * mapAll(p + e.yxy).x + e.xxx * mapAll(p + e.xxx).x);",
    "}",
    "vec3 nSolid(vec3 p){",
    "  const vec2 e = vec2(0.0012, -0.0012);",
    "  return normalize(e.xyy * mapSolid(p + e.xyy).x + e.yyx * mapSolid(p + e.yyx).x + e.yxy * mapSolid(p + e.yxy).x + e.xxx * mapSolid(p + e.xxx).x);",
    "}",

    /* The studio. Directions are in view space. */
    "vec3 env(vec3 d){",
    "  vec3 c = mix(vec3(0.004, 0.006, 0.011), vec3(0.016, 0.030, 0.060), smoothstep(-0.6, 0.8, d.y));",
    "  float key = smoothstep(0.80, 0.93, dot(d, normalize(vec3(-0.62, 0.55, 0.56))));",
    "  c += vec3(0.62, 0.86, 1.00) * key * 2.3;",
    "  float strip = smoothstep(0.07, 0.0, abs(d.x - 0.72)) * smoothstep(-0.45, 0.1, d.y) * smoothstep(0.85, 0.45, d.y) * step(0.0, d.z);",
    "  c += vec3(0.00, 0.58, 1.00) * strip * 2.6;",
    "  c += vec3(1.00) * smoothstep(0.90, 0.965, d.y) * 1.7;",
    "  c += vec3(0.00, 0.10, 0.48) * smoothstep(0.0, -0.8, d.y) * 0.9;",
    "  float rim = smoothstep(0.88, 0.97, dot(d, normalize(vec3(0.9, -0.2, -0.4))));",
    "  c += vec3(0.10, 0.35, 1.00) * rim * 1.8;",
    "  return c;",
    "}",

    "vec3 metal(vec3 p, vec3 n, vec3 rd, vec3 tint, float rough){",
    "  vec3 r = reflect(rd, n);",
    "  vec3 spec = mix(env(r), env(normalize(mix(r, n, 0.55))), rough);",
    "  float f = pow(1.0 - max(dot(n, -rd), 0.0), 5.0);",
    "  vec3 F = mix(tint, vec3(1.0), f);",
    "  return spec * F + tint * 0.035;",
    "}",

    /* Packets of light along the ribbon, plus its grid. */
    "vec3 ribbonLines(vec3 pw, out float lineA){",
    "  vec3 q = gRib * pw;",
    "  float a = atan(q.z, q.x);",
    "  vec2 c = rot(a * 0.5 + gTwist) * vec2(length(q.xz) - RIB_R, q.y);",
    "  float u = a / (2.0 * PI);",
    "  float v = c.x / 0.40;",
    "  float gu = abs(fract(u * 96.0) - 0.5);",
    "  float gv = abs(fract(v * 3.0 + 0.5) - 0.5);",
    "  float wu = fwidth(u * 96.0) * 1.2;",
    "  float wv = fwidth(v * 3.0) * 1.2;",
    "  float grid = max(1.0 - smoothstep(0.0, wu + 0.01, gu), (1.0 - smoothstep(0.0, wv + 0.01, gv)) * 0.7);",
    "  float edge = smoothstep(0.86, 0.98, abs(v));",
    "  float lane = floor(v * 1.5 + 1.5);",
    "  float ph = fract(u * 4.0 - uTime * (0.09 + lane * 0.025) + lane * 0.37);",
    "  float packet = smoothstep(0.0, 0.05, ph) * (1.0 - smoothstep(0.05, 0.16, ph));",
    "  lineA = clamp(grid * 0.55 + edge * 0.9 + packet * 0.9, 0.0, 1.0);",
    "  return vec3(0.18, 0.70, 1.00) * grid * 0.9 + vec3(0.50, 0.85, 1.00) * edge * 1.1 + vec3(0.75, 0.95, 1.00) * packet * 2.4;",
    "}",

    "vec3 shadeSolid(vec3 p, vec3 n, vec3 rd, float id){",
    "  vec3 pw = gWorld * p;",
    "  if (id < 2.5) {",
    "    vec3 q = gCoin * (pw - vec3(0.0, 0.12, 0.0));",
    "    vec3 nl = gCoin * (gWorld * n);",
    "    float face = smoothstep(0.85, 0.95, abs(nl.z));",
    "    float onMark = 1.0 - smoothstep(-0.005, 0.01, sdMark(q.xy * 1.18) / 1.18);",
    "    float raised = onMark * step(0.13, abs(q.z));",
    "    float rings = 0.5 + 0.5 * sin(length(q.xy) * 260.0);",
    "    vec3 body = metal(p, n, rd, vec3(0.50, 0.57, 0.68), 0.30 + rings * 0.18 * face);",
    "    vec3 mark = metal(p, n, rd, vec3(0.90, 0.97, 1.00), 0.0) + vec3(0.0, 0.05, 0.09) * face;",
    "    return mix(body, mark, raised);",
    "  }",
    "  vec3 c = id < 3.5 ? gC1 : gC2;",
    "  mat3 m = id < 3.5 ? gM1 : gM2;",
    "  vec3 q = m * (pw - c);",
    "  float onRim = smoothstep(0.255, 0.27, length(q.xy));",
    "  float g = id < 3.5 ? sdT(q.xy / 0.20) * 0.20 : sdDiamond(q.xy / 0.22) * 0.22;",
    "  float raised = (1.0 - smoothstep(-0.003, 0.006, g)) * step(0.05, abs(q.z));",
    "  vec3 body = metal(p, n, rd, vec3(0.40, 0.46, 0.55), 0.35);",
    "  vec3 hi = metal(p, n, rd, vec3(0.88, 0.96, 1.00), 0.02);",
    "  return mix(body, hi, max(raised, onRim * 0.8));",
    "}",

    "float march(vec3 ro, vec3 rd, float t0, float tMax, bool solidOnly, out float id){",
    "  float t = t0; id = 0.0;",
    "  for (int i = 0; i < 110; i++) {",
    "    vec2 h = solidOnly ? mapSolid(ro + rd * t) : mapAll(ro + rd * t);",
    "    if (h.x < 0.0008 * t) { id = h.y; return t; }",
    "    t += h.x;",
    "    if (t > tMax) break;",
    "  }",
    "  return -1.0;",
    "}",

    "vec3 aces(vec3 x){ return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0); }",

    "void main(){",
    "  vec2 uv = (gl_FragCoord.xy - 0.5 * uRes) / min(uRes.x, uRes.y);",
    "  float T = uTime;",

    "  gWorld = rotY(-uPtr.x * 0.30 - 0.18) * rotX(uPtr.y * 0.18 + uScroll * 0.35);",
    "  gRib = rotY(-T * 0.10) * rotX(-0.42) * rotZ(0.30);",
    "  gTwist = T * 0.18;",
    "  gCoin = rotY(sin(T * 0.35) * 0.55 + 0.25) * rotX(sin(T * 0.27) * 0.08);",
    /* small coins ride the ribbon centerline, spinning as they go */
    "  mat3 ribInv = transpose(gRib);",
    "  float a1 = T * 0.22 + 0.6;",
    "  float a2 = T * 0.22 + 0.6 + PI;",
    "  gC1 = ribInv * vec3(cos(a1) * RIB_R, 0.0, sin(a1) * RIB_R);",
    "  gC2 = ribInv * vec3(cos(a2) * RIB_R, 0.0, sin(a2) * RIB_R);",
    "  gM1 = rotY(T * 0.9) * rotX(0.2);",
    "  gM2 = rotY(-T * 0.8 + 1.3) * rotX(-0.25);",

    "  vec3 ro = vec3(0.0, 0.10, 8.4);",
    "  vec3 rd = normalize(vec3(uv, -2.0));",

    /* bounding sphere: most pixels never reach the object */
    "  float bb = dot(ro, rd); float cc = dot(ro, ro) - 2.45 * 2.45; float disc = bb * bb - cc;",
    "  if (disc < 0.0) { outColor = vec4(0.0); return; }",
    "  float tIn = max(-bb - sqrt(disc), 0.0);",
    "  float tOut = -bb + sqrt(disc);",

    "  float id;",
    "  float t = march(ro, rd, tIn, tOut, false, id);",
    "  vec3 col = vec3(0.0); float alpha = 0.0;",
    "  if (t > 0.0) {",
    "    vec3 p = ro + rd * t;",
    "    if (id < 1.5) {",
    "      vec3 n = nAll(p);",
    "      float fres = pow(1.0 - abs(dot(n, -rd)), 3.0);",
    "      float la; vec3 lines = ribbonLines(gWorld * p, la);",
    "      vec3 glass = env(reflect(rd, n)) * (0.08 + 0.50 * fres) + vec3(0.0, 0.07, 0.22) * 0.30;",
    "      float a = clamp(0.16 + fres * 0.55 + la * 0.60, 0.0, 1.0);",
    "      vec3 front = glass + lines;",
    "      float id2; float t2 = march(p, rd, 0.02, tOut - t + 0.1, true, id2);",
    "      vec3 back = vec3(0.0); float ba = 0.0;",
    "      if (t2 > 0.0) { vec3 p2 = p + rd * t2; back = shadeSolid(p2, nSolid(p2), rd, id2); ba = 1.0; }",
    "      col = front * a + back * (1.0 - a) * 0.92;",
    "      alpha = a + ba * (1.0 - a);",
    "    } else {",
    "      vec3 n = nAll(p);",
    "      col = shadeSolid(p, n, rd, id);",
    "      alpha = 1.0;",
    "    }",
    "  }",
    "  col = aces(col * 1.15);",
    "  col = pow(col, vec3(1.0 / 2.2));",
    "  col += (fract(sin(dot(gl_FragCoord.xy, vec2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;",
    "  outColor = vec4(col * alpha, alpha);",
    "}"
  ].join("\n");

  var scenes = [];

  function compile(gl, type, src) {
    var s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
      if (window.console) console.warn("eq-hero3d shader:", gl.getShaderInfoLog(s));
      gl.deleteShader(s);
      return null;
    }
    return s;
  }

  function makeScene(mount) {
    mount.setAttribute("data-eq-hero3d-ready", "1");
    var canvas = document.createElement("canvas");
    canvas.className = "ag-hero3d__canvas";
    canvas.setAttribute("aria-hidden", "true");
    var gl = null;
    try {
      gl = canvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: false, powerPreference: "high-performance" });
    } catch (e) { gl = null; }
    if (!gl) { mount.classList.add("is-fallback"); return null; }

    var vs = compile(gl, gl.VERTEX_SHADER, VERT);
    var fs = compile(gl, gl.FRAGMENT_SHADER, FRAG);
    if (!vs || !fs) { mount.classList.add("is-fallback"); return null; }
    var prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) { mount.classList.add("is-fallback"); return null; }
    gl.useProgram(prog);

    var buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    var loc = gl.getAttribLocation(prog, "aPos");
    gl.enableVertexAttribArray(loc);
    gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);

    mount.appendChild(canvas);

    var sc = {
      mount: mount, canvas: canvas, gl: gl,
      uRes: gl.getUniformLocation(prog, "uRes"),
      uTime: gl.getUniformLocation(prog, "uTime"),
      uPtr: gl.getUniformLocation(prog, "uPtr"),
      uScroll: gl.getUniformLocation(prog, "uScroll"),
      visible: true, scale: 1, slow: 0, fast: 0, frames: 0,
      ptr: [0, 0], ptrT: [0, 0], t0: performance.now(), raf: 0, last: 0, w: 0, h: 0,
      dead: false
    };

    canvas.addEventListener("webglcontextlost", function (ev) {
      ev.preventDefault();
      sc.dead = true;
      mount.classList.add("is-fallback");
      mount.classList.remove("is-ready");
    });

    if ("ResizeObserver" in window) {
      sc.ro = new ResizeObserver(function () { resize(sc); if (reduceQ.matches) draw(sc, 6.0); });
      sc.ro.observe(mount);
    }
    if ("IntersectionObserver" in window) {
      sc.io = new IntersectionObserver(function (entries) {
        sc.visible = entries[0].isIntersecting;
        if (sc.visible) loop(sc); else stop(sc);
      }, { rootMargin: "80px" });
      sc.io.observe(mount);
    }

    /* The pointer steers the object a little, from anywhere over the hero. */
    var host = mount.closest("[data-eq-hero3d-host]") || mount;
    host.addEventListener("pointermove", function (ev) {
      var r = host.getBoundingClientRect();
      sc.ptrT[0] = ((ev.clientX - r.left) / r.width) * 2 - 1;
      sc.ptrT[1] = ((ev.clientY - r.top) / r.height) * 2 - 1;
    }, { passive: true });
    host.addEventListener("pointerleave", function () { sc.ptrT[0] = 0; sc.ptrT[1] = 0; }, { passive: true });

    resize(sc);
    if (reduceQ.matches) {
      draw(sc, 6.0);
      mount.classList.add("is-ready");
    } else {
      loop(sc);
    }
    return sc;
  }

  function resize(sc) {
    var r = sc.mount.getBoundingClientRect();
    var dpr = Math.min(window.devicePixelRatio || 1, 2) * sc.scale;
    var w = Math.max(1, Math.round(r.width * dpr));
    var h = Math.max(1, Math.round(r.height * dpr));
    if (w !== sc.w || h !== sc.h) {
      sc.w = w; sc.h = h;
      sc.canvas.width = w; sc.canvas.height = h;
      sc.gl.viewport(0, 0, w, h);
    }
  }

  function draw(sc, t) {
    if (sc.dead) return;
    var gl = sc.gl;
    sc.ptr[0] += (sc.ptrT[0] - sc.ptr[0]) * 0.06;
    sc.ptr[1] += (sc.ptrT[1] - sc.ptr[1]) * 0.06;
    var rect = sc.mount.getBoundingClientRect();
    var vh = window.innerHeight || 800;
    var scroll = Math.max(-1, Math.min(1, (vh * 0.5 - (rect.top + rect.height * 0.5)) / vh));
    gl.uniform2f(sc.uRes, sc.w, sc.h);
    gl.uniform1f(sc.uTime, t);
    gl.uniform2f(sc.uPtr, sc.ptr[0], sc.ptr[1]);
    gl.uniform1f(sc.uScroll, scroll);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  function loop(sc) {
    if (sc.raf || sc.dead || reduceQ.matches) return;
    sc.last = 0;
    var tick = function (now) {
      sc.raf = 0;
      if (!sc.visible || document.hidden || sc.dead || !sc.mount.isConnected) return;
      if (sc.last) {
        /* Adaptive resolution: a run of slow frames steps the render
           scale down; a long run of fast ones steps it back up. */
        var dt = now - sc.last;
        if (dt > 26) { sc.slow++; sc.fast = 0; } else if (dt < 15) { sc.fast++; sc.slow = 0; }
        if (sc.slow > 20 && sc.scale > 0.55) { sc.scale = Math.max(0.55, sc.scale * 0.85); sc.slow = 0; resize(sc); }
        if (sc.fast > 240 && sc.scale < 1) { sc.scale = Math.min(1, sc.scale / 0.85); sc.fast = 0; resize(sc); }
      }
      sc.last = now;
      draw(sc, (now - sc.t0) / 1000);
      if (++sc.frames === 2) sc.mount.classList.add("is-ready");
      sc.raf = requestAnimationFrame(tick);
    };
    sc.raf = requestAnimationFrame(tick);
  }

  function stop(sc) {
    if (sc.raf) cancelAnimationFrame(sc.raf);
    sc.raf = 0;
  }

  function scan() {
    for (var i = scenes.length - 1; i >= 0; i--) {
      if (!scenes[i].mount.isConnected) {
        stop(scenes[i]);
        if (scenes[i].ro) scenes[i].ro.disconnect();
        if (scenes[i].io) scenes[i].io.disconnect();
        var ext = scenes[i].gl.getExtension("WEBGL_lose_context");
        if (ext) ext.loseContext();
        scenes.splice(i, 1);
      }
    }
    var mounts = document.querySelectorAll("[data-eq-hero3d]:not([data-eq-hero3d-ready])");
    for (var j = 0; j < mounts.length; j++) {
      /* Hydration leaves a hidden server-rendered copy in the document;
         a zero-size mount is that copy, not the page the visitor sees. */
      var r = mounts[j].getBoundingClientRect();
      if (r.width < 2 || r.height < 2) continue;
      var sc = makeScene(mounts[j]);
      if (sc) scenes.push(sc);
    }
  }

  var timer = 0, lastScan = 0;
  function scanSoon(delay) {
    var wait = Math.max(delay, 1000 - (performance.now() - lastScan));
    if (timer) clearTimeout(timer);
    timer = setTimeout(function () { timer = 0; lastScan = performance.now(); scan(); }, wait);
  }

  document.addEventListener("visibilitychange", function () {
    for (var i = 0; i < scenes.length; i++) {
      if (document.hidden) stop(scenes[i]); else if (scenes[i].visible) loop(scenes[i]);
    }
  });

  ["pushState", "replaceState"].forEach(function (fn) {
    var orig = history[fn];
    if (typeof orig !== "function") return;
    history[fn] = function () { var out = orig.apply(this, arguments); scanSoon(60); return out; };
  });
  window.addEventListener("popstate", function () { scanSoon(60); });

  function boot() {
    scan();
    if ("MutationObserver" in window && document.body) {
      new MutationObserver(function () { scanSoon(200); }).observe(document.body, { childList: true, subtree: true });
    }
    setTimeout(scan, 900);
    setTimeout(scan, 2600);
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", boot);
  else boot();
})();
