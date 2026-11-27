#!/usr/bin/env bash
# Formatting, lints, backend tests (unit, integration, security) and frontend
# checks. Never touches the real firewall: nft tests run in throw-away
# unprivileged network namespaces and are skipped if those are unavailable.
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
cd "$ROOT"

[ -d "$DESKTOP/node_modules" ] || js_install
# The Tauri crate embeds the built frontend; build it so the workspace compiles.
[ -f "$DESKTOP/build/index.html" ] || (cd "$DESKTOP" && js_run build)

info "cargo fmt --check"
cargo fmt --all -- --check
info "cargo clippy (warnings are errors)"
cargo clippy --workspace --all-targets -- -D warnings
info "cargo test"
cargo test --workspace
info "frontend: svelte-check (strict TypeScript)"
(cd "$DESKTOP" && js_run check)
info "frontend: production build"
(cd "$DESKTOP" && js_run build)
ok "all checks passed"
