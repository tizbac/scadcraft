#!/usr/bin/env bash
# Build Linux release packages: .deb, .rpm and portable .tar.gz.
# Usage: scripts/package-linux.sh [--skip-build]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

VERSION="${SCADCRAFT_VERSION:-$(awk '
  /^\[/ { in_pkg = ($0 == "[workspace.package]"); next }
  in_pkg && $1 == "version" { gsub(/[" ]/, "", $3); print $3; exit }
' Cargo.toml)}"
[[ -n "$VERSION" ]] || { echo "error: could not read workspace version" >&2; exit 1; }

if [[ "${1:-}" != "--skip-build" ]]; then
  cargo build --release --locked -p scadcraft-desktop -p scadcraft-cli
fi

BIN_DIR="${SCADCRAFT_BIN_DIR:-$ROOT/target/release}"
[[ -x "$BIN_DIR/scadcraft-desktop" ]] || { echo "error: $BIN_DIR/scadcraft-desktop not found" >&2; exit 1; }
[[ -x "$BIN_DIR/scadcraft" ]] || { echo "error: $BIN_DIR/scadcraft not found" >&2; exit 1; }

DIST="$ROOT/dist/release"
WORK="$ROOT/target/linux-package"
STAGE="$WORK/root"
rm -rf "$WORK"
mkdir -p "$DIST" "$STAGE"

install -Dm755 "$BIN_DIR/scadcraft-desktop" "$STAGE/usr/bin/scadcraft-desktop"
install -Dm755 "$BIN_DIR/scadcraft" "$STAGE/usr/bin/scadcraft"
install -Dm644 packaging/linux/scadcraft.desktop "$STAGE/usr/share/applications/scadcraft.desktop"
install -Dm644 assets/scadcraft.svg "$STAGE/usr/share/icons/hicolor/scalable/apps/scadcraft.svg"
install -Dm644 assets/scadcraft.png "$STAGE/usr/share/icons/hicolor/256x256/apps/scadcraft.png"
install -Dm644 README.md "$STAGE/usr/share/doc/scadcraft/README.md"
install -Dm644 LICENSE-MIT "$STAGE/usr/share/doc/scadcraft/LICENSE-MIT"
install -Dm644 LICENSE-APACHE "$STAGE/usr/share/doc/scadcraft/LICENSE-APACHE"
install -Dm644 NOTICE.md "$STAGE/usr/share/doc/scadcraft/NOTICE.md"
mkdir -p "$STAGE/usr/share/doc/scadcraft/examples"
cp examples/*.scad "$STAGE/usr/share/doc/scadcraft/examples/"

TAR_NAME="scadcraft-${VERSION}-linux-x86_64-portable"
TAR_DIR="$WORK/$TAR_NAME"
mkdir -p "$TAR_DIR/examples"
cp "$BIN_DIR/scadcraft-desktop" "$BIN_DIR/scadcraft" "$TAR_DIR/"
chmod 755 "$TAR_DIR/scadcraft-desktop" "$TAR_DIR/scadcraft"
cp README.md LICENSE-MIT LICENSE-APACHE NOTICE.md "$TAR_DIR/"
cp examples/*.scad "$TAR_DIR/examples/"
cp packaging/linux/scadcraft.desktop assets/scadcraft.svg assets/scadcraft.png "$TAR_DIR/"
tar -C "$WORK" -czf "$DIST/$TAR_NAME.tar.gz" "$TAR_NAME"
echo "wrote $DIST/$TAR_NAME.tar.gz"

DEB_ARCH="$(dpkg --print-architecture)"
DEBIAN="$STAGE/DEBIAN"
mkdir -p "$DEBIAN"
INSTALLED_SIZE="$(du -sk --exclude=DEBIAN "$STAGE" | cut -f1)"
cat > "$DEBIAN/control" <<CONTROL
Package: scadcraft
Version: ${VERSION}
Section: graphics
Priority: optional
Architecture: ${DEB_ARCH}
Maintainer: Tiziano Bacocco <tizbac2@gmail.com>
Homepage: https://github.com/tizbac/scadcraft
Depends: libc6, libgcc-s1
Installed-Size: ${INSTALLED_SIZE}
Description: OpenSCAD-compatible solid modeling in pure Rust
 SCADCraft e' un modellatore solido compatibile con OpenSCAD, con
 interfaccia desktop egui, versione web e strumento CLI.
CONTROL
cat > "$DEBIAN/postinst" <<'POSTINST'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
POSTINST
cat > "$DEBIAN/postrm" <<'POSTRM'
#!/bin/sh
set -e
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database -q /usr/share/applications || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || true
fi
POSTRM
chmod 755 "$DEBIAN/postinst" "$DEBIAN/postrm"
DEB="$DIST/scadcraft_${VERSION}_${DEB_ARCH}.deb"
rm -f "$DEB"
dpkg-deb --build --root-owner-group "$STAGE" "$DEB"
echo "wrote $DEB"

if [[ "${SCADCRAFT_SKIP_RPM:-0}" != "1" ]]; then
  command -v rpmbuild >/dev/null || { echo "error: rpmbuild not found (install rpm)" >&2; exit 1; }
  rm -rf "$DEBIAN"
  RPMBUILD="$WORK/rpmbuild"
  mkdir -p "$RPMBUILD/RPMS" "$RPMBUILD/RPMS/x86_64"
  rpmbuild -bb \
    --define "_topdir $RPMBUILD" \
    --define "_scadcraft_version $VERSION" \
    --define "_scadcraft_root $STAGE" \
    --define "_rpmdir $WORK/rpms" \
    packaging/linux/scadcraft.spec
  RPM="$(find "$WORK/rpms" -name 'scadcraft-*.rpm' -print -quit)"
  [[ -n "$RPM" ]] || { echo "error: rpmbuild produced no rpm" >&2; exit 1; }
  rm -f "$DIST"/scadcraft-*.x86_64.rpm
  cp "$RPM" "$DIST/"
  echo "wrote $DIST/$(basename "$RPM")"
else
  echo "skipping rpm build (SCADCRAFT_SKIP_RPM=1)"
fi

ls -lh "$DIST"
