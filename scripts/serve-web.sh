#!/usr/bin/env bash
# Serve the built web app on http://127.0.0.1:8080 (override with PORT).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${PORT:-8080}"
if [[ ! -f "$ROOT/web/pkg/scadcraft_web.js" ]]; then
  echo "web/pkg is missing; run scripts/build-web.sh first." >&2
  exit 1
fi
echo "SCADCraft web: http://127.0.0.1:${PORT}/"
exec python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$ROOT/web"
