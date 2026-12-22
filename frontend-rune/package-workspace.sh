#!/bin/sh
# Build the independent macOS application in target.
set -eu
cd "$(dirname "$0")"
if [ -x target/toolchain/bin/cargo ]; then
  export PATH="$PWD/target/toolchain/bin:$PATH" CARGO_HOME="$PWD/target/cargo-home"
fi
default_source="$PWD/target/planning-source"
if [ ! -f "$default_source/backend/go.mod" ]; then default_source="$PWD/..";fi
export KANIVET_BACKEND_SOURCE="${KANIVET_BACKEND_SOURCE:-$default_source/backend}"
expected=$(node -p "require('./parity/reference.json').revision")
git -C "$KANIVET_BACKEND_SOURCE" diff --quiet "$expected" -- . ../frontend/assets/icon.icns || {
  echo "This build requires the backend and icon from $expected" >&2
  exit 1
}
mkdir -p target/workspace
KANIVET_BACKEND_OUT="$PWD/target/workspace/kanivet-service" ./build-backend.sh
cargo build --locked --release --bin kanivet-workspace
app="target/Kanivet Workspace.app"
mac="$app/Contents/MacOS"
mkdir -p "$mac" "$app/Contents/Resources"
install -m 755 "${CARGO_TARGET_DIR:-target}/release/kanivet-workspace" "$mac/"
install -m 755 target/workspace/kanivet-service "$mac/"
install -m 644 "${KANIVET_BACKEND_SOURCE:-../backend}/../frontend/assets/icon.icns" "$app/Contents/Resources/"
cp parity/NOTICE.md parity/LICENSE* "$app/Contents/Resources/"
cat >"$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>kanivet-workspace</string>
  <key>CFBundleIdentifier</key><string>local.kanivet.workspace.rune11</string>
  <key>CFBundleName</key><string>Kanivet Workspace</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.11.0</string>
  <key>CFBundleVersion</key><string>11</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$mac/kanivet-service"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
printf 'Ready to open %s/%s\n' "$PWD" "$app"
