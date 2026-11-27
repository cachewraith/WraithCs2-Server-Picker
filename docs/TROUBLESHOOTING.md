# Troubleshooting

## Missing dependencies

Run `./scripts/check-deps.sh` (or open Settings → System). It prints one `apt` / `dnf` / `pacman`
command for everything missing on your distribution. Required: `rust`, `bun` or `npm`, `webkit2gtk-4.1`,
`gtk3`, `libsoup3`, `librsvg`, `openssl`, `iproute2`, `iputils`. Everything else
enables optional features, and the Settings page shows which feature each tool
powers.

**`Found version mismatched Tauri packages`** when running `tauri dev`: the Rust
crates and npm packages drifted apart. Run `cargo update -p tauri -p tauri-plugin-dialog`
and `bun update @tauri-apps/api @tauri-apps/plugin-dialog @tauri-apps/cli` so both
sides share the same major.minor.

**Blank or white window (Wayland, NVIDIA):** start with
`WEBKIT_DISABLE_DMABUF_RENDERER=1` (`dev.sh` sets it). If the problem persists, try
`WEBKIT_DISABLE_COMPOSITING_MODE=1`.

## Installing and updating

* **AppImage does not start**: install FUSE 2: `fuse2` (Arch), `libfuse2t64` (Ubuntu 24.04) / `libfuse2` (older Ubuntu/Debian), `fuse-libs` (Fedora). Or run `./WraithCs2-Server-Picker*.AppImage --appimage-extract-and-run`.
* **"Could not fetch a valid release JSON"**: no release has been published yet, GitHub is unreachable, or a proxy blocks it. The app keeps working; try later or update manually from the Releases page.
* **"signature verification failed"**: the download does not match the app's built-in key. Do not install it; download the release manually and check it.
* **`.deb`/`.rpm` update asks for a password and fails**: a polkit agent is required (`pkexec dpkg -i` / `pkexec rpm -U`). Without one the updater falls back to zenity/kdialog or terminal `sudo`.
* **AppImage update fails with "permission denied"**: the AppImage file must be writable by you (keep it in `~/.local/bin` or `~/Applications`, not `/opt`).
* **"Development build: update with git pull"**: source builds never self-update.
* **Helper outdated after an update**: Settings → Privileged helper → Update helper (AppImage), or reinstall the package.

## Privileged actions fail

| Message | Fix |
|---|---|
| "no polkit authentication agent is running" | `sudo pacman -S hyprpolkitagent`, add `exec-once = systemctl --user start hyprpolkitagent` to `hyprland.conf`, start it now with `systemctl --user start hyprpolkitagent`. The app re-detects agents before each privileged action. |
| "privileged helper not installed" | Use `./scripts/dev.sh` (development helper) or `./scripts/install-helper.sh`. |
| "… exists but is not root-owned" | Reinstall with `install-helper.sh`; the helper must be `root:root 0755` in a root-owned directory. |
| "authentication was cancelled or not authorized" | You dismissed the prompt or are not an administrator (member of `wheel`). |

## VPN connection failures

* **Preview shows blockers.** Read them. Common ones: the interface name already exists (pick another name on import), hooks in the config (remove `PreUp/PostUp/PreDown/PostDown` from your copy and re-import), `DNS=` without `openresolv`.
* **`wg-quick up failed`** (the redacted log is shown):
  * `resolvconf: signature mismatch` / `Failed to set DNS` → `sudo pacman -S openresolv`, or remove `DNS=` and set DNS yourself.
  * `RTNETLINK answers: Address already in use` → another tunnel uses the same address or routes. Disconnect it.
  * `Unable to modify interface: Protocol not supported` → the WireGuard kernel module is unavailable (`modprobe wireguard`, or reboot after a kernel update).
* **Connected but "not routed through the VPN".** The profile is a split tunnel (`AllowedIPs` lacks `0.0.0.0/0`) or uses `Table = off`.
* **Exit country is not RU.** The provider's server is elsewhere or the geolocation database disagrees. Try another provider in Settings. All providers are estimates.
* **No handshake** (Peer status shows "never"). The endpoint is unreachable or blocked by your ISP, or the keys are wrong. Ping the endpoint on Network Diagnostics. Try a different port or server from your provider.
* **Stuck tunnel:** `sudo wg-quick down /run/wraithcs2/<interface>.conf`.

## DNS issues

* "DNS queries would bypass …": your resolver (often the router, e.g. `192.168.1.1`) is reached via the physical interface. Add `DNS = <vpn resolver>` to the profile (requires openresolv) or point the system at a resolver routed through the tunnel.
* systemd-resolved users: the app reads `resolvectl dns` when `/etc/resolv.conf` points at `127.0.0.53`.
* DNS lookups failing on Diagnostics: check the "DNS configuration" panel, then `getent hosts example.com` in a terminal.

## Firewall problems

* **"Syntax check unavailable"**: unprivileged user namespaces are disabled (`sysctl kernel.unprivileged_userns_clone`). The helper still runs `nft -c` before applying.
* **"the rules changed since you reviewed them"**: SDR data, settings or the protected-address list changed after the preview. Preview again.
* **Nothing happens when applying**: dry-run mode is on (default). Turn it off in Settings.
* **Undo everything:** `sudo nft delete table inet wraithcs2` or `./scripts/emergency-restore.sh`. Your own tables are never touched.
* **Lost connectivity after a region filter** (should not be possible, since only UDP to Valve relays is dropped): run the command above, then report the preview script.

## CS2 diagnostics

* **Steam/CS2 shown as not running.** Detection uses exact process names `steam` and `cs2` from `/proc`. Flatpak or Proton setups may use different names.
* **Valve POPs don't answer pings.** Some relays may drop ICMP even though SDR works, and they show as 100 % loss. Compare with other POPs.
* **SDR refresh fails.** The Steam Web API may be down or blocked. Cached data stays in use, and the error and last successful update time are shown on Server Regions.
* **"a POP sweep ran Ns ago"**: sweeps are rate-limited to one per 20 s on purpose.
* **Which data center did I play on?** Enable relay observation (Firewall → Observe all POPs, dry-run off), play, then Inspect: the POP with rising counters carried your traffic. The game server's own location stays hidden behind SDR.

## Logs

Run with `WRAITHCS2_LOG=debug ./scripts/dev.sh` to see every executed command
(arguments only; stdin and secrets are never logged).
