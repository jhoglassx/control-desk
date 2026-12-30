#!/bin/bash
# Builds target/ControlDesk-Ubuntu.deb. Build on the oldest Ubuntu supported (22.04).
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
root=target/deb
cargo build --release --locked
rm -rf "$root"
install -Dm755 target/release/control-desk-agent "$root/usr/bin/control-desk-agent"
install -Dm644 assets/icon.png "$root/usr/share/icons/hicolor/1024x1024/apps/control-desk.png"
install -Dm644 assets/icon.png "$root/usr/share/pixmaps/control-desk.png"
mkdir -p "$root/usr/share/applications" "$root/DEBIAN"
cat > "$root/usr/share/applications/control-desk.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Control Desk
Comment=Controle este computador pelo celular
Exec=/usr/bin/control-desk-agent
Icon=control-desk
Categories=Utility;
DESKTOP
cat > "$root/DEBIAN/control" <<CONTROL
Package: control-desk
Version: ${version/-/\~}
Architecture: $(dpkg --print-architecture)
Maintainer: Control Desk <noreply@github.com>
Homepage: https://github.com/jhoglassx/control-desk
Section: utils
Priority: optional
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= 2.35), curl, xdg-utils, pulseaudio-utils, mpg123, v4l-utils, pkexec | policykit-1
Description: Controle este computador pelo celular
 Abre e alterna aplicativos e janelas e ajusta som e câmera pela rede local.
CONTROL
dpkg-deb --build --root-owner-group "$root" target/ControlDesk-Ubuntu.deb
