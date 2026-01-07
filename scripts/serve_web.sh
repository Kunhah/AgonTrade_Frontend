#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

PORT="${PORT:-8080}"

if [ ! -d "web-dist" ]; then
  echo "web-dist/ not found. Run scripts/build_web.sh first." >&2
  exit 1
fi

python3 scripts/serve_spa.py
