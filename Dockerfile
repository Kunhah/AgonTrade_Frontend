# Multi-stage Dockerfile for building workspace services (backend or frontend)
# Usage:
#  Build backend image: docker build --build-arg SERVICE=backend -t kairos/backend:latest .
#  Build frontend image: docker build --build-arg SERVICE=frontend -t kairos/frontend:latest .

ARG RUST_VERSION=1.71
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

# Copy workspace manifests first to leverage Docker layer cache for dependencies
COPY Cargo.toml Cargo.lock ./
COPY backend/Cargo.toml backend/Cargo.toml
COPY frontend/Cargo.toml frontend/Cargo.toml

# Provide a minimal src so `cargo fetch` can run and cache dependencies
RUN mkdir -p src && echo 'fn main() { println!("placeholder"); }' > src/main.rs

RUN cargo fetch

# Copy full project
COPY . .

# Build both workspace binaries in release mode
RUN cargo build --release -p backend -p frontend

FROM debian:bookworm-slim
WORKDIR /app

# Minimal runtime deps (add system libs required by the binaries at runtime)
RUN apt-get update \
 && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl1.1 \
    libglib2.0-0 \
    libgdk-pixbuf2.0-0 \
    libgtk-3-0 \
    libwebkit2gtk-4.0-37 \
 && rm -rf /var/lib/apt/lists/*

# Copy the compiled binaries from builder
COPY --from=builder /usr/src/app/target/release/backend /usr/local/bin/backend
COPY --from=builder /usr/src/app/target/release/frontend /usr/local/bin/frontend
COPY entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod +x /usr/local/bin/entrypoint.sh

ENV RUST_LOG=info

# Expose both service ports (adjust if your services use different ports)
EXPOSE 3000
EXPOSE 8080

# Start both services inside the container using the helper script
ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
