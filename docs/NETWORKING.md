# Networking

## Matchmaking limitations (read this first)

* **CS2 has no region selector.** Valve's matchmaker places you based on its own data, including your measured pings to Valve data centers. This app cannot change that decision and never claims to.
* **SDR hides the game server.** With Steam Datagram Relay, your client talks to Valve relay addresses (POPs). The real server address is not exposed, so "server location" is *Unknown* unless you confirm it in game.
* **Valve publishes no POP in Russia.** `GetSDRConfig?appid=730` revision 1794268433 (fetched 2026-11-27) lists 53 POPs and none has a Russian location. By great-circle distance, the nearest POPs with relays to Moscow are Helsinki/Stockholm/Warsaw. The Server Regions page computes this live from the current config.
* **Public IP country ≠ relay location ≠ server location ≠ preference.** The UI keeps these four apart and labels IP geolocation as an *estimate*.
* **Latency cost.** Measured from the reference Metfone connection on 2026-11-27: Singapore ≈ 32 ms, Hong Kong ≈ 67 ms, Amsterdam ≈ 202 ms, Warsaw ≈ 225 ms, Stockholm ≈ 228 ms. A Russian VPN adds the Cambodia→Russia leg before reaching a European POP, so expect roughly 250 ms or more.
* **Blocking relays** (region filter) only makes POPs unreachable for CS2. It can stop you from being matched on nearby data centers, but it cannot create a Russian one.

## Steam Datagram Relay inspection

Source: `https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid=730`, documented in context by
[Valve's SDR docs](https://partner.steamgames.com/doc/features/multiplayer/steamdatagramrelay).
The response is not a versioned public contract, so the parser (`crates/sdr`) is defensive:

| Field (observed 2026-11-27) | Use |
|---|---|
| `revision` | change detection (number or numeric string accepted) |
| `pops.<code>.desc` | free-text location → country/city labels (`data/regions/sdr-locations.json`, confidence *parsed*) |
| `pops.<code>.geo` | `[longitude, latitude]`, distances |
| `pops.<code>.relays[].ipv4` (`ipv6` accepted) and `port_range` | relay addresses (validated public unicast, stored as /32 or /128) |
| `pops.<code>.aliases`, `tier`, `partners` | displayed as-is |
| `typical_pings` | parsed (POP-to-POP reference values) |
| `certs`, `relay_public_key`, `revoked_keys`, `p2p_share_ip` | ignored |

Only `pops` (an object) is required. Invalid POPs or relays are skipped with warnings. Unknown fields are reported in the UI so schema changes are visible. A failed fetch never replaces a good cache. Responses are limited to 4 MiB and 20 s. The raw body is cached in `~/.cache/wraithcs2/sdr-config-730.json` with SHA-256 and timestamp, and every successful fetch is stored in `sdr_snapshots` with a diff.

Fixtures: `tests/fixtures/sdr/getsdrconfig_730_2026-11-27.json` is a real response. Tests also cover missing fields, malformed JSON, schema changes, injection strings in relay fields, HTTP 503, HTML bodies and `success:false`.

## Latency measurements

* ICMP echo through iputils `ping` (unprivileged via `net.ipv4.ping_group_range`), 200 ms minimum interval.
* **Jitter** = mean absolute difference between consecutive RTTs (RFC 3393 IPDV, averaged). It needs ≥2 replies, otherwise it is shown as "—", not 0.
* **Packet loss** = (sent − received) / sent.
* POP sweeps ping one relay per POP (4 echoes, 8 in parallel) with a 20-second cooldown to avoid excessive probing.
* These are ICMP RTTs to relay addresses. CS2 uses its own SDR UDP pings, so values can differ.

## Linux routing inspection

Read-only commands, run as your user:

| Purpose | Command |
|---|---|
| interfaces, WireGuard detection | `ip -j -d addr show` (`linkinfo.info_kind == "wireguard"`) |
| default routes | `ip -j -4 route show default`, `ip -j -6 route show default` |
| main table / policy rules | `ip -j -4 route show`, `ip -j -4 rule show` |
| which interface would carry a packet | `ip -j route get <ip>` (respects policy rules, so it detects wg-quick full tunnels) |
| DNS | `/etc/resolv.conf`; `resolvectl dns` when the systemd-resolved stub is used |

"Routed through the VPN" means `ip route get 1.1.1.1` (and the sampled relay addresses) resolve to the WireGuard interface.

### DNS leak check

Local and routing-based: for each configured DNS server, the app checks which interface the kernel would use. If the VPN is a full tunnel but a DNS server is reached via the physical interface (for example a LAN router), a leak is likely. No external leak-test service is contacted. Applications with their own resolver (browser DNS-over-HTTPS) are not covered.

## WireGuard

* Full-tunnel `wg-quick` profiles are the supported mode (`AllowedIPs = 0.0.0.0/0[, ::/0]`). wg-quick then installs its fwmark policy routing, and the app does not rewrite routing rules itself.
* Split tunnels can be imported but are flagged: Steam traffic may bypass them.
* `DNS =` in a profile makes wg-quick call `resolvconf` (package `openresolv`). The preview tells you DNS will change before you connect.
* Connect: helper → validated root-owned copy `/run/wraithcs2/<if>.conf` → `wg-quick up <copy>`. Disconnect: `wg-quick down <copy>`, which restores routes and DNS.
* Verification after connecting: interface up, internet route via the interface, exit IP and country estimate, ping to 1.1.1.1.
* Existing interfaces not created by the app (e.g. your `wg0`, `wg1`) are listed read-only and can never be stopped or modified.

## nftables

Table `inet wraithcs2`, chain `output` (`type filter hook output priority filter; policy accept;`):

```
set relay_block_v4   { type ipv4_addr; elements = { … } }            # optional region filter
set relay_observe_v4 { type ipv4_addr; counter; elements = { … } }   # per-relay packet counters
ip daddr @relay_block_v4 meta l4proto udp counter drop comment "wraithcs2 region filter"
ip daddr @relay_observe_v4 counter comment "wraithcs2 relay observation"
```

(plus `ip6` equivalents when IPv6 relays exist). The output hook sees the original destination before WireGuard encapsulation, so observation and filtering work with or without the VPN. **Relay observation** is the legitimate way to answer "which relay is CS2 using?": queue a match, then inspect the counters. A rising counter means this machine sent packets to that Valve POP.

See [SECURITY.md](SECURITY.md#firewall-safety) for the safety guarantees.

## IP geolocation

Selectable providers, HTTPS only: `ipinfo.io/json` (country ISO, `org` → ASN + ISP), `ifconfig.co/json` (`country_iso`, `asn_org`), `ipapi.co/json/` (`country_code`, `org`; rate-limited). Responses are validated (IP literal, ISO alpha-2 country). Errors and rate limits are shown as errors, never guessed around. Results are always labelled *Estimate*.
