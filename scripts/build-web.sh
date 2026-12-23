#!/usr/bin/env bash
# Build SCADCraft's shared egui UI for the browser (WebAssembly + WebGL2).
#
# Output:
#   web/pkg/scadcraft_web.js
#   web/pkg/scadcraft_web_bg.wasm
#
# Requirements:
#   rustup target add wasm32-unknown-unknown
#   wasm-bindgen CLI matching the wasm-bindgen crate version in Cargo.lock
#   (currently 0.2.130). Install with:
#     cargo install wasm-bindgen-cli --version 0.2.130
#   or download the release binary from
#     https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/0.2.130
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

WASM_BINDGEN="${WASM_BINDGEN:-$(command -v wasm-bindgen || true)}"
if [[ -z "$WASM_BINDGEN" || ! -x "$WASM_BINDGEN" ]]; then
  echo "error: wasm-bindgen CLI not found." >&2
  echo "       cargo install wasm-bindgen-cli --version 0.2.130" >&2
  exit 1
fi

cargo build --release -p scadcraft-web --target wasm32-unknown-unknown
mkdir -p web/pkg
"$WASM_BINDGEN" \
  target/wasm32-unknown-unknown/release/scadcraft_web.wasm \
  --target web \
  --out-dir web/pkg \
  --out-name scadcraft_web \
  --no-typescript

if command -v wasm-opt >/dev/null 2>&1; then
  echo "optimising wasm with wasm-opt -Oz ..."
  wasm-opt -Oz --enable-bulk-memory --enable-mutable-globals --enable-nontrapping-float-to-int --enable-reference-types --enable-sign-ext \
    web/pkg/scadcraft_web_bg.wasm -o web/pkg/scadcraft_web_bg.opt.wasm
  mv web/pkg/scadcraft_web_bg.opt.wasm web/pkg/scadcraft_web_bg.wasm
fi

ls -lh web/pkg
echo "Built web/pkg. Serve it with:  python3 -m http.server 8080 --directory web"
