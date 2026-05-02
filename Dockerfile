# syntax=docker/dockerfile:1.7
# Multi-stage Dockerfile for building backend binary and bundling the frontend (wasm + assets).
# Usage: docker build -t epochalquant/full:latest .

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

ARG CARGO_INCREMENTAL=0
ENV CARGO_INCREMENTAL=${CARGO_INCREMENTAL} \
    CARGO_PROFILE_RELEASE_DEBUG=0 \
    CARGO_PROFILE_RELEASE_STRIP=symbols

# Install build deps for backend compilation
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
 && rm -rf /var/lib/apt/lists/*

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

# Copy backend-related sources first so frontend-only changes don't invalidate
# backend compilation cache layers.
COPY .cargo .cargo
COPY backend backend
COPY proto proto
COPY vendor vendor

# Build backend binaries (cache preserved when only frontend changes)
RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=frontend-target,target=/usr/src/app/target,sharing=locked \
    cargo build --release -p epochalquant_backend \
 && cargo build --release -p epochalquant_backend --bin admin_user_upsert \
 && mkdir -p /usr/src/app/bin \
 && cp /usr/src/app/target/release/epochalquant_backend /usr/src/app/bin/backend \
 && cp /usr/src/app/target/release/admin_user_upsert /usr/src/app/bin/admin_user_upsert \
 && (strip /usr/src/app/bin/backend /usr/src/app/bin/admin_user_upsert || true)

# Copy frontend sources after backend build so backend cache remains warm.
COPY frontend frontend
COPY css css

# Build frontend web bundle (wasm) using wasm-pack
WORKDIR /usr/src/app/frontend
RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=frontend-target,target=/usr/src/app/target,sharing=locked \
    wasm-pack build --target web --out-dir /usr/src/app/web-dist --release -- --no-default-features --features web

# Remove unnecessary files generated by wasm-pack (exec form avoids /bin/sh dependency)
RUN ["rm", "-f", "/usr/src/app/web-dist/.gitignore", "/usr/src/app/web-dist/package.json", "/usr/src/app/web-dist/README.md"]

# Build and run SSG to generate pre-rendered HTML pages with SEO content
# This creates index.html files for each route/language with proper meta tags, OG tags, and structured data
WORKDIR /usr/src/app
ENV SSG_OUT_DIR=/usr/src/app/web-dist
RUN --mount=type=cache,id=frontend-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,id=frontend-cargo-git,target=/usr/local/cargo/git,sharing=locked \
    --mount=type=cache,id=frontend-target,target=/usr/src/app/target,sharing=locked \
    cargo build --release -p epochalquant_frontend --bin ssg --no-default-features --features ssg \
 && ./target/release/ssg

# Copy static assets late so asset-only edits do not invalidate wasm/ssg builds.
COPY images images
COPY fonts fonts
COPY static static
RUN cp -r css images fonts static web-dist/ 2>/dev/null || true

# Fallback entry HTML only if SSG did not generate one.
RUN [ -f /usr/src/app/web-dist/index.html ] || cp frontend/index.html /usr/src/app/web-dist/index.html

FROM debian:bookworm-slim
WORKDIR /app

# Minimal runtime deps (add system libs required by the binaries at runtime)
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
 && update-ca-certificates \
 && rm -rf /var/lib/apt/lists/*

# Run as an unprivileged user so a compromise of the frontend does not yield root inside the container.
RUN groupadd --system --gid 10001 epochalquant \
 && useradd  --system --uid 10001 --gid epochalquant --home-dir /app --shell /usr/sbin/nologin epochalquant

# Copy the compiled binaries from builder
COPY --from=builder /usr/src/app/bin/backend /usr/local/bin/backend
COPY --from=builder /usr/src/app/bin/admin_user_upsert /usr/local/bin/admin_user_upsert
# Copy backend config (crypto gateway, etc.)
COPY --from=builder --chown=epochalquant:epochalquant /usr/src/app/backend/config /app/config
# Copy frontend assets to web-dist (matches backend's expected WEB_DIST_DIR path)
COPY --from=builder /usr/src/app/web-dist /web-dist
COPY --chmod=0755 entrypoint.sh /usr/local/bin/entrypoint.sh
RUN mkdir -p /app/data \
 && chown -R epochalquant:epochalquant /app/data /app/config

USER epochalquant

ENV RUST_LOG=info
ENV WEB_DIST_DIR=/web-dist
ENV IMAGES_DIR=/web-dist/images
ENV STATIC_DIR=/web-dist/static
ENV CRYPTO_GATEWAY_CONFIG_PATH=/app/config/crypto_gateway.yml
ENV CRYPTO_GATEWAY_STATE_PATH=/app/data/crypto_gateway_state.json

# Expose the server port (EpochalQuant frontend backend serves on 5000)
EXPOSE 5000

# Start backend (serves the built frontend assets)
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
