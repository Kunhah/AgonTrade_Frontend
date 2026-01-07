# Multi-stage Dockerfile for building backend binary and bundling the frontend (wasm + assets).
# Usage: docker build -t kairos/full:latest .

ARG RUST_VERSION=1.88
FROM rust:${RUST_VERSION}-slim AS builder
WORKDIR /usr/src/app

# Install build deps including GTK / WebKit dev packages so javascriptcore/webkit2gtk crates can compile
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    build-essential \
    pkg-config \
    libssl-dev \
    ca-certificates \
    git \
    libc6-dev \
    libglib2.0-dev \
    libgdk-pixbuf2.0-dev \
    libgtk-3-dev \
    libwebkit2gtk-4.0-dev \
    libjavascriptcoregtk-4.0-dev \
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
 && wasm-bindgen target/wasm32-unknown-unknown/release/kairos_frontend.wasm \
      --out-dir frontend/dist \
      --target web \
 && mkdir -p frontend/dist/static \
 && cp -r css images fonts static frontend/dist/ || true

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
COPY --from=builder /usr/src/app/frontend/dist /frontend/dist
COPY entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod +x /usr/local/bin/entrypoint.sh

ENV RUST_LOG=info

# Expose both service ports (adjust if your services use different ports)
EXPOSE 3000
EXPOSE 8080

# Start backend (serves the built frontend assets)
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
