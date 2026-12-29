#!/bin/bash
# Updates a temporary copy of the app from the built disk image. Run build-dmg.sh first.
set -euo pipefail
cd "$(dirname "$0")/../.."
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
ditto "target/Control Desk.app" "$dir/Control Desk.app"
TEST_DMG="$PWD/target/ControlDesk-Mac.dmg" TEST_APP="$dir/Control Desk.app" \
  cargo test --locked --lib swaps_the_mac_app -- --ignored
