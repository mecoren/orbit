#!/usr/bin/env bash
# Package the GPUI shell as an AppImage (the only Linux install the updater
# replaces in place). Needs appimagetool; downloads it when absent.
#
# Usage: VERSION=0.1.4 scripts/package-linux.sh [bin] [out-dir]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${VERSION:?VERSION is required}"
BIN="${1:-$ROOT/target/release/orbit-gpui}"
OUT="${2:-$ROOT/target/release}"
ARCH="x86_64"

[ -x "$BIN" ] || { echo "missing executable: $BIN" >&2; exit 2; }
mkdir -p "$OUT"
APPDIR="$OUT/OrbitGPUI.AppDir"
rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/applications" \
  "$APPDIR/usr/share/icons/hicolor/256x256/apps"
cp "$BIN" "$APPDIR/usr/bin/orbit-gpui"
chmod +x "$APPDIR/usr/bin/orbit-gpui"

ICON="$ROOT/../mobile/assets/app_icon.png"
if [ -f "$ICON" ]; then
  cp "$ICON" "$APPDIR/usr/share/icons/hicolor/256x256/apps/orbit-gpui.png"
  cp "$ICON" "$APPDIR/orbit-gpui.png"
fi

cat > "$APPDIR/orbit-gpui.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Orbit GPUI
Comment=本地优先的待办管理
Exec=orbit-gpui
Icon=orbit-gpui
Categories=Office;ProjectManagement;
Terminal=false
DESKTOP
cp "$APPDIR/orbit-gpui.desktop" "$APPDIR/usr/share/applications/orbit-gpui.desktop"

cat > "$APPDIR/AppRun" <<'APPRUN'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/orbit-gpui" "$@"
APPRUN
chmod +x "$APPDIR/AppRun"

TOOL="$OUT/appimagetool-x86_64.AppImage"
if [ ! -x "$TOOL" ]; then
  curl -fL --retry 3 \
    "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage" \
    -o "$TOOL"
  chmod +x "$TOOL"
fi
ARCH="$ARCH" "$TOOL" --appimage-extract-and-run "$APPDIR" \
  "$OUT/Orbit-GPUI_${VERSION}_${ARCH}.AppImage"
echo "PACKAGE_OK: $OUT/Orbit-GPUI_${VERSION}_${ARCH}.AppImage ($(wc -c < "$OUT/Orbit-GPUI_${VERSION}_${ARCH}.AppImage") bytes)"
