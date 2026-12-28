#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(cargo metadata --no-deps --locked --format-version 1 | jq -r '.packages[0].version')
export MACOSX_DEPLOYMENT_TARGET=12.0
cargo build --locked --release --target aarch64-apple-darwin --target x86_64-apple-darwin

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
app="$work/image/Agent Mux.app"
bin="$app/Contents/MacOS/agent-mux"
icons="$work/AgentMux.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$icons" dist
lipo -create target/{aarch64,x86_64}-apple-darwin/release/agent-mux -output "$bin"
lipo -verify_arch arm64 x86_64 "$bin"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" assets/icon-master.png --out "$icons/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size*2))" "$((size*2))" assets/icon-master.png --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/AgentMux.icns"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>io.github.ma0608.agent-mux</string>
<key>CFBundleName</key><string>Agent Mux</string>
<key>CFBundleExecutable</key><string>agent-mux</string>
<key>CFBundleIconFile</key><string>AgentMux.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications "$work/image/Applications"
dmg="dist/Agent-Mux-$version-macos-universal.dmg"
hdiutil create -ov -format UDZO -volname 'Agent Mux' -srcfolder "$work/image" "$dmg"
hdiutil verify "$dmg"
