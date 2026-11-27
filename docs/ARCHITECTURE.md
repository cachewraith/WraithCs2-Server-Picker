# Architecture

## Overview

```
┌──────────────────────────── Tauri window (WebKitGTK) ────────────────────────────┐
│ SvelteKit static SPA (Svelte 5, strict TS)                                        │
│  routes/*  →  lib/stores (central state)  →  lib/services/api.ts (typed invoke)   │
└───────────────────────────────────┬──────────────────────────────────────────────┘
                                    │ Tauri IPC (commands + events)
┌───────────────────────────────────▼──────────────────────────────────────────────┐
│ wraithcs2-desktop (Rust, unprivileged)                                            │
│  commands/  thin handlers: argument checks, approval flags                        │
│  services/  system · diagnostics · sdr · vpn · firewall · matchmaking · verdict   │
│             · monitor · privileged (pkexec client) · updater · uninstall          │
│  state/     AppState: settings, DB pool, HTTP client, runner, SDR cache, helper   │
│  models/    DTOs (mirrored in src/lib/types/api.ts)                               │
└──────┬────────────┬─────────────┬──────────────┬─────────────┬─────────────┬─────┘
       │            │             │              │             │             │
   wraith-config wraith-database wraith-network wraith-sdr  wraith-vpn  wraith-firewall
       └────────────┴──────┬──────┴──────────────┴─────────────┴─────────────┘
                       wraith-core  (validation · exec · stats · redact · geo · protocol)
                                    ▲
                     pkexec ────────┤ one JSON request on stdin
                                    │
                         wraithcs2-helper (root; core + firewall + vpn only)
```

## Crate responsibilities

| Crate | Responsibility | Depends on |
|---|---|---|
| `wraith-core` | Strict parsers (IP, CIDR, hostname, interface, endpoint, country), public-unicast classification, allow-listed shell-free `CommandRunner` (+ `MockRunner`), latency/jitter/loss math, WireGuard secret redaction, haversine, the helper protocol types | serde, ipnet, thiserror |
| `wraith-config` | `Settings` (validated, atomic 0600 save, corrupt files preserved), XDG `AppPaths` | core |
| `wraith-database` | SQLx SQLite pool, embedded migrations, repositories, transactions | core |
| `wraith-network` | Adapters around `ip -j`, `ping`, `traceroute`, `mtr --json`, resolv.conf/`resolvectl`, `/proc`, IP-geolocation HTTPS providers; DNS-leak assessment; dependency report | core, reqwest, tokio (DNS lookup only) |
| `wraith-sdr` | Fetch `GetSDRConfig` (size/time limits), tolerant parsing with warnings, relay validation, location labels from `data/regions/sdr-locations.json`, diffs, cache | core, reqwest |
| `wraith-vpn` | Secret-free `wg-quick` config parser, safe import (`O_EXCL`, 0600), helper-side file validation, `wg show` field parsing | core |
| `wraith-firewall` | Plan validation, deterministic nft rendering limited to `inet wraithcs2`, `nft -j` parsing, backends (`NftBackend`, `MockFirewallBackend`, `NamespacedNftChecker`), `FirewallManager` (apply/verify/auto-rollback) | core |
| `wraithcs2-helper` | Privileged binary: version check, re-validation, dispatch to the firewall manager / `wg-quick` / `wg show` | core, firewall, vpn |
| `wraithcs2-desktop` | Tauri app: orchestration, persistence, events | all of the above |

### Dependency rules

* `core` depends on nothing internal and has no async runtime, so the helper stays tiny.
* Domain crates depend only on `core`. They do not know about Tauri, the database or each other.
* `database` takes neutral input structs (e.g. `PopRecord`), so it does not depend on `sdr`.
* Only the desktop crate composes crates. Only the helper runs as root.
* Operating-system interaction goes through `CommandRunner` (process execution) or plain functions that take a procfs root, so parsers and logic are unit-tested with mocks and fixtures.

## Data flow examples

**Dashboard load.** `app.start()` subscribes to `monitor:sample`, then calls `get_app_info`, `get_settings`, `get_system_status` (`ip -j`, `/proc` scan, resolv.conf) and, if enabled, `get_public_ip` (one HTTPS request to the selected provider).

**Matchmaking diagnostics.** `run_matchmaking_diagnostics(profile)` → `services::matchmaking::run`: DB lookups → config parse → `ip` interface and route lookups → public IP → DNS-leak assessment → route lookups for relays → baseline pings → POP sweep (bounded concurrency 8, 20 s cooldown) → `verdict::evaluate` (pure, tested) → report stored in `diagnostic_reports`. Each step emits `diagnostics:progress`.

**Firewall apply.** `firewall_preview` maps POP codes to relay IPs (SDR data only), validates against protected addresses (DNS servers, gateway, VPN endpoints), renders the script, checks it with `nft -c` inside `unshare --user --map-root-user --net`, and returns the script with its SHA-256. `firewall_apply(request, sha)` re-renders, refuses a hash mismatch, records a dry run or calls the helper (`FirewallApply{plan}`). The helper re-validates, snapshots the current table, runs `nft -c`, applies atomically, verifies, and rolls back automatically on mismatch. The previous plan is stored in `firewall_changes` for manual rollback.

**VPN connect.** `preview_vpn_connect` lists what will change and any blockers. `connect_vpn(id, approved=true)` → helper `WgUp{config_path, interface}`. The helper validates ownership, mode and symlinks, refuses hooks, copies the file to `/run/wraithcs2/<if>.conf` (root, 0600) and runs `wg-quick up` on that copy. The app then checks interface state, routing, exit IP and country, and connectivity.

**Updates.** `services/updater.rs` wraps `tauri-plugin-updater`. `InstallKind::detect()` reads the bundle marker (AppImage/deb/rpm); dev builds are blocked. `check` fetches the signed `latest.json` from GitHub Releases; `install` downloads, verifies the minisign signature, installs and emits `update:progress`. The same code backs the GUI (Settings → Updates, `update:available` on startup) and the CLI (`--check-update`, `--update`). In CLI mode the Tauri app starts with no window and exits when done.

**Helper lifecycle.** `services/privileged.rs` discovers the packaged (`/usr/lib/wraithcs2`) or locally installed (`/usr/local/lib/wraithcs2`) helper, checks ownership and `--version` (protocol compatibility), and installs the AppImage-bundled helper on request.

## Frontend structure

* `lib/types/api.ts`: types mirroring Rust DTOs.
* `lib/services/api.ts`: the only module that calls `invoke`.
* `lib/stores/app.svelte.ts`: central rune-based state (status, settings, public IP, monitor samples). `toasts.svelte.ts` holds notifications.
* `lib/components/nav.ts`: navigation model shared by the rail, the Ctrl+K command palette and the Ctrl+1–8 shortcuts.
* Signature UI: `PathStrip` (This PC → Router → Tunnel → Internet exit → Valve relay, on every page), `Readiness` (setup checklist with one-click fixes), `PopPicker` (per-POP off/observe/block).
* `lib/components/`: presentational components (Sidebar, TopBar, ConnectionStatus, RegionCard, LatencyChart, PingMonitor, VPNProfileCard, FirewallRuleList, DiagnosticReport, MatchHistoryTable, ConfirmationDialog, ToastNotification, StatusBadge, …). They hold no business logic.
* `routes/`: one page per sidebar entry.

Every number shown comes from a backend command or event. No sample data is rendered.
