#!/usr/bin/env bash
# Build Claudia.app: Rust daemon + hook shim + Swift frontend in one bundle.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$ROOT/dist}"
APP="$OUT/Claudia.app"

echo "▸ cargo build --release"
cargo build --release --manifest-path "$ROOT/Cargo.toml" -p claudiad -p claudia-hook

echo "▸ swift build -c release"
swift build -c release --package-path "$ROOT/macos/ClaudiaPet"
SWIFT_BIN="$(swift build -c release --package-path "$ROOT/macos/ClaudiaPet" --show-bin-path)/ClaudiaPet"

echo "▸ assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/bin"
cp "$SWIFT_BIN" "$APP/Contents/MacOS/Claudia"
cp "$ROOT/target/release/claudiad" "$ROOT/target/release/claudia-hook" "$APP/Contents/Resources/bin/"
cp "$ROOT/assets/crab/crab.json" "$APP/Contents/Resources/crab.json"

echo "▸ app icon"
ICONTMP="$(mktemp -d)"
swift "$ROOT/tools/make_app_icon.swift" "$ROOT/assets/crab/crab.json" "$ICONTMP/AppIcon.iconset" >/dev/null
iconutil -c icns "$ICONTMP/AppIcon.iconset" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$ICONTMP"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Claudia</string>
  <key>CFBundleDisplayName</key><string>Claudia</string>
  <key>CFBundleIdentifier</key><string>dev.claudia.pet</string>
  <key>CFBundleExecutable</key><string>Claudia</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1.0</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

echo "▸ ad-hoc signing"
codesign --force --sign - "$APP/Contents/Resources/bin/claudiad" "$APP/Contents/Resources/bin/claudia-hook"
codesign --force --sign - "$APP"
echo "✓ $APP"
