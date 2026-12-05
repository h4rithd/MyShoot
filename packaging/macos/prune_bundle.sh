#!/bin/bash
# Remove Qt plugins and frameworks that macdeployqt copies in but MyShoot never
# uses (network/TLS backends, virtual keyboard, QML/Quick, extra image formats).
# Keeps the app small and free of networking plugins. Usage: prune_bundle.sh <app>
set -euo pipefail
APP="$1"
P="$APP/Contents/PlugIns"
F="$APP/Contents/Frameworks"

rm -rf "$P/tls" "$P/networkinformation" "$P/platforminputcontexts" \
       "$P/qmltooling" "$P/bearer"
if [ -d "$P/imageformats" ]; then
  find "$P/imageformats" -type f ! -name 'libqsvg*' -delete
fi

# Optional Qt frameworks: removed only when nothing left in the bundle links them.
CANDIDATES="QtQuick QtQml QtQmlMeta QtQmlModels QtQmlWorkerScript QtOpenGL QtVirtualKeyboard QtVirtualKeyboardQml QtPdf"

linked_by_others() {
  local fw="$1"
  while IFS= read -r -d '' bin; do
    case "$bin" in *"/$fw.framework/"*) continue ;; esac
    if file "$bin" | grep -q "Mach-O" && otool -L "$bin" | grep -q "/$fw.framework/"; then
      return 0
    fi
  done < <(find "$APP/Contents" -type f -print0)
  return 1
}

# Repeat until stable: removing one framework can free another.
changed=1
while [ $changed -eq 1 ]; do
  changed=0
  for fw in $CANDIDATES; do
    [ -d "$F/$fw.framework" ] || continue
    if linked_by_others "$fw"; then
      continue
    fi
    rm -rf "$F/$fw.framework"
    echo "Removed $fw.framework"
    changed=1
  done
done
echo "Pruned bundle: $(du -sh "$APP" | cut -f1)"
