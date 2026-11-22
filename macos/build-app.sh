#!/usr/bin/env bash
# Build Claudia.app: Rust daemon + hook shim + Swift frontend in one bundle.
#
#   ./macos/build-app.sh              # build for this Mac's architecture into dist/
#   ./macos/build-app.sh --release    # universal (Apple Silicon + Intel) build,
#                                     # plus dist/Claudia-<version>-macos.zip and .sha256
#   ./macos/build-app.sh [--release] <out-dir>
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

RELEASE=0
OUT="$ROOT/dist"
for arg in "$@"; do
  case "$arg" in
    --release) RELEASE=1 ;;
    -h|--help) sed -n '2,8p' "$0"; exit 0 ;;
    *) OUT="$arg" ;;
  esac
done
APP="$OUT/Claudia.app"

# One version for everything: [workspace.package] in Cargo.toml.
VERSION="$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p;}' "$ROOT/Cargo.toml")"
BUILD_NUMBER="$(git -C "$ROOT" rev-list --count HEAD 2>/dev/null || echo 1)"
BUNDLE_ID="io.github.milangtoth.claudia"
echo "▸ Claudia $VERSION ($BUILD_NUMBER)$([ $RELEASE = 1 ] && echo ', universal release')"

RUST_BINS=(claudiad claudia-hook)
BIN_STAGE="$(mktemp -d)"
trap 'rm -rf "$BIN_STAGE"' EXIT

if [ $RELEASE = 1 ]; then
  TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)
  for t in "${TARGETS[@]}"; do
    rustup target list --installed 2>/dev/null | grep -qx "$t" || rustup target add "$t"
    echo "▸ cargo build --release --target $t"
    cargo build --release --manifest-path "$ROOT/Cargo.toml" -p claudiad -p claudia-hook --target "$t"
  done
  for b in "${RUST_BINS[@]}"; do
    lipo -create -output "$BIN_STAGE/$b" \
      "$ROOT/target/aarch64-apple-darwin/release/$b" "$ROOT/target/x86_64-apple-darwin/release/$b"
  done
  # One architecture per swift build (a multi-arch build needs full Xcode's
  # XCBuild), then merge.
  SWIFT_PARTS=()
  for arch in arm64 x86_64; do
    echo "▸ swift build -c release --arch $arch"
    swift build -c release --package-path "$ROOT/macos/ClaudiaPet" --arch "$arch"
    SWIFT_PARTS+=("$(swift build -c release --package-path "$ROOT/macos/ClaudiaPet" --arch "$arch" --show-bin-path)/ClaudiaPet")
  done
  lipo -create -output "$BIN_STAGE/ClaudiaPet" "${SWIFT_PARTS[@]}"
else
  echo "▸ cargo build --release"
  cargo build --release --manifest-path "$ROOT/Cargo.toml" -p claudiad -p claudia-hook
  for b in "${RUST_BINS[@]}"; do cp "$ROOT/target/release/$b" "$BIN_STAGE/$b"; done
  echo "▸ swift build -c release"
  swift build -c release --package-path "$ROOT/macos/ClaudiaPet"
  cp "$(swift build -c release --package-path "$ROOT/macos/ClaudiaPet" --show-bin-path)/ClaudiaPet" "$BIN_STAGE/ClaudiaPet"
fi
SWIFT_BIN="$BIN_STAGE/ClaudiaPet"

echo "▸ assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/bin"
cp "$SWIFT_BIN" "$APP/Contents/MacOS/Claudia"
cp "$BIN_STAGE/claudiad" "$BIN_STAGE/claudia-hook" "$APP/Contents/Resources/bin/"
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
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>Claudia</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD_NUMBER</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>© 2026 milangtoth. MIT License.</string>
</dict>
</plist>
PLIST

# Ad-hoc signature: required for Apple Silicon to run the binaries at all.
# Not notarized, so a downloaded copy needs "Open Anyway" once (see README).
echo "▸ ad-hoc signing"
codesign --force --sign - "$APP/Contents/Resources/bin/claudiad" "$APP/Contents/Resources/bin/claudia-hook"
codesign --force --sign - "$APP"

if [ $RELEASE = 1 ]; then
  ZIP="$OUT/Claudia-$VERSION-macos.zip"
  echo "▸ packaging $(basename "$ZIP")"
  rm -f "$ZIP" "$ZIP.sha256"
  ditto -c -k --keepParent "$APP" "$ZIP"
  (cd "$OUT" && shasum -a 256 "$(basename "$ZIP")" > "$(basename "$ZIP").sha256")
  echo "✓ $ZIP"
fi
echo "✓ $APP"
