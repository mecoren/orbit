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

# Optional Developer ID signing + notarization. Without APPLE_SIGNING_IDENTITY
# fall back to ad-hoc (enough for local install/update; the updater contract is
# minisign, independent of the code signature).
if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  codesign --force --deep --options runtime --sign "$APPLE_SIGNING_IDENTITY" "$APP"
  echo "codesign: Developer ID ($APPLE_SIGNING_IDENTITY)"
  if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_PASSWORD:-}" ]; then
    ZIP="$OUT/Orbit-GPUI-notarize.zip"
    rm -f "$ZIP"
    ditto -c -k --keepParent "$APP" "$ZIP"
    xcrun notarytool submit "$ZIP" \
      --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_PASSWORD" --wait
    xcrun stapler staple "$APP"
    rm -f "$ZIP"
  else
    echo "codesign: notarization skipped (APPLE_ID / APPLE_TEAM_ID / APPLE_PASSWORD incomplete)"
  fi
else
  codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
  echo "codesign: ad-hoc (APPLE_SIGNING_IDENTITY not set)"
fi
ARCHIVE="$OUT/Orbit-GPUI_${VERSION}_${ARCH}.app.tar.gz"
tar -czf "$ARCHIVE" -C "$OUT" "Orbit GPUI.app"
echo "PACKAGE_OK: $ARCHIVE ($(wc -c < "$ARCHIVE") bytes)"
