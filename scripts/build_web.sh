#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR/frontend"

WASM_BINDGEN_BIN="${WASM_BINDGEN_BIN:-$(command -v wasm-bindgen || echo "$HOME/.cargo/bin/wasm-bindgen")}"
if [ ! -x "$WASM_BINDGEN_BIN" ]; then
  echo "wasm-bindgen binary not found. Install with: cargo install wasm-bindgen-cli --version 0.2.106" >&2
  exit 1
fi

echo "Building wasm..."
cargo build -p kairos_frontend --target wasm32-unknown-unknown --release --no-default-features --features web

mkdir -p "$ROOT_DIR/web-dist"
"$WASM_BINDGEN_BIN" "$ROOT_DIR/target/wasm32-unknown-unknown/release/kairos_frontend.wasm" \
  --out-dir "$ROOT_DIR/web-dist" \
  --target web

# Copy static assets (including SEO-ready index.html) into the distribution folder
# cp -a "$ROOT_DIR/static/." "$ROOT_DIR/web-dist/"

echo "Build complete. Output written to web-dist/"
