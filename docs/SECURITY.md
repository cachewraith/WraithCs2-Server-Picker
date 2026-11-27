# Security

WraithCs2-Server-Picker touches privileged networking state (routes, DNS via
`wg-quick`, nftables). It is designed so that the large, network-facing GUI
process never runs as root, and the small root component can do only a closed
set of well-validated things.

## Privilege model

| Component | Runs as | Can do |
|---|---|---|
| `wraithcs2-desktop` (GUI + backend) | your user | read interfaces/routes/DNS, ping/traceroute/mtr, HTTPS to the geolocation provider and Steam API, read/write its own files, validate nft scripts in an unprivileged namespace |
| `wraithcs2-helper` | root, only via `pkexec`, one request per process | `firewall_inspect`, `firewall_apply{plan}`, `firewall_remove`, `wg_up{config_path, interface}`, `wg_down{interface}`, `wg_status{interface}` |

* **Escalation:** `pkexec <helper> --stdin-json`. polkit asks for an administrator password on every call (`auth_admin`, nothing cached). Only one privileged call runs at a time.
* **Structured requests only.** The helper receives JSON matching a closed enum (`PrivilegedAction`) and a protocol version. It never receives command lines or nftables scripts; it generates scripts itself. Unknown actions, extra shapes and invalid field values fail deserialization (interface names and IPs are validated types).
* **Re-validation in the helper.** Firewall plans are validated again: public unicast addresses only, at most 4096 elements, DNS servers from `/etc/resolv.conf` protected. WireGuard configs are re-read and checked: absolute path, file name equals `<interface>.conf`, regular file and not a symlink, opened inode equals the checked inode, owned by the invoking user (`PKEXEC_UID`) or root, no group/other permissions, parent directory not group/other-writable, parse succeeds, and no `PreUp/PostUp/PreDown/PostDown` (these would run arbitrary commands as root).
* **TOCTOU:** the helper runs `wg-quick` on a root-owned private copy in `/run/wraithcs2/`, never on the user's file.
* **Scope limits:** `wg_down` only works for interfaces that have a copy in `/run/wraithcs2/` (started by the helper). `wg_up` refuses names of existing interfaces, so your existing `wg0`/`wg1` can never be modified. `wg_status` uses `wg show <if> <field>` and never `dump`, which prints private keys.
* **Helper discovery:** installed helpers (`/usr/lib/wraithcs2/`, `/usr/local/lib/wraithcs2/`) are only used if the binary and its directory are root-owned and not group/other-writable. The development helper (`WRAITHCS2_DEV_HELPER`, user-owned build output) is shown as **untrusted/development** in the UI. Use `scripts/install-helper.sh` for normal use.
* **No root services.** Nothing is installed or started as root by the app. `install-helper.sh` is run by you and asks before using sudo.

## Updates and packaging

* Every release artifact is signed with a minisign key held only by the maintainer (and as a GitHub Actions secret). The app embeds the public key and **refuses unsigned or mis-signed updates**. Update endpoints must be HTTPS.
* Updates never run silently: checking is a single GET to GitHub Releases (can be disabled), and installing needs a click (plus a polkit password for `.deb`/`.rpm`).
* Dev and unpackaged builds cannot self-update.
* `.deb`/`.rpm` install the helper root-owned to `/usr/lib/wraithcs2/` and a polkit policy (`auth_admin`, nothing cached). Their removal scripts (`packaging/linux/deb-prerm.sh`, `rpm-preun.sh`) delete `table inet wraithcs2` and stop app-started tunnels **only on removal**, never on upgrade.
* AppImage "Install helper": the app copies the helper out of the AppImage (a FUSE mount root cannot read) into a private 0700 staging directory, then runs `pkexec install -D -o root -g root -m 0755 <staged> /usr/local/lib/wraithcs2/wraithcs2-helper`. Only fixed arguments and app-controlled paths are used.
* In-app uninstall runs exactly the commands it shows: `pkexec dpkg -r <pkg>` / `pkexec rpm -e <pkg>` (package name read from `dpkg -S` / `rpm -qf` on the running binary and validated), or deleting the AppImage and `pkexec rm -rf /usr/local/lib/wraithcs2`. Data deletion is opt-in and limited to the app's own directories.

## Process execution

* Allow-list of programs (`Tool` enum), resolved from `/usr/bin`, `/usr/sbin`, `/bin`, `/sbin` only, never from `$PATH`.
* Argument vectors only. No shell, no string interpolation.
* Environment cleared and replaced (`PATH`, `LC_ALL=C`).
* Timeouts and an 8 MiB output cap on every call.
* All targets are validated `IpAddr`s. Hostnames are resolved in-process first, so only IP literals reach `ping`/`traceroute`/`mtr`.

## Firewall safety

* Only `table inet wraithcs2` is created, replaced or deleted. The ruleset is never flushed and other tables are only listed (`nft -j list tables`).
* Every change is one `nft -f` transaction (`table …; delete table …; table … {…}`), so it is atomic: all or nothing.
* Chain policy is `accept`. The only drop rule is `ip daddr @relay_block_v4 meta l4proto udp drop` (and v6). Set elements must be public unicast addresses from Valve's SDR config, and the gateway, DNS servers and VPN endpoints are protected. LAN, SSH, DNS, loopback and ICMP are structurally unaffected.
* Preview first: the exact script is shown, validated with `nft -c` in an unprivileged user+network namespace, and identified by SHA-256. Apply requires the same hash (what you reviewed is what gets applied), a "reviewed" checkbox, and polkit authentication.
* **Dry-run mode is on by default.**
* After applying, the helper re-reads the table and restores the previous state automatically if it does not match. The previous plan is stored in `firewall_changes` for manual rollback.
* The app never changes the firewall at startup.

## VPN credential handling

* Imported configs are copied into `~/.local/share/wraithcs2/wireguard/<if>.conf` with `O_EXCL` (never overwrite, no symlink following) and mode 0600 in a 0700 directory. The original file is untouched.
* The parser records only whether `PrivateKey`/`PresharedKey` exist and are well-formed, never their values. Summaries sent to the UI and stored metadata contain no secrets.
* SQLite stores profile metadata (name, provider, endpoint, interface, path) only.
* All helper output and error messages pass through `redact_wireguard_secrets`, and the frontend error type redacts again.
* The app never generates, fetches or distributes VPN endpoints or credentials.

## Network privacy

Outbound requests are limited to:
1. the selected IP-geolocation provider (`ipinfo.io`, `ifconfig.co` or `ipapi.co`, HTTPS): on dashboard load if enabled, on demand, and during diagnostics/VPN verification;
2. `api.steampowered.com` for the SDR config (on demand and every N hours if enabled; 0 disables);
3. ICMP/UDP probes you start, plus the latency monitor (configurable, can be disabled).

The user agent is a generic `WraithCs2-Server-Picker/<version>`. No telemetry, no accounts, no cloud backend.

## Threat model

| Threat | Mitigation |
|---|---|
| Malicious input (UI, configs, API responses) leading to command injection | strict typed validation, no shell, allow-listed tools, argv only; security test suite (`crates/core/tests/security.rs`) |
| Compromised or buggy frontend requesting dangerous root actions | helper accepts only closed actions with validated data; firewall scope fixed to one table; hooks refused; foreign interfaces protected; user authenticates each call |
| Hostile or changed Valve/geolocation JSON | size/time limits, tolerant parsing, every IP validated as public unicast, warnings shown, untrusted text rendered as text (CSP: `script-src 'self'`) |
| Leaking WireGuard private keys | never parsed into memory beyond a presence check; redaction everywhere; tests check JSON/Debug output |
| Locking yourself out (firewall) | drop limited to UDP to Valve relay IPs; protected addresses; dry-run default; atomic apply; auto and manual rollback; emergency command |
| Local attacker swapping the config between check and use | inode check plus root-owned private copy in `/run/wraithcs2` |
| Replacing a user-owned dev helper binary | dev helper clearly flagged; installed helper must be root-owned and locked down |

Out of scope: a local attacker who already has your user account and can type your password into polkit; kernel/WireGuard vulnerabilities; trustworthiness of your VPN provider.

## Recovery procedures

```bash
sudo nft delete table inet wraithcs2                 # remove every app rule, nothing else
sudo wg-quick down /run/wraithcs2/<interface>.conf    # stop an app-started tunnel
./scripts/emergency-restore.sh                       # both of the above, with confirmation
sudo nft list tables; ip -br link; ip route          # verify
```

App data can be removed with `rm -rf ~/.config/wraithcs2 ~/.local/share/wraithcs2 ~/.cache/wraithcs2` (this deletes your imported profile copies and history).
