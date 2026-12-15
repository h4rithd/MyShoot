#!/bin/bash
# Builds MyShoot-x86_64.AppImage from the release binary.
# The packaging tool is downloaded at a fixed version and checked by SHA-256.
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${1:-dist}"
mkdir -p "$OUT"
TOOLS=$(mktemp -d)
curl -fsSL -o "$TOOLS/linuxdeploy-x86_64.AppImage" \
  https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage
echo "c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d  $TOOLS/linuxdeploy-x86_64.AppImage" | sha256sum -c -
chmod +x "$TOOLS/linuxdeploy-x86_64.AppImage"
APPDIR=$(mktemp -d)/AppDir
install -Dm755 target/release/myshoot "$APPDIR/usr/bin/myshoot"
install -Dm644 packaging/linux/myshoot.desktop "$APPDIR/usr/share/applications/myshoot.desktop"
install -Dm644 assets/myshoot-256.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/myshoot.png"
export LDAI_OUTPUT="$OUT/MyShoot-x86_64.AppImage"
export LINUXDEPLOY_OUTPUT_VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
APPIMAGE_EXTRACT_AND_RUN=1 "$TOOLS/linuxdeploy-x86_64.AppImage" --appdir "$APPDIR" \
  --desktop-file "$APPDIR/usr/share/applications/myshoot.desktop" \
  --icon-file "$APPDIR/usr/share/icons/hicolor/256x256/apps/myshoot.png" \
  --output appimage
ls -la "$OUT"
