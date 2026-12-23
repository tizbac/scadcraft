#!/usr/bin/env bash
# Package the built browser app as dist/release/scadcraft-web-<version>.zip
# together with SHA256SUMS.txt for reproducible release downloads.
# Usage: scripts/package-web.sh [--skip-build]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${SCADCRAFT_VERSION:-$(awk '
  /^\[/ { in_pkg = ($0 == "[workspace.package]"); next }
  in_pkg && $1 == "version" { gsub(/[" ]/, "", $3); print $3; exit }
' Cargo.toml)}"
[[ -n "$VERSION" ]] || { echo "error: could not read workspace version" >&2; exit 1; }

if [[ "${1:-}" != "--skip-build" ]]; then
  ./scripts/build-web.sh
fi
[[ -f web/pkg/scadcraft_web.js ]] || {
  echo "error: web/pkg/scadcraft_web.js is missing; run scripts/build-web.sh" >&2
  exit 1
}
if grep -Eq '(src|href)="/[^/]' web/index.html; then
  echo "error: web/index.html has root-absolute URLs; it would break under /craft/scadcraft/" >&2
  exit 1
fi

DIST="$ROOT/dist/release"
NAME="scadcraft-web-$VERSION"
WORK="$ROOT/target/web-package"
rm -rf "$WORK"
mkdir -p "$WORK/$NAME" "$DIST"
cp -R web/. "$WORK/$NAME/"
rm -rf "$WORK/$NAME/pkg/.gitkeep" 2>/dev/null || true
for f in README.md LICENSE-MIT LICENSE-APACHE NOTICE.md; do
  [[ -f "$ROOT/$f" ]] && cp "$ROOT/$f" "$WORK/$NAME/"
done
rm -f "$DIST/$NAME.zip" "$DIST/SHA256SUMS.txt"
(cd "$WORK" && zip -qr9 "$DIST/$NAME.zip" "$NAME")
(cd "$DIST" && sha256sum "$NAME.zip" > SHA256SUMS.txt)
echo "wrote $DIST/$NAME.zip"
ls -lh "$DIST/$NAME.zip"
