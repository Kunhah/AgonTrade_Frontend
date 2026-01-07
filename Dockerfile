# Multi-stage Dockerfile for building backend binary and bundling the frontend (wasm + assets).
# Usage: docker build -t kairos/full:latest .

ARG RUST_VERSION=1.88
FROM rust:${RUST_VERSION}-slim AS builder
WORKDIR /usr/src/app

# Install build deps for backend compilation
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential \
    pkg-config \
    libssl-dev \
    ca-certificates \
    git \
    libc6-dev \
 && rm -rf /var/lib/apt/lists/*

# Install wasm target and wasm-bindgen for web builds
RUN rustup target add wasm32-unknown-unknown \
 && cargo install --locked wasm-bindgen-cli --version 0.2.106

# Copy workspace manifests first to leverage Docker layer cache for dependencies
COPY Cargo.toml Cargo.lock ./
COPY backend/Cargo.toml backend/Cargo.toml
COPY frontend/Cargo.toml frontend/Cargo.toml
COPY vendor ./vendor

# Provide minimal targets so `cargo fetch` works without full sources
RUN mkdir -p src backend/src frontend/src \
 && echo 'fn main() { println!(\"placeholder\"); }' > src/main.rs \
 && echo 'fn main() { println!(\"placeholder\"); }' > backend/src/main.rs \
 && echo 'fn main() { println!(\"placeholder\"); }' > frontend/src/main.rs

RUN cargo fetch

# Copy full project
COPY . .

# Build backend binary
RUN cargo build --release -p kairos_backend

# Build frontend web bundle (wasm)
# Ensure wasm target is present in case cache is reused without it
RUN rustup target add wasm32-unknown-unknown
RUN cargo build --release -p kairos_frontend --target wasm32-unknown-unknown --no-default-features --features web \
 && mkdir -p web-dist \
 && wasm-bindgen target/wasm32-unknown-unknown/release/kairos_frontend.wasm \
      --out-dir web-dist \
      --target web

# Copy assets needed by SSG and the SPA
RUN cp -r css images fonts static web-dist/ 2>/dev/null || true

# Build and run SSG to generate pre-rendered HTML pages with SEO content
# This creates index.html files for each route/language with proper meta tags, OG tags, and structured data
ENV SSG_OUT_DIR=/usr/src/app/web-dist
RUN cargo build --release -p kairos_frontend --bin ssg --no-default-features --features ssg \
 && ./target/release/ssg

FROM debian:bookworm-slim
WORKDIR /app

# Minimal runtime deps (add system libs required by the binaries at runtime)
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
 && rm -rf /var/lib/apt/lists/*

# Copy the compiled binaries from builder
COPY --from=builder /usr/src/app/target/release/kairos_backend /usr/local/bin/backend
# Copy frontend assets to web-dist (matches backend's expected WEB_DIST_DIR path)
COPY --from=builder /usr/src/app/web-dist /web-dist
COPY entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod +x /usr/local/bin/entrypoint.sh

ENV RUST_LOG=info
ENV WEB_DIST_DIR=/web-dist
ENV IMAGES_DIR=/web-dist/images
ENV STATIC_DIR=/web-dist/static

# Expose the server port (Kairos backend serves on 5000)
EXPOSE 5000

# Start backend (serves the built frontend assets)
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
