#!/usr/bin/env bash
# Package the GPUI shell as a macOS .app bundle and a Tauri-updater compatible
# .app.tar.gz. Runs on macOS only (codesign/tar/iconutil are system tools).
#
# Usage: VERSION=0.1.4 scripts/package-macos.sh [bin] [out-dir]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${VERSION:?VERSION is required}"
BIN="${1:-$ROOT/target/release/orbit-gpui}"
OUT="${2:-$ROOT/target/release}"
ARCH="$(uname -m)"; [ "$ARCH" = "arm64" ] && ARCH="aarch64"

[ -x "$BIN" ] || { echo "missing executable: $BIN" >&2; exit 2; }
mkdir -p "$OUT"
APP="$OUT/Orbit GPUI.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/orbit-gpui"
chmod +x "$APP/Contents/MacOS/orbit-gpui"

ICON="$ROOT/../mobile/assets/app_icon.png"
ICON_PLIST=""
if [ -f "$ICON" ]; then
  cp "$ICON" "$APP/Contents/Resources/app_icon.png"
  if command -v iconutil >/dev/null 2>&1 && command -v sips >/dev/null 2>&1; then
    ICONSET="$OUT/orbit.iconset"
    rm -rf "$ICONSET"; mkdir -p "$ICONSET"
    for size in 16 32 64 128 256 512; do
      sips -z "$size" "$size" "$ICON" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    done
    iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/app_icon.icns" >/dev/null 2>&1 || true
    [ -f "$APP/Contents/Resources/app_icon.icns" ] && ICON_PLIST="<key>CFBundleIconFile</key><string>app_icon</string>"
  fi
fi

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>zh_CN</string>
  <key>CFBundleExecutable</key><string>orbit-gpui</string>
  <key>CFBundleIdentifier</key><string>cn.wait.orbit.gpui</string>
  <key>CFBundleName</key><string>Orbit GPUI</string>
  <key>CFBundleDisplayName</key><string>循迹 GPUI</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  ${ICON_PLIST}
</dict>
</plist>
PLIST

# Ad-hoc signature: enough for local install/update; a Developer ID identity can
# replace "-" without changing the updater contract.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
ARCHIVE="$OUT/Orbit-GPUI_${VERSION}_${ARCH}.app.tar.gz"
tar -czf "$ARCHIVE" -C "$OUT" "Orbit GPUI.app"
echo "PACKAGE_OK: $ARCHIVE ($(wc -c < "$ARCHIVE") bytes)"
