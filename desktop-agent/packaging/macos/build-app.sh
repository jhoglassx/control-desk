#!/bin/bash
# Builds target/ControlDeskAgent.app, including the camera helper.
# Set CONTROL_DESK_SIGN_IDENTITY to a persistent identity: with the default ad hoc signature,
# macOS asks for Accessibility again after every update.
set -euo pipefail
cd "$(dirname "$0")/../.."
native=../agent/native/macos
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=target/ControlDeskAgent.app
identity=${CONTROL_DESK_SIGN_IDENTITY:--}

cargo build --release --locked
rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp target/release/control-desk-agent "$app/Contents/MacOS/"
xcrun clang -fobjc-arc -fblocks -mmacosx-version-min=11.0 -framework Foundation -framework AVFoundation \
  "$native/CameraControl.m" -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist \
  -Xlinker "$native/CameraControl-Info.plist" -o "$app/Contents/MacOS/control-desk-camera"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleIdentifier</key><string>com.controldesk.agent2</string>
  <key>CFBundleName</key><string>Control Desk Agent</string>
  <key>CFBundleExecutable</key><string>control-desk-agent</string>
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
codesign --force --options runtime --entitlements "$native/camera-entitlements.plist" --sign "$identity" "$app/Contents/MacOS/control-desk-camera"
codesign --force --options runtime --entitlements "$native/camera-entitlements.plist" --sign "$identity" "$app"
codesign --verify --deep --strict "$app"
echo "$app"
