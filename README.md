# WraithCs2-Server-Picker

A Linux desktop application (Tauri 2 + Svelte 5 + Rust) for investigating and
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
| Settings | Geolocation provider, monitor interval and target, ping count, SDR refresh, dry-run, dependency and helper status | none |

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

## Requirements (Arch Linux)

```bash
# build
sudo pacman -S --needed rust bun webkit2gtk-4.1 gtk3 libsoup3 librsvg openssl pkgconf base-devel
# runtime tools (ip and ping are required, the rest enable features)
sudo pacman -S --needed iproute2 iputils traceroute mtr nftables wireguard-tools polkit util-linux openresolv
# a polkit agent so pkexec can ask for your password (Hyprland)
sudo pacman -S --needed hyprpolkitagent
echo 'exec-once = systemctl --user start hyprpolkitagent' >> ~/.config/hypr/hyprland.conf
```

`npm` works instead of Bun. `./scripts/check-deps.sh` reports exactly what is missing.

## Installation and running

```bash
./scripts/check-deps.sh      # verify dependencies (never installs, never needs root)
./scripts/dev.sh             # install frontend deps if needed, build the dev helper, start the app
./scripts/dev.sh --full      # same, but run fmt/clippy/tests/frontend checks first
```

Optional, for VPN and firewall features without a development helper:

```bash
./scripts/install-helper.sh  # asks before using sudo; installs /usr/local/lib/wraithcs2/wraithcs2-helper
```

## Development

```bash
./scripts/test.sh            # cargo fmt --check, clippy -D warnings, cargo test, svelte-check, vite build
cargo test -p wraith-network --test live -- --ignored --nocapture   # optional live checks (contacts ipinfo.io, pings relays)
```

See [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Build

```bash
./scripts/build.sh           # release binaries: target/release/wraithcs2-desktop and wraithcs2-helper
./scripts/build.sh --bundle  # also .deb/.rpm/AppImage
```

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

* **"No polkit authentication agent"**: install and start `hyprpolkitagent` (above).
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
