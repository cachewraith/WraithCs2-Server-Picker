# WraithCs2-Server-Picker

A Linux desktop application (Tauri 2 + Svelte 5 + Rust) for Ubuntu, Debian, Fedora and Arch for investigating and
safely managing the network conditions that influence **Counter-Strike 2
matchmaking**. It was built for a player in Cambodia (Metfone) who wants to
explore Russian matchmaking through a WireGuard VPN.

> **What this tool cannot do.** It cannot force or guarantee matchmaking in any
> region. Valve's matchmaker chooses the data center. Steam Datagram Relay (SDR)
> hides the real game-server address. CS2 has no region selector. **Valve's
> current SDR configuration lists no relay site (POP) inside Russia**: as of
> revision 1794268433 (2026-11-27), the nearest published POPs to Moscow are
> Helsinki, Warsaw and Stockholm. Blocking relays only removes data centers
> from what CS2 can reach. It never selects one.
>
> This is **not** a cheat, game modification, packet manipulator or VAC bypass.
> It never reads game memory, touches CS2 files, or alters game traffic.

## Screenshots

_Placeholder: add screenshots of Dashboard, Matchmaking and Server Regions here._

## Features

| Area | What it does | Privileges |
|---|---|---|
| Dashboard | Public IP and country (labelled as an estimate), ISP, VPN state, egress interface, default route, Steam/CS2 process state, live latency/jitter/loss chart, selected profile, last diagnostics | none |
| Matchmaking | Direct / Russia VPN / Custom VPN / Diagnostic profiles; a 10-step read-only workflow that answers the nine questions separately (public-IP country ≠ relay location ≠ server location ≠ preference) and gives an honest verdict | none |
| Server Regions | Valve SDR POPs from `GetSDRConfig?appid=730`: relay IPs/CIDRs, ports, source, revision, last update, confidence, change detection, local cache; nearest POPs to Russia with distance and physical minimum RTT | none |
| Network Diagnostics | ping, jitter, loss, traceroute, mtr, DNS lookup, route lookup, interfaces, routes and policy rules, DNS configuration, stored history with charts | none |
| VPN Profiles | Import WireGuard `.conf` files (validated, 0600 private copy, never overwritten), edit metadata, preview, connect/disconnect via `wg-quick`, verify exit IP/country, peer status | polkit prompt to connect/disconnect/peer status |
| Firewall | One app-owned nftables table `inet wraithcs2`: relay observation counters (which POPs CS2 actually talks to) and optional region filters (drop outbound UDP to chosen POPs). Preview with real `nft -c` validation in an unprivileged namespace, hash-pinned approval, dry-run mode (default), atomic apply, auto-rollback on verification failure, manual rollback, audit log | polkit prompt for inspect/apply |
| Match History | Manual records of real matches (mode, time, VPN, exit country, relay POP, server IP/location if confirmed, ping, loss, result). "Russian server" can only be recorded with server country RU | none |
| Settings | Measurements, external services, dry-run, **updates** (signed, in-app), privileged helper (one-click install for the AppImage), dependencies with distro-specific commands, **uninstall** | polkit prompt for update/uninstall of packages |

## Architecture

```
apps/desktop/            Tauri 2 app: SvelteKit (static SPA, Svelte 5, strict TS) + Rust backend
  src/                   routes/ (pages) · lib/{components,layouts,stores,services,types,utils}
  src-tauri/src/         commands/ (thin) · services/ (orchestration) · models/ · state/ · errors/
crates/
  core/                  validation, allow-listed exec, stats, redaction, helper protocol
  config/                settings + XDG paths
  database/              SQLx/SQLite migrations + repositories
  network-monitor/       ping/traceroute/mtr/ip/DNS/public IP/process/dependency adapters
  sdr/                   GetSDRConfig fetch, tolerant parsing, cache, diff, location labels
  vpn/                   wg-quick config parser (secret-free), import, helper-side validation
  firewall/              nft plan validation, rendering, parsing, backends (real/mock/namespace)
  helper/                wraithcs2-helper: the only code that runs as root (via pkexec)
data/regions/            location-name mapping and reference cities (no invented relays)
tests/fixtures/          real SDR response, sanitized geolocation responses, WireGuard fixtures
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Install (Ubuntu, Debian, Fedora, Arch)

One line, picks the right package for your distribution from the latest release:

```bash
curl -fsSL https://raw.githubusercontent.com/cachewraith/WraithCs2-Server-Picker/main/scripts/install.sh | bash
```

Or download from [Releases](https://github.com/cachewraith/WraithCs2-Server-Picker/releases):

| Distribution | File | Install |
|---|---|---|
| Ubuntu 22.04+, Debian 12+, Mint, Pop!_OS | `.deb` | `sudo apt install ./WraithCs2-Server-Picker_*_amd64.deb` |
| Fedora 38+, RHEL-likes | `.rpm` | `sudo dnf install ./WraithCs2-Server-Picker-*.x86_64.rpm` |
| Arch, Manjaro, EndeavourOS, others | `.AppImage` | `chmod +x WraithCs2-Server-Picker_*.AppImage` and run it (needs FUSE 2: `fuse2` / `libfuse2t64` / `fuse-libs`) |

The `.deb`/`.rpm` include the privileged helper (root-owned in `/usr/lib/wraithcs2/`). The AppImage carries it inside and installs it with one click (Overview → Setup, or Settings → Privileged helper).

Optional runtime tools are suggested by the packages. The app's **Settings → System** shows what's missing with the exact `apt` / `dnf` / `pacman` command. VPN connect and firewall changes need a polkit agent (GNOME/KDE/Cinnamon/XFCE have one; on Hyprland/Sway install `hyprpolkitagent` or `polkit-gnome`).

### Updates

**Settings → Updates** (or the update badge in the sidebar) checks GitHub Releases, shows release notes, downloads, verifies the signature against the public key built into the app and installs:

* AppImage: replaced in place, then **Restart now**.
* `.deb` / `.rpm`: installed with `pkexec dpkg -i` / `pkexec rpm -U` (asks for your password).

Terminal: `wraithcs2-desktop --check-update`, `wraithcs2-desktop --update`. Startup checks can be turned off in Settings.

### Uninstall

**Settings → Uninstall** shows the exact command and runs it (`dpkg -r`, `rpm -e`, or deleting the AppImage and its helper). Package removal also deletes the app's nftables table and stops tunnels it started. Optionally deletes your app data. From a terminal: `bash scripts/install.sh uninstall`.

## Building from source

```bash
./scripts/check-deps.sh      # prints the apt / dnf / pacman command for anything missing
./scripts/dev.sh             # install frontend deps if needed, build the dev helper, start the app
./scripts/dev.sh --full      # same, but run fmt/clippy/tests/frontend checks first
./scripts/test.sh            # cargo fmt --check, clippy -D warnings, cargo test, svelte-check, vite build
./scripts/build.sh           # release binaries
./scripts/build.sh --bundle  # .AppImage, .deb, .rpm (signed for the updater if the key is present)
```

Build dependencies:

| Family | Command |
|---|---|
| Arch | `sudo pacman -S --needed rust bun webkit2gtk-4.1 gtk3 libsoup3 librsvg openssl pkgconf base-devel` |
| Debian/Ubuntu | `sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev libssl-dev` + [rustup](https://rustup.rs) + bun or npm |
| Fedora | `sudo dnf install gcc pkgconf-pkg-config webkit2gtk4.1-devel gtk3-devel libsoup3-devel librsvg2-devel openssl-devel` + rustup + bun or npm |

Releasing is `./scripts/release.sh X.Y.Z` followed by pushing the tag. See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#releases-and-updates).

## First Russian VPN test

1. Get a WireGuard config with a Russian exit from a provider you trust. The app never supplies VPN endpoints or credentials.
2. On **Matchmaking**, run **Direct Connection** once to record a baseline. From this Metfone connection, measured on 2026-11-27: Singapore ≈ 32 ms, Hong Kong ≈ 67 ms, Stockholm/Warsaw ≈ 225 ms.
3. On **VPN Profiles**, import the file, set expected country `RU`, press **Connect…**, review what changes (default route, DNS), then authenticate.
4. On **Matchmaking**, select **Russia VPN**, assign the profile, save, and run diagnostics. A meaningful result needs: interface up, internet routed through it, exit country estimate RU, no DNS leak, and the lowest-latency POPs being the ones near Russia (hel/sto/waw/vie/fra).
5. Expect high latency. Traffic goes Cambodia → Russia → a European POP, so ~250 ms or more is plausible. If CS2's *Max Acceptable Matchmaking Ping* is lower, those data centers may be skipped.
6. Optional: on **Firewall**, observe all POPs (dry-run off), queue, then inspect the counters to see which relays carried traffic.
7. Record the match in **Match History**. Leave the server location *Unknown* unless you confirmed it.

## Troubleshooting

See [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md). Quick fixes:

* **"No polkit authentication agent"**: Settings → Privileged helper shows the fix for your desktop.
* **AppImage won't start**: install FUSE 2 (`fuse2` on Arch, `libfuse2t64` on Ubuntu 24.04, `fuse-libs` on Fedora).
* **Blank window on Wayland/NVIDIA**: `WEBKIT_DISABLE_DMABUF_RENDERER=1` (set by `dev.sh`).
* **wg-quick fails with resolvconf errors**: `sudo pacman -S openresolv`.

## Security warnings

* VPN connect/disconnect and firewall changes run as root through a small helper started with `pkexec`. Each action shows a preview and needs your password.
* The app only ever changes the nftables table `inet wraithcs2` and WireGuard interfaces it started itself. **Emergency recovery:** `sudo nft delete table inet wraithcs2` or `./scripts/emergency-restore.sh`.
* Private keys are never displayed, logged, stored in SQLite or sent to the UI.
* Outbound requests: the geolocation provider you choose (reveals your IP to it) and `api.steampowered.com`. No telemetry.

Details: [docs/SECURITY.md](docs/SECURITY.md) · [docs/NETWORKING.md](docs/NETWORKING.md) · [docs/DATABASE.md](docs/DATABASE.md)

## License

MIT. See [LICENSE](LICENSE).
