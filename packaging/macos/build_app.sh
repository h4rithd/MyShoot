#!/bin/bash
# Builds MyShoot.app (universal: Apple Silicon + Intel) and a DMG.
# Usage: packaging/macos/build_app.sh [output-dir]
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${1:-dist}"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release --locked --target aarch64-apple-darwin
cargo build --release --locked --target x86_64-apple-darwin
APP="$OUT/MyShoot.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/MyShoot" \
  target/aarch64-apple-darwin/release/myshoot target/x86_64-apple-darwin/release/myshoot
sed "s/@VERSION@/$VERSION/g" packaging/macos/Info.plist > "$APP/Contents/Info.plist"
cp packaging/macos/MyShoot.icns "$APP/Contents/Resources/MyShoot.icns"
printf 'APPL????' > "$APP/Contents/PkgInfo"
# Ad-hoc signature so macOS treats the bundle as one unit (no paid certificate).
codesign --force --deep --sign - --identifier io.github.h4rithd.myshoot "$APP"
codesign --verify --deep --strict "$APP"
DMG="$OUT/MyShoot-macos-universal.dmg"
STAGE=$(mktemp -d)
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
rm -f "$DMG"
hdiutil create -volname "MyShoot $VERSION" -srcfolder "$STAGE" -ov -format UDZO "$DMG" >/dev/null
rm -rf "$STAGE"
echo "Built $APP and $DMG"
