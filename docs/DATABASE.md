# Database

SQLite at `~/.local/share/wraithcs2/wraithcs2.sqlite3` (WAL mode, `foreign_keys=ON`),
accessed through SQLx with runtime-checked queries. Migrations live in
`crates/database/migrations/` and are embedded with `sqlx::migrate!`. They run
automatically when the app starts, and re-running them is a no-op.

Timestamps are RFC 3339 UTC strings. **No secrets are stored**: WireGuard keys
stay in the 0600 profile files referenced by `vpn_profiles.config_path`.

## Schema

```
vpn_profiles 1 ──< region_profiles            (vpn_profile_id, ON DELETE SET NULL)
vpn_profiles 1 ──< network_measurements        (vpn_profile_id, ON DELETE SET NULL)
vpn_profiles 1 ──< matchmaking_sessions        (vpn_profile_id, ON DELETE SET NULL)
regions      1 ──< relay_endpoints             (region_id, ON DELETE CASCADE)
region_profiles 1 ──< diagnostic_reports       (profile_id, ON DELETE SET NULL)
sdr_snapshots, firewall_changes                (standalone logs)
```

| Table | Purpose | Key columns |
|---|---|---|
| `vpn_profiles` | WireGuard profile metadata | `name` UNIQUE, `interface_name` UNIQUE (≤15), `config_path` UNIQUE, `endpoint`, `expected_country`, `last_exit_ip/country`, `last_connected_at` |
| `region_profiles` | Matchmaking profiles (seeded: Direct Connection, Russia VPN, Custom VPN, Diagnostic Mode) | `profile_type` ∈ direct/russia_vpn/custom_vpn/diagnostic, `country_code`, `vpn_profile_id`, `blocked_pops` (JSON array) |
| `regions` | Valve SDR POPs | `pop_code` UNIQUE, location labels, `location_confidence`, `source`, `sdr_revision`, `first_seen_at`, `last_seen_at`, `removed_at` (POPs that disappear are marked, not deleted) |
| `relay_endpoints` | Relay addresses per POP | `ip_address`, `cidr`, `port_min/max`, `endpoint_type`, `source`, `confidence`, `last_verified_at`; UNIQUE(region_id, ip_address); index on `ip_address` |
| `sdr_snapshots` | One row per successful fetch | `revision`, `sha256`, `source_url`, `fetched_at`, counts, `changes_json` (diff vs previous) |
| `network_measurements` | Every ping summary | `target`, `target_type` ∈ dns_resolver/vpn_endpoint/sdr_relay/custom/gateway/monitor, `pop_code`, `latency_ms` (avg), `min/max`, `jitter_ms`, `packet_loss` (0–100), samples, `interface_name`, `measured_at`; indexes (target, measured_at), (measured_at) |
| `matchmaking_sessions` | Manual match verification records | `mode`, `result` ∈ russian_server/other_server/unknown/failed_to_queue, `server_country/location/ip`, `relay_pop`, `ping_ms`, `packet_loss`, `played_at` |
| `diagnostic_reports` | Stored quick/matchmaking reports (JSON) | `kind`, `profile_id`, `verdict`, `report_json` |
| `firewall_changes` | Audit log and rollback source | `action` ∈ apply/remove/rollback, `status` ∈ applied/failed/dry_run, `plan_json`, `previous_plan_json`, `script`, `message` |

CHECK constraints enforce enums, lengths and ranges. Repositories validate
inputs again (country codes, IPs, POP code lists), and refuse
`result = russian_server` unless `server_country = RU`.

## Transactions

* `sync_sdr`: upserts all POPs, replaces their relays, marks missing POPs removed and records the snapshot, all in one transaction.
* `insert_measurements`: a batch insert (POP sweeps) in one transaction. One invalid row rolls back the whole batch (tested).

## Migrations

Add `crates/database/migrations/NNNN_description.sql`. Never edit an applied
migration. `cargo test -p wraith-database` applies all migrations to an
in-memory database and to a temporary file.

Inspect locally (read-only):

```bash
sqlite3 -readonly ~/.local/share/wraithcs2/wraithcs2.sqlite3 '.tables'
```
