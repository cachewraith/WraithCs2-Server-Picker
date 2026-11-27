#!/usr/bin/env bash
# Release build.
#   ./scripts/build.sh            optimized binaries only (no packages)
#   ./scripts/build.sh --bundle   .AppImage, .deb and .rpm in target/release/bundle/
# Bundles are signed for the in-app updater when the signing key is available
# (TAURI_SIGNING_PRIVATE_KEY env, or ~/.tauri/wraithcs2-updater.key); otherwise
# they are built without updater signatures.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "$ROOT"
"$ROOT/scripts/check-deps.sh"
[ -d "$DESKTOP/node_modules" ] || js_install

cd "$DESKTOP"
if [ "${1:-}" = "--bundle" ]; then
  KEY="$HOME/.tauri/wraithcs2-updater.key"
  extra=()
  if [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ] && [ -f "$KEY" ]; then
    export TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY")"
    [ -f "$KEY.password" ] && export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat "$KEY.password")"
  fi
  if [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
    warn "no updater signing key: building bundles without update signatures"
    extra=(--config '{"bundle":{"createUpdaterArtifacts":false}}')
  fi
  info "Building AppImage, .deb and .rpm"
  "$(js_pm)" run tauri build "${extra[@]}"
  echo; ok "Bundles:"; find "$ROOT/target/release/bundle" -maxdepth 2 -type f \( -name '*.AppImage' -o -name '*.deb' -o -name '*.rpm' -o -name '*.sig' \) -printf '    %p\n'
else
  info "Building release binaries"
  cargo build --release -p wraithcs2-helper
  "$(js_pm)" run tauri build --no-bundle
  ok "App:    $ROOT/target/release/wraithcs2-desktop"
  ok "Helper: $ROOT/target/release/wraithcs2-helper"
fi
