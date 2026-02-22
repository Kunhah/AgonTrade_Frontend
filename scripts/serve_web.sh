#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

# Default to 8081 so Docker frontend can own 8080 without conflicts.
PORT="${PORT:-8081}"

if [ ! -d "web-dist" ]; then
  echo "web-dist/ not found. Run scripts/build_web.sh first." >&2
  exit 1
fi

python3 scripts/serve_spa.py
