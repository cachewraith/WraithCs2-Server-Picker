#!/usr/bin/env bash
# Start the desktop app in development mode (hot reload).
#   ./scripts/dev.sh           check deps, install frontend deps, run
#   ./scripts/dev.sh --full    additionally run ./scripts/test.sh first
# Never runs anything as root and does not change the firewall or VPN.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "$ROOT"

"$ROOT/scripts/check-deps.sh"

if [ ! -d "$DESKTOP/node_modules" ]; then
  info "Installing frontend dependencies with $(js_pm)"
  js_install
fi

if [ "${1:-}" = "--full" ]; then
  "$ROOT/scripts/test.sh"
fi

info "Building the privileged helper (debug, user-owned; used only after a pkexec prompt)"
cargo build -p wraithcs2-helper
export WRAITHCS2_DEV_HELPER="$ROOT/target/debug/wraithcs2-helper"

info "Starting WraithCs2-Server-Picker (Ctrl+C to stop)"
cd "$DESKTOP"
# WebKitGTK on some Wayland/NVIDIA setups renders a blank window without this.
export WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-1}"
exec "$(js_pm)" run tauri dev
