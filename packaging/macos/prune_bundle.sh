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

REMOVED="QtQuick QtQml QtQmlMeta QtQmlModels QtQmlWorkerScript QtOpenGL QtVirtualKeyboard QtVirtualKeyboardQml QtPdf"
for fw in $REMOVED; do
  rm -rf "$F/$fw.framework"
done

# Safety check: nothing left in the bundle may link against a removed framework.
status=0
while IFS= read -r -d '' bin; do
  if file "$bin" | grep -q "Mach-O"; then
    for fw in $REMOVED; do
      if otool -L "$bin" | grep -q "/$fw.framework/"; then
        echo "error: $bin still links $fw" >&2
        status=1
      fi
    done
  fi
done < <(find "$APP/Contents" -type f -print0)
echo "Pruned bundle: $(du -sh "$APP" | cut -f1)"
exit $status
