# syntax=docker/dockerfile:1.7
# Multi-stage Dockerfile for building backend binary and bundling the frontend (wasm + assets).
# The research articles live in the parent repository's `marketing/` directory.
# Supply it as a named BuildKit context when building directly:
#   docker build --build-context marketing=../marketing -t agontrade/full:latest .

ARG RUST_VERSION=1.88
FROM rust:${RUST_VERSION}-slim AS builder
WORKDIR /usr/src/app

# Pin the toolchain via env so rustup uses the channel that's *already
# installed* in the rust image (minimal profile: cargo + rust-std + rustc),
# instead of honoring rust-toolchain.toml's `components = ["rustfmt",
# "clippy"]` and downloading them from static.rust-lang.org. cargo build
# does not need clippy or rustfmt; the toml is for dev linting only.
ENV RUSTUP_TOOLCHAIN=1.88.0

# Cargo network resilience — retry transient HTTP failures.
ENV CARGO_NET_RETRY=10
ENV CARGO_HTTP_TIMEOUT=60

# Bound compile parallelism to keep peak RAM in check on smaller build hosts
# (the default job count = nproc can OOM a 16 GiB box during the release build
# + wasm-pack). Override on bigger hosts: --build-arg CARGO_BUILD_JOBS=8
ARG CARGO_BUILD_JOBS=4
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}

ARG CARGO_INCREMENTAL=0
ENV CARGO_INCREMENTAL=${CARGO_INCREMENTAL} \
    CARGO_PROFILE_RELEASE_DEBUG=0 \
    CARGO_PROFILE_RELEASE_STRIP=symbols

# Frontend wasm build tool. Default `0` = wasm-pack (single monolithic wasm — the proven path).
# `--build-arg WASM_SPLIT=1` switches to `dx build --wasm-split`, which splits the wasm per route
# so a first paint loads only the entry route's chunk (~70% smaller first-paint download). The
# split path is EXPERIMENTAL and needs browser validation of lazy-loading + the SSR→client-root
# swap before it becomes the default. See WASM_CODE_SPLITTING.md.
ARG WASM_SPLIT=0
ENV WASM_SPLIT=${WASM_SPLIT}

# Install build deps for backend compilation, plus tools for the asset-pipeline stage:
#   - binaryen: provides `wasm-opt`, run after wasm-pack to shrink the .wasm by ~15–25%.
#   - brotli, gzip: pre-compress .wasm/.js/.css so tower-http's `.precompressed_br()` /
#     `.precompressed_gzip()` can serve the static `.br`/`.gz` files without paying
#     Brotli's high CPU cost per request (Brotli-11 a 1.9MB wasm at request time would
#     time out under load; doing it once at build time is the only viable shape).
#   - nodejs/npm: hosts esbuild for JS minification of bootstrap*.js.
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential \
    pkg-config \
    libssl-dev \
    ca-certificates \
    git \
    libc6-dev \
    curl \
    python3 \
    protobuf-compiler \
    binutils \
    binaryen \
    brotli \
    gzip \
    nodejs \
    npm \
 && rm -rf /var/lib/apt/lists/*

# Install esbuild globally for minification. Pinned to a recent version that ships a
# single static binary — fast enough to minify both bootstrap*.js files in well under
# a second during the build.
RUN npm install -g esbuild@0.24.0

# Install wasm target and wasm-pack for web builds.
#
# `rustup target add wasm32-unknown-unknown` downloads rust-std for that
# target from static.rust-lang.org. Cloudflare in front of that CDN
# regularly has HTTP/2 stream resets ("unspecific protocol error
# detected") for VPS IPs, which rustup's built-in retry (~4 attempts in
# ~10 min) is not enough to recover from. Wrap in a shell retry loop
# with longer gaps so we get up to ~30 minutes of grace, and disable
# HTTP/2 multiplexing in cargo as a defense in depth.
ENV CARGO_HTTP_MULTIPLEXING=false

RUN set -eux; \
    for attempt in 1 2 3 4 5 6 7 8; do \
        if rustup target add wasm32-unknown-unknown; then \
            echo "rustup target add wasm32 succeeded on attempt ${attempt}"; \
            break; \
        fi; \
        if [ "${attempt}" = "8" ]; then \
            echo "rustup target add wasm32 FAILED after 8 attempts" >&2; \
            exit 1; \
        fi; \
        echo "rustup target add wasm32 failed on attempt ${attempt}; sleeping 30s before retry..."; \
        sleep 30; \
    done; \
    rustup target list --installed | grep -q wasm32-unknown-unknown

RUN set -eux; \
    for attempt in 1 2 3 4 5; do \
        if curl --fail --location \
                --retry 5 --retry-delay 10 --connect-timeout 15 \
                https://rustwasm.github.io/wasm-pack/installer/init.sh \
                -sSfo /tmp/wasm-pack-init.sh; then \
            sh /tmp/wasm-pack-init.sh; \
            command -v wasm-pack >/dev/null && break; \
        fi; \
        if [ "${attempt}" = "5" ]; then \
            echo "wasm-pack install FAILED after 5 attempts" >&2; \
            exit 1; \
        fi; \
        echo "wasm-pack install failed on attempt ${attempt}; sleeping 20s..."; \
        sleep 20; \
    done; \
    rm -f /tmp/wasm-pack-init.sh

# Pin wasm-bindgen-cli to the exact crate version used by the frontend.
# wasm-pack normally downloads its own wasm-bindgen-cli; if that drifts from
# the wasm-bindgen crate the .wasm was compiled against, the generated JS
# shims and the WASM funcref table disagree on indices and hydration fails
# at runtime with `wasm.__wasm_bindgen_func_elem_NNN is not a function`.
# Installing the matching CLI on PATH makes wasm-pack reuse it.
# Bump this version whenever frontend/Cargo.lock's wasm-bindgen does.
RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    cargo install wasm-bindgen-cli --version 0.2.114 --locked

# Install the Dioxus CLI (`dx`) only for the split build. It performs the per-route wasm
# splitting that wasm-pack cannot. Pinned to 0.7.10, the same version as every dioxus crate in
# Cargo.lock (runtime, wasm-splitter, wasm-split-macro). dx 0.7.9 against dioxus 0.7.3 warned "dx and
# dioxus versions are incompatible" and its split build crashed in the DOM interpreter (`replaceWith`
# on null) on some routes; dx 0.7.3 uses an older output layout the SSG doesn't read (2026-11-18).
# No-op for the default build.
RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    if [ "$WASM_SPLIT" = "1" ]; then \
        cargo install dioxus-cli --version 0.7.10 --locked; \
    else \
        echo "WASM_SPLIT=0 -> skipping dx install (wasm-pack build)"; \
    fi

# Copy workspace manifests first to leverage Docker layer cache for dependencies
COPY Cargo.toml Cargo.lock ./
COPY backend/Cargo.toml backend/Cargo.toml
COPY frontend/Cargo.toml frontend/Cargo.toml
COPY vendor ./vendor
COPY proto ./proto

# Provide minimal targets so `cargo fetch` works without full sources
RUN mkdir -p src backend/src frontend/src \
 && echo 'fn main() { println!("placeholder"); }' > src/main.rs \
 && echo 'fn main() { println!("placeholder"); }' > backend/src/main.rs \
 && echo 'pub fn placeholder() {}' > frontend/src/lib.rs

RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    cargo fetch

# Which site this image is. The same source ships as more than one brand:
# `agon` (the default, the brand being launched) rewrites the display name and
# logos before compiling -- see scripts/apply_brand.sh; `agontrade` builds the
# tree as-is. Every frontend change therefore reaches every brand.
ARG SITE_BRAND=agon
COPY scripts/apply_brand.sh scripts/apply_brand.sh

# Copy backend-related sources first so frontend-only changes don't invalidate
# backend compilation cache layers.
COPY .cargo .cargo
COPY backend backend
COPY proto proto
COPY vendor vendor
# `backend/src/blog.rs` embeds these articles at compile time with `include_str!`.
# They are outside this image's primary build context, so deliberately bring the
# required directory in through the named context before compiling the backend.
COPY --from=marketing blog-posts /usr/src/marketing/blog-posts
RUN scripts/apply_brand.sh "$SITE_BRAND" backend /usr/src/marketing/blog-posts

# Build backend binaries (cache preserved when only frontend changes)
RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=frontend-target,target=/usr/src/app/target,sharing=locked \
    cargo build --release -p agontrade_backend \
 && cargo build --release -p agontrade_backend --bin admin_user_upsert \
 && mkdir -p /usr/src/app/bin \
 && cp /usr/src/app/target/release/agontrade_backend /usr/src/app/bin/backend \
 && cp /usr/src/app/target/release/admin_user_upsert /usr/src/app/bin/admin_user_upsert \
 && (strip /usr/src/app/bin/backend /usr/src/app/bin/admin_user_upsert || true)

# Copy frontend sources after backend build so backend cache remains warm.
COPY frontend frontend
COPY css css
RUN scripts/apply_brand.sh "$SITE_BRAND" frontend css

# Build frontend web bundle (wasm) using wasm-pack.
#
# `CARGO_PROFILE_RELEASE_OPT_LEVEL=z` = smaller bundle (safe). DO NOT add
# `CARGO_PROFILE_RELEASE_PANIC=abort` — it was tried and REVERTED. Under panic=abort the FIRST
# panic anywhere (e.g. the live chart indexing empty/short kline data) aborts the ENTIRE wasm
# instance, so the whole UI dies at once (blank graph, dead buttons). Under the default
# panic=unwind such a panic stays contained — logged by console_error_panic_hook, that one
# render fails, everything else keeps working. The ~10% size win is not worth turning a
# survivable panic into a full-app crash (and the CDN now handles delivery anyway).
#
# WASM_SPLIT=1 instead builds with `dx build --wasm-split`, which emits content-hashed assets
# under `web-dist/assets/` (main wasm + glue + one `module_*.wasm` chunk per route). The chunk
# paths are baked into the glue as `/assets/module_*.wasm`, so the whole `assets/` dir is served
# verbatim. The cp must happen in the same RUN as the build because `target/` is a cache mount
# (not persisted to the image); `web-dist/` is not, so what we copy there survives.
# Split build: wasm-bindgen snippets land in $DXOUT/wasm/snippets, and the glue in assets/
# imports them as ./snippets/..., i.e. /assets/snippets/... (WASM_CODE_SPLITTING.md, gap 2).
WORKDIR /usr/src/app/frontend
RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=frontend-target,target=/usr/src/app/target,sharing=locked \
    set -eux; \
    if [ "$WASM_SPLIT" = "1" ]; then \
        CARGO_PROFILE_RELEASE_OPT_LEVEL=z \
        dx build --platform web --release --package agontrade_frontend --wasm-split \
            --no-default-features --features web,wasm-split; \
        DXOUT=/usr/src/app/target/dx/agontrade_frontend/release/web/public; \
        mkdir -p /usr/src/app/web-dist/assets; \
        cp -a "$DXOUT/assets/." /usr/src/app/web-dist/assets/; \
        if [ -d "$DXOUT/wasm/snippets" ]; then cp -a "$DXOUT/wasm/snippets" /usr/src/app/web-dist/assets/; fi; \
        ls -R "$DXOUT" | head -60; \
        echo "dx split build -> $(ls /usr/src/app/web-dist/assets | wc -l) assets in web-dist/assets/"; \
    else \
        CARGO_PROFILE_RELEASE_OPT_LEVEL=z \
        wasm-pack build --target web --out-dir /usr/src/app/web-dist --release -- --no-default-features --features web; \
    fi

# Split build: the dx glue boots itself with the hashed main wasm, but wasm-bindgen's init keeps
# a default `new URL('agontrade_frontend_bg.wasm', import.meta.url)` for calls without a path.
# Ship the same bytes under that name too, so no reference in the bundle can 404 (the asset-graph
# gate checks every reference, reachable or not). No-op for the wasm-pack build.
RUN set -eux; \
    if [ "$WASM_SPLIT" = "1" ]; then \
        main=$(ls /usr/src/app/web-dist/assets/agontrade_frontend_bg-*.wasm | head -1); \
        cp "$main" /usr/src/app/web-dist/assets/agontrade_frontend_bg.wasm; \
    fi

# Remove unnecessary files generated by wasm-pack (exec form avoids /bin/sh dependency)
RUN ["rm", "-f", "/usr/src/app/web-dist/.gitignore", "/usr/src/app/web-dist/package.json", "/usr/src/app/web-dist/README.md"]

# Shrink the WASM with binaryen's wasm-opt. wasm-pack's own wasm-opt invocation is disabled
# (`[package.metadata.wasm-pack.profile.release] wasm-opt = false`) because wasm-pack pulls
# a pinned older wasm-opt that doesn't always recognise the bytecode produced by current
# wasm-bindgen. Running the system `wasm-opt` here gives us a recent binaryen and predictable
# behavior. `-Oz` is size-first and `--converge` reruns the pipeline to a fixpoint for a few
# extra percent; combined with the workspace `opt-level = "s"`, `lto = "fat"`, and the
# wasm-only `panic = "abort"` override above, this is the smallest output we can produce
# without code-splitting. (The app has grown well past the old ~2 MB; the raw wasm is now
# ~9 MB of genuine code, which Brotli-11 takes to ~1.9 MB over the wire.)
# Skipped for WASM_SPLIT=1: `dx` already optimizes its output, and running wasm-opt on the
# individual split chunks would risk breaking the cross-chunk function references the splitter
# sets up. (wasm-pack monolith only.)
RUN set -eux; \
    if [ "$WASM_SPLIT" = "1" ]; then \
        echo "WASM_SPLIT=1 -> skipping wasm-opt (dx already optimized the split chunks)"; \
    else \
        WASM=/usr/src/app/web-dist/agontrade_frontend_bg.wasm; \
        if [ -f "$WASM" ]; then \
            BEFORE=$(stat -c %s "$WASM"); \
            wasm-opt -Oz --converge --strip-debug --strip-producers \
                --enable-bulk-memory \
                --enable-nontrapping-float-to-int \
                --enable-sign-ext \
                --enable-mutable-globals \
                --enable-reference-types \
                --enable-multivalue \
                -o "${WASM}.opt" "$WASM"; \
            mv "${WASM}.opt" "$WASM"; \
            AFTER=$(stat -c %s "$WASM"); \
            echo "wasm-opt: ${BEFORE} -> ${AFTER} bytes ($((100 * AFTER / BEFORE))%)"; \
        else \
            echo "WARNING: WASM not found at $WASM, skipping wasm-opt" >&2; \
        fi; \
    fi

# Build and run SSG to generate pre-rendered HTML pages with SEO content
# This creates index.html files for each route/language with proper meta tags, OG tags, and structured data
WORKDIR /usr/src/app
ENV SSG_OUT_DIR=/usr/src/app/web-dist
# Cloudflare Turnstile public site key, baked into every pre-rendered page as
# `<meta name="eq-turnstile-site-key">`. The wasm captcha widget reads this meta
# at runtime; if it's empty the widget cannot render. Pass at build time:
#   docker build --build-arg EQ_TURNSTILE_SITE_KEY=0x4AAA... .
# (The site key is public — only the verification SECRET must be kept private.)
ARG EQ_TURNSTILE_SITE_KEY="0x4AAAAAADHwLKSe157r_GKX"
ENV EQ_TURNSTILE_SITE_KEY=${EQ_TURNSTILE_SITE_KEY}
# Public site origin baked into canonical/OG/hreflang URLs by the SSG. Override
# at build time with --build-arg agontrade_SITE_URL=https://your-domain.
ARG agontrade_SITE_URL="https://agontrade.io"
ENV agontrade_SITE_URL=${agontrade_SITE_URL}
# Force SSG to derive the cache-bust `?v=` string from the WASM content hash.
# If the WASM can't be read at this point the build MUST fail rather than fall
# back to a frozen constant — a frozen `?v=` lets a CDN pair an old JS glue with
# a new WASM and breaks hydration (`__wasm_bindgen_func_elem_NNN is not a function`).
ENV SSG_REQUIRE_WASM_HASH=1
RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=frontend-target,target=/usr/src/app/target,sharing=locked \
    cargo build --release -p agontrade_frontend --bin ssg --no-default-features --features ssg \
 && ./target/release/ssg

# Copy static assets late so asset-only edits do not invalidate wasm/ssg builds.
#
# fonts/ is deliberately NOT pulled into the builder: ttf/woff/woff2 appear nowhere
# in the pre-compression find below (they are already compressed), and the SSG above
# has already run -- it only ever emits URL paths, it never reads these files. So
# fonts go straight into the runtime stage as their own layer.
#
# images/ and static/ DO stay here, because each holds files the compression pass
# below must see: images/ has 7 SVGs (logo + favicon, loaded on every page; a
# brand build points its pages at brand-* rasters instead) and
# static/downloads/ has two .html guides. What we actually want out of the volatile
# layer is the bulk -- 20.8MB of raster and 19.6MB of APKs -- and that is pruned
# after compression instead (see the prune step below).
#
# Splitting on "compressible or not" rather than on whole directories is the
# distinction that matters here. The first version of this split moved images/ out
# wholesale and silently shipped those SVGs with no .br/.gz siblings.
COPY images images
COPY static static
# Logo overlays for non-default brands; late so logo edits never bust the compiles.
COPY brands brands
RUN scripts/apply_brand.sh "$SITE_BRAND" images static
RUN cp -r css images static web-dist/ 2>/dev/null || true

# Fallback entry HTML only if SSG did not generate one.
RUN [ -f /usr/src/app/web-dist/index.html ] || cp frontend/index.html /usr/src/app/web-dist/index.html

# Minify bootstrap*.js with esbuild. These two files were ~2200 lines un-minified and sat
# on the critical path before the WASM download could begin, so every byte trimmed here
# directly cuts LCP. `--target=es2020` keeps the lambda/optional-chaining syntax already
# in use; `--legal-comments=none` strips the verbose Bootstrap-v4 copyright preamble
# inlined inside the SSG-generated style blocks (those live in index.html, not here, but
# the flag is harmless and makes the minified output deterministic).
RUN set -eux; \
    for f in /usr/src/app/web-dist/static/bootstrap.js /usr/src/app/web-dist/static/bootstrap_pre.js; do \
        if [ -f "$f" ]; then \
            BEFORE=$(stat -c %s "$f"); \
            esbuild "$f" --minify --target=es2020 --legal-comments=none --outfile="${f}.min"; \
            mv "${f}.min" "$f"; \
            AFTER=$(stat -c %s "$f"); \
            echo "esbuild: $f ${BEFORE} -> ${AFTER} bytes ($((100 * AFTER / BEFORE))%)"; \
        fi; \
    done

# Pre-compress every compressible asset that the backend will serve. tower-http's
# `ServeDir`/`ServeFile` will look for `<path>.br` and `<path>.gz` siblings and serve them
# with the matching `content-encoding` when the client negotiates. Brotli-11 is too slow
# to run per request on a 1.9 MB wasm, but doing it once at build time is essentially free.
#
# The find pattern intentionally excludes images and fonts: PNG/JPEG/WOFF2 are already
# compressed, so a Brotli pass produces a ~same-size or larger file and a wasted disk read
# at request time. SVG/CSS/JS/WASM/HTML/JSON/XML/TXT do compress well.
RUN set -eux; \
    cd /usr/src/app/web-dist; \
    find . -type f \( \
        -name "*.wasm" -o \
        -name "*.js"   -o \
        -name "*.css"  -o \
        -name "*.html" -o \
        -name "*.svg"  -o \
        -name "*.json" -o \
        -name "*.xml"  -o \
        -name "*.txt"  -o \
        -name "*.map" \
    \) -not -name "*.br" -not -name "*.gz" -print0 \
    | xargs -0 -I{} -P 4 sh -c ' \
        f="$1"; \
        brotli -q 11 -k -f "$f"; \
        gzip  -9 -k -f -n "$f"; \
        printf "compressed %s raw=%s br=%s gz=%s\n" \
            "$f" "$(stat -c %s "$f")" "$(stat -c %s "$f.br")" "$(stat -c %s "$f.gz")"; \
    ' _ {}

# Prune the large, already-compressed binaries from the builder's tree -- but only
# now, AFTER the compression pass above has produced .br/.gz for the SVGs and HTML
# that sit beside them. The runtime stage re-supplies these same files from the
# build context as their own layers, so the shipped /web-dist is identical; the
# only thing that changes is which layer carries them.
#
# The point is layer stability. Raster art and the Android APKs change far less
# often than code, yet fused into web-dist they were re-sent on every single
# release: ~40MB of a 111MB pull, which is what kept stalling the capped host.
#
# Keep these patterns in sync with the runtime stage's stable COPYs. A file matched
# here but not re-supplied there would silently vanish from the image -- the
# asset-graph gate in publish_images.sh is the backstop that would catch it.
#
# `brand-*` files are the exception: apply_brand.sh overlays them from brands/, so the
# runtime stage's `COPY images` cannot re-supply them. They are small and stay here.
RUN set -eux; \
    find web-dist/images -type f ! -name 'brand-*' \( \
        -iname '*.jpg' -o -iname '*.jpeg' -o -iname '*.png' -o \
        -iname '*.webp' -o -iname '*.gif' -o -iname '*.ico' \
    \) -delete; \
    find web-dist/static/downloads -type f -iname '*.apk' -delete

# Pinned by digest rather than by the floating `bookworm-slim` tag.
#
# Debian republishes that tag regularly. It moved between the 2026-08-20 and
# 2026-08-29 builds, and because every layer sits on top of the base, a release
# that touched only Rust code still forced the host to re-fetch the full base
# (85MB uncompressed / 27MB over the wire). On a bandwidth-capped host that
# download stalled and retried until the pull timed out -- the deploy then
# reported success while still serving the old build. Pinning means the base is
# fetched once and reused by every release after it.
#
# Refresh deliberately (e.g. for a security update), never incidentally:
#   docker pull debian:bookworm-slim
#   docker manifest inspect -v debian:bookworm-slim | grep -m1 digest
FROM debian:bookworm-slim@sha256:5ae3c39ebd15e229dcedd5cee596b2497182493d41ff162e824ba13fc1b2b867
WORKDIR /app

# Minimal runtime deps (add system libs required by the binaries at runtime)
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
 && update-ca-certificates \
 && rm -rf /var/lib/apt/lists/*

# Run as an unprivileged user so a compromise of the frontend does not yield root inside the container.
RUN groupadd --system --gid 10001 agontrade \
 && useradd  --system --uid 10001 --gid agontrade --home-dir /app --shell /usr/sbin/nologin agontrade

# ---- Stable asset layers -------------------------------------------------
# These come FIRST, and from the build context rather than from the builder, so
# they form their own layers low in the stack. A layer is only reusable if every
# layer beneath it is unchanged, which is why order matters here: put these after
# the volatile ones and they would be re-downloaded on every release for nothing.
#
# Together this is ~41MB (20.8MB raster, 19.6MB APKs, 0.3MB fonts) that used to be
# fused into the single 112MB `COPY web-dist` layer -- so any code-only release
# re-transferred all of it. They now change only when the assets themselves do.
#
# COPY merges into an existing directory and never deletes what is already there,
# so the builder's web-dist copy below overlays these rather than replacing them.
# That overlay is load-bearing, not incidental: the builder prunes the raster and
# APKs but KEEPS the SVGs and downloads/*.html together with the .br/.gz siblings
# it generated for them, and those land on top of the raw copies supplied here.
# Hence these COPYs must stay above the builder's, and the prune patterns in the
# builder must stay in sync with the paths named here.
COPY images /web-dist/images
COPY fonts /web-dist/fonts
COPY static/downloads /web-dist/static/downloads

# ---- Volatile layers -----------------------------------------------------
# Everything below is rebuilt by most releases, so it is kept above the stable
# assets and as small as it can be.
#
# Frontend assets to web-dist (matches backend's expected WEB_DIST_DIR path).
COPY --from=builder /usr/src/app/web-dist /web-dist
# Compiled binaries from builder.
COPY --from=builder /usr/src/app/bin/backend /usr/local/bin/backend
COPY --from=builder /usr/src/app/bin/admin_user_upsert /usr/local/bin/admin_user_upsert
# Backend config (crypto gateway, etc.)
COPY --from=builder --chown=agontrade:agontrade /usr/src/app/backend/config /app/config
COPY --chmod=0755 entrypoint.sh /usr/local/bin/entrypoint.sh
RUN mkdir -p /app/data \
 && chown -R agontrade:agontrade /app/data /app/config

USER agontrade

ENV RUST_LOG=info
ENV WEB_DIST_DIR=/web-dist
ENV IMAGES_DIR=/web-dist/images
ENV STATIC_DIR=/web-dist/static
ENV CRYPTO_GATEWAY_CONFIG_PATH=/app/config/crypto_gateway.yml
ENV CRYPTO_GATEWAY_STATE_PATH=/app/data/crypto_gateway_state.json

# Expose the server port (AgonTrade frontend backend serves on 5000)
EXPOSE 5000

# Start backend (serves the built frontend assets)
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
