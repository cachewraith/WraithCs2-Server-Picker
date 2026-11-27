#!/usr/bin/env bash
# Release build.
#   ./scripts/build.sh            optimized binaries (no packages)
#   ./scripts/build.sh --bundle   also build .deb/.rpm/AppImage bundles
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "$ROOT"
"$ROOT/scripts/check-deps.sh"
[ -d "$DESKTOP/node_modules" ] || js_install

info "Building privileged helper (release)"
cargo build --release -p wraithcs2-helper

info "Building desktop application (release)"
cd "$DESKTOP"
if [ "${1:-}" = "--bundle" ]; then
  "$(js_pm)" run tauri build
else
  "$(js_pm)" run tauri build --no-bundle
fi
echo
ok "App:    $ROOT/target/release/wraithcs2-desktop"
ok "Helper: $ROOT/target/release/wraithcs2-helper  (install with scripts/install-helper.sh)"
