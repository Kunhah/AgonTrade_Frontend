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

# Harden hydration snippet to avoid undefined hydrate_queue during wasm init.
HYDRATE_SNIPPET="$(find "$ROOT_DIR/web-dist/snippets" -path "*/src/js/hydrate.js" | head -n 1)"
if [ -n "$HYDRATE_SNIPPET" ] && [ -f "$HYDRATE_SNIPPET" ]; then
  HYDRATE_SNIPPET="$HYDRATE_SNIPPET" python - <<'PY'
from pathlib import Path
import os

path = Path(os.environ["HYDRATE_SNIPPET"])
needle = "window.hydration_callback=callback;for(let i=0;i<window.hydrate_queue.length;i++){let[id,data,debug_types,debug_locations]=window.hydrate_queue[i];window.hydration_callback(id,data,debug_types,debug_locations)}}"
replacement = "window.hydration_callback=callback;const queue=window.hydrate_queue||[];window.hydrate_queue=queue;for(let i=0;i<queue.length;i++){let[id,data,debug_types,debug_locations]=queue[i];window.hydration_callback(id,data,debug_types,debug_locations)}}"
text = path.read_text()
if needle in text:
    path.write_text(text.replace(needle, replacement))
    print(f"Patched hydrate guard in {path}")
else:
    print(f"hydrate guard pattern not found in {path}, skipped")
PY
fi

# Copy entry HTML and assets needed by the SPA (images/fonts for embedded CSS references).
cp "$ROOT_DIR/frontend/index.html" "$ROOT_DIR/web-dist/index.html"
if [ -d "$ROOT_DIR/images" ]; then
  cp -a "$ROOT_DIR/images" "$ROOT_DIR/web-dist/"
fi
if [ -d "$ROOT_DIR/fonts" ]; then
  cp -a "$ROOT_DIR/fonts" "$ROOT_DIR/web-dist/"
fi

echo "Rendering static HTML for landing and blog..."
cargo run -p kairos_frontend --bin ssg --release --no-default-features --features ssg

echo "Build complete. Output written to web-dist/"
