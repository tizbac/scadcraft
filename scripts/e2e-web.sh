#!/usr/bin/env bash
# Build the wasm app, serve web/, install Playwright if needed and run the
# browser end-to-end test. Override the port with PORT (default 8765).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${PORT:-8765}"

"$ROOT/scripts/build-web.sh"

# Playwright in the test folder (not shipped with the app).
if [[ ! -d "$ROOT/tests/web/node_modules" ]]; then
  (cd "$ROOT/tests/web" && npm install --no-audit --no-fund)
fi
if [[ "${SCADCRAFT_INSTALL_BROWSER:-1}" == "1" ]]; then
  (cd "$ROOT/tests/web" && npx playwright install chromium >/dev/null)
fi

python3 -m http.server "$PORT" --bind 127.0.0.1 --directory "$ROOT/web" >/tmp/scadcraft-web-server.log 2>&1 &
SERVER_PID=$!
trap 'kill "$SERVER_PID" 2>/dev/null || true' EXIT
sleep 1

(cd "$ROOT/tests/web" && SCADCRAFT_URL="http://127.0.0.1:${PORT}/" node e2e.mjs)
