#!/bin/bash
# Builds the installer target/ControlDesk-Mac.dmg for Apple silicon and Intel.
#
# CONTROL_DESK_SIGN_IDENTITY  "Developer ID Application: ..." from the keychain. Without it the app is
#                             signed ad hoc: macOS blocks the first opening and asks for Accessibility
#                             again after every update.
# CONTROL_DESK_NOTARY_PROFILE notarytool keychain profile; removes the first-opening warning.
set -euo pipefail
cd "$(dirname "$0")/../.."
native=native/macos
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app="target/Control Desk.app"
dmg=target/ControlDesk-Mac.dmg
identity=${CONTROL_DESK_SIGN_IDENTITY:--}

export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release --locked --target aarch64-apple-darwin --target x86_64-apple-darwin
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create target/{aarch64,x86_64}-apple-darwin/release/control-desk-agent -output "$app/Contents/MacOS/control-desk-agent"
xcrun clang -fobjc-arc -fblocks -arch arm64 -arch x86_64 -framework Foundation -framework AVFoundation \
  "$native/CameraControl.m" -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist \
  -Xlinker "$native/CameraControl-Info.plist" -o "$app/Contents/MacOS/control-desk-camera"

iconset=target/icon.iconset
mkdir -p "$iconset"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) assets/icon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/icon.icns"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>com.controldesk.agent2</string>
  <key>CFBundleName</key><string>Control Desk</string>
  <key>CFBundleExecutable</key><string>control-desk-agent</string>
  <key>CFBundleIconFile</key><string>icon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version%%-*}</string>
  <key>CFBundleVersion</key><string>${version%%-*}</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSUIElement</key><true/>
  <key>NSCameraUsageDescription</key><string>Ajustar foco, exposição e balanço de branco. Nenhum vídeo é gravado.</string>
  <key>NSLocalNetworkUsageDescription</key><string>Conectar o seu celular a este Mac pela rede local.</string>
  <key>NSBonjourServices</key><array><string>_controldesk._tcp</string></array>
</dict></plist>
PLIST
sign=(codesign --force --options runtime --sign "$identity")
[ "$identity" = - ] || sign+=(--timestamp)
"${sign[@]}" --entitlements "$native/camera-entitlements.plist" "$app/Contents/MacOS/control-desk-camera"
"${sign[@]}" --entitlements "$native/camera-entitlements.plist" "$app"
codesign --verify --deep --strict "$app"

stage=target/dmg
rm -rf "$stage" "$dmg"
mkdir -p "$stage"
ditto "$app" "$stage/Control Desk.app"
ln -s /Applications "$stage/Aplicativos"
hdiutil create -quiet -volname "Control Desk" -srcfolder "$stage" -fs HFS+ -format UDZO "$dmg"
if [ "$identity" != - ]; then codesign --force --timestamp --sign "$identity" "$dmg"; fi
if [ -n "${CONTROL_DESK_NOTARY_PROFILE:-}" ]; then
  xcrun notarytool submit "$dmg" --keychain-profile "$CONTROL_DESK_NOTARY_PROFILE" --wait
  xcrun stapler staple "$dmg"
fi
echo "$dmg"
