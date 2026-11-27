# Development

## Setup (Arch Linux)

```bash
sudo pacman -S --needed rust bun webkit2gtk-4.1 gtk3 libsoup3 librsvg openssl pkgconf base-devel \
  iproute2 iputils traceroute mtr nftables wireguard-tools polkit util-linux openresolv
./scripts/check-deps.sh
./scripts/dev.sh
```

Bun is used when installed. Otherwise the scripts fall back to npm. Frontend
dependencies live in `apps/desktop/node_modules`. The Tauri CLI comes from
`@tauri-apps/cli` (no global install).

Version alignment: the Rust `tauri` / `tauri-plugin-dialog` crates and the npm
`@tauri-apps/api` / `@tauri-apps/plugin-dialog` packages must share the same
major.minor version (currently 2.12 and 2.8). The workspace MSRV is 1.90.

## Scripts

| Script | What it does |
|---|---|
| `scripts/check-deps.sh` | Checks toolchain, Tauri libraries, runtime tools, user namespaces, polkit agent and helper; prints `pacman` commands; exits non-zero only if something *required* is missing. Never needs root. |
| `scripts/dev.sh [--full]` | Checks deps, installs frontend deps if missing, builds the debug helper and exports `WRAITHCS2_DEV_HELPER`, runs `tauri dev` (Vite on 127.0.0.1:1420). `--full` runs `test.sh` first. |
| `scripts/test.sh` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo test --workspace`, `svelte-check --fail-on-warnings`, `vite build`. |
| `scripts/build.sh [--bundle]` | Release helper and app (`tauri build --no-bundle`, or full bundles). |
| `scripts/install-helper.sh` | Optional: installs the release helper root-owned to `/usr/local/lib/wraithcs2/` plus a polkit policy, after asking. |
| `scripts/emergency-restore.sh` | Removes `table inet wraithcs2` and stops app-started tunnels, after asking. |

## Testing

```bash
./scripts/test.sh                                  # everything
cargo test -p wraith-firewall                      # one crate
cargo test -p wraith-network --test live -- --ignored --nocapture   # opt-in live checks
```

| Kind | Where |
|---|---|
| Unit | `#[cfg(test)]` modules in every crate: validation, stats, redaction, parsers, rendering, verdict rules, repositories |
| Integration | `crates/sdr/tests/fixtures.rs` (real Valve response, schema changes, local HTTP fixture server), `crates/vpn/tests/fixtures.rs`, `crates/network-monitor/tests/system_adapter.rs` (read-only, real tools), `crates/database` (migrations on memory and file DBs) |
| Firewall | mock backend (`MockFirewallBackend`) for apply/rollback/failure paths; **real nft** in a throw-away `unshare --user --map-root-user --net` namespace (`crates/firewall/tests/namespace_nft.rs`); **real helper binary** end-to-end in such a namespace (`crates/helper/tests/namespace_helper.rs`) |
| Security | `crates/core/tests/security.rs` (injection strings against every validator and real execution, hostile helper requests, missing tools, redaction), plus secret-leak, hook-refusal, symlink and permission tests in `wraith-vpn` |

Namespace tests skip automatically when user namespaces or `nft` are unavailable.
**No test ever touches the host firewall, routes, DNS or WireGuard interfaces.**

Use `WRAITHCS2_HOME=/tmp/somewhere` to run the app against throw-away data
directories.

## Code conventions

* Rust 2024, workspace lints: `unsafe_code = "forbid"`, `clippy::unwrap_used`/`expect_used` warn (production paths use `?` / explicit handling; tests use `unwrap_or_else(|e| panic!(…))`).
* Errors: `thiserror` per crate, mapped to the serializable `AppError { kind, message }` at the command boundary. Messages are redacted.
* Blocking work (process execution) runs on Tokio's blocking pool via `AppState::blocking`. Async is used for HTTP, DNS and the database.
* New system interactions go through `CommandRunner` with a `Tool` variant (resolved from fixed system dirs) and get a parser with fixture tests.
* Commands stay thin. Logic lives in `services/` or in the domain crates. Pure decision logic (e.g. `services/verdict.rs`) must be unit-tested.
* Frontend: Svelte 5 runes, strict TypeScript (`noUncheckedIndexedAccess`), all IPC through `lib/services/api.ts`, types in `lib/types/api.ts` mirroring `src-tauri/src/models`. Status is never conveyed by color alone (`StatusBadge` = icon + label).
* Never display invented data. Unknown stays "Unknown".

## Adding a Tauri command

1. Implement logic in a service (or domain crate) with tests.
2. Add a thin `#[tauri::command]` in `src-tauri/src/commands/*.rs` and register it in `lib.rs`.
3. Add DTOs to `models/mod.rs` and mirror them in `src/lib/types/api.ts`.
4. Add a wrapper to `src/lib/services/api.ts`.
5. If the frontend needs a new permission, extend `src-tauri/capabilities/default.json` minimally.
