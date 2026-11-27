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

## Supported distributions

Releases are built on Ubuntu 22.04 (glibc 2.35) and run on Ubuntu 22.04+, Debian 12+, Fedora 38+ and Arch. Distribution-specific code is limited to:

* `crates/core/src/distro.rs`: `/etc/os-release` detection (Arch / Debian / Fedora families) and package names per family; `scripts/lib.sh` mirrors it for the shell scripts.
* Tool paths are resolved from `/usr/bin`, `/usr/sbin`, `/bin`, `/sbin` (Debian keeps `nft` in `/usr/sbin`).
* Ubuntu 24.04 restricts unprivileged user namespaces through AppArmor. The firewall preview then reports "not validated locally" and the helper's `nft -c` remains the gate.

## Releases and updates

### One-time setup

1. The updater signing key was generated with `bunx tauri signer generate` and lives **outside the repo**:
   `~/.tauri/wraithcs2-updater.key` (+ `.password`). The public key is in `apps/desktop/src-tauri/tauri.conf.json` → `plugins.updater.pubkey`.
   **Back the key up.** If it is lost, installed apps can no longer verify new releases, and users must reinstall manually.
2. Add two GitHub Actions secrets to the repository:
   ```bash
   gh secret set TAURI_SIGNING_PRIVATE_KEY < ~/.tauri/wraithcs2-updater.key
   gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD < ~/.tauri/wraithcs2-updater.key.password
   ```

### Cutting a release

```bash
./scripts/release.sh 0.2.0                  # bump versions, run all checks, commit, tag v0.2.0
git push origin HEAD && git push origin v0.2.0
```

`.github/workflows/release.yml` then builds the AppImage, `.deb` and `.rpm`, signs them, and publishes a GitHub release with `latest.json` (platform keys `linux-x86_64-appimage`, `-deb`, `-rpm`). Installed apps fetch
`https://github.com/cachewraith/WraithCs2-Server-Picker/releases/latest/download/latest.json`, verify the minisign signature, and install.

### How the updater behaves per install type

| Install | Detected by | Update action |
|---|---|---|
| AppImage | bundle marker written by the Tauri bundler | replaces the AppImage file in place, then relaunch |
| `.deb` | bundle marker | `pkexec dpkg -i` on the downloaded package |
| `.rpm` | bundle marker | `pkexec rpm -U` |
| dev / `--no-bundle` | no marker | disabled (would otherwise overwrite the running binary) |

The AppImage installs its bundled helper to `/usr/local/lib/wraithcs2/` on request. After an AppImage update the app compares helper versions (`wraithcs2-helper --version`) and offers **Update helper** if needed. Packages replace the helper themselves.

### Testing an update locally

Build two AppImages against a local endpoint (test-only config overrides; the shipped config stays HTTPS-only):

```bash
cd apps/desktop
export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/wraithcs2-updater.key)" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.tauri/wraithcs2-updater.key.password)"
CFG='{"plugins":{"updater":{"endpoints":["http://127.0.0.1:8765/latest.json"],"dangerousInsecureTransportProtocol":true}}}'
bun run tauri build --bundles appimage --config "$CFG"                       # 0.1.0 → copy it away
bun run tauri build --bundles appimage --config "$CFG" --config '{"version":"0.1.1"}'
# write latest.json {"version":"0.1.1","platforms":{"linux-x86_64-appimage":{"url":".../new.AppImage","signature":"<.sig contents>"}}}
python3 -m http.server 8765 &   # in the directory with latest.json and the new AppImage
./old.AppImage --update         # downloads, verifies, replaces itself
```
