-- WraithCs2-Server-Picker initial schema.
-- Timestamps are RFC 3339 UTC strings. No secrets are stored in this database:
-- WireGuard private keys stay in the 0600 profile files referenced by config_path.

CREATE TABLE vpn_profiles (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    name              TEXT    NOT NULL UNIQUE CHECK (length(name) BETWEEN 1 AND 64),
    provider          TEXT    CHECK (provider IS NULL OR length(provider) <= 64),
    endpoint          TEXT    CHECK (endpoint IS NULL OR length(endpoint) <= 270),
    interface_name    TEXT    NOT NULL UNIQUE CHECK (length(interface_name) BETWEEN 1 AND 15),
    config_path       TEXT    NOT NULL UNIQUE,
    expected_country  TEXT    CHECK (expected_country IS NULL OR length(expected_country) = 2),
    notes             TEXT    CHECK (notes IS NULL OR length(notes) <= 2000),
    last_exit_ip      TEXT,
    last_exit_country TEXT,
    last_connected_at TEXT,
    created_at        TEXT    NOT NULL,
    updated_at        TEXT    NOT NULL
);

-- Matchmaking profiles (Direct, Russia VPN, Custom VPN, Diagnostic).
CREATE TABLE region_profiles (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    name           TEXT    NOT NULL UNIQUE CHECK (length(name) BETWEEN 1 AND 64),
    country_code   TEXT    CHECK (country_code IS NULL OR length(country_code) = 2),
    city           TEXT    CHECK (city IS NULL OR length(city) <= 64),
    profile_type   TEXT    NOT NULL CHECK (profile_type IN ('direct', 'russia_vpn', 'custom_vpn', 'diagnostic')),
    vpn_profile_id INTEGER REFERENCES vpn_profiles (id) ON DELETE SET NULL,
    -- JSON array of SDR POP codes this profile would filter (opt-in, preview first).
    blocked_pops   TEXT    NOT NULL DEFAULT '[]',
    notes          TEXT    CHECK (notes IS NULL OR length(notes) <= 2000),
    created_at     TEXT    NOT NULL,
    updated_at     TEXT    NOT NULL
);
CREATE INDEX idx_region_profiles_vpn ON region_profiles (vpn_profile_id);

-- Valve SDR points of presence, synchronised from GetSDRConfig.
CREATE TABLE regions (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    pop_code            TEXT    NOT NULL UNIQUE,
    description         TEXT,
    country_code        TEXT,
    country_name        TEXT,
    city                TEXT,
    latitude            REAL,
    longitude           REAL,
    tier                INTEGER,
    partners            INTEGER,
    location_confidence TEXT    NOT NULL,
    source              TEXT    NOT NULL,
    sdr_revision        INTEGER,
    first_seen_at       TEXT    NOT NULL,
    last_seen_at        TEXT    NOT NULL,
    removed_at          TEXT
);
CREATE INDEX idx_regions_country ON regions (country_code);

CREATE TABLE relay_endpoints (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    region_id        INTEGER NOT NULL REFERENCES regions (id) ON DELETE CASCADE,
    ip_address       TEXT    NOT NULL,
    cidr             TEXT    NOT NULL,
    port_min         INTEGER,
    port_max         INTEGER,
    endpoint_type    TEXT    NOT NULL DEFAULT 'sdr_relay',
    source           TEXT    NOT NULL,
    confidence       TEXT    NOT NULL,
    last_verified_at TEXT    NOT NULL,
    UNIQUE (region_id, ip_address)
);
CREATE INDEX idx_relay_endpoints_ip ON relay_endpoints (ip_address);

CREATE TABLE sdr_snapshots (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    revision     INTEGER,
    sha256       TEXT    NOT NULL,
    source_url   TEXT    NOT NULL,
    fetched_at   TEXT    NOT NULL,
    pop_count    INTEGER NOT NULL,
    relay_count  INTEGER NOT NULL,
    changes_json TEXT    NOT NULL DEFAULT '{}'
);
CREATE INDEX idx_sdr_snapshots_time ON sdr_snapshots (fetched_at DESC);

CREATE TABLE network_measurements (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    target           TEXT    NOT NULL,
    target_type      TEXT    NOT NULL CHECK (target_type IN ('dns_resolver', 'vpn_endpoint', 'sdr_relay', 'custom', 'gateway', 'monitor')),
    pop_code         TEXT,
    latency_ms       REAL,
    min_ms           REAL,
    max_ms           REAL,
    jitter_ms        REAL,
    packet_loss      REAL    NOT NULL CHECK (packet_loss BETWEEN 0 AND 100),
    samples_sent     INTEGER NOT NULL,
    samples_received INTEGER NOT NULL,
    method           TEXT    NOT NULL DEFAULT 'icmp',
    interface_name   TEXT,
    vpn_profile_id   INTEGER REFERENCES vpn_profiles (id) ON DELETE SET NULL,
    measured_at      TEXT    NOT NULL
);
CREATE INDEX idx_measurements_target_time ON network_measurements (target, measured_at DESC);
CREATE INDEX idx_measurements_time ON network_measurements (measured_at DESC);

CREATE TABLE matchmaking_sessions (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    mode              TEXT    NOT NULL CHECK (mode IN ('premier', 'competitive', 'wingman', 'casual', 'deathmatch', 'other')),
    vpn_profile_id    INTEGER REFERENCES vpn_profiles (id) ON DELETE SET NULL,
    public_ip_country TEXT,
    server_country    TEXT,
    server_location   TEXT,
    server_ip         TEXT,
    relay_pop         TEXT,
    ping_ms           REAL    CHECK (ping_ms IS NULL OR ping_ms >= 0),
    packet_loss       REAL    CHECK (packet_loss IS NULL OR packet_loss BETWEEN 0 AND 100),
    result            TEXT    NOT NULL CHECK (result IN ('russian_server', 'other_server', 'unknown', 'failed_to_queue')),
    notes             TEXT    CHECK (notes IS NULL OR length(notes) <= 2000),
    played_at         TEXT    NOT NULL,
    created_at        TEXT    NOT NULL
);
CREATE INDEX idx_sessions_played ON matchmaking_sessions (played_at DESC);
CREATE INDEX idx_sessions_vpn ON matchmaking_sessions (vpn_profile_id);

CREATE TABLE diagnostic_reports (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    kind        TEXT    NOT NULL,
    profile_id  INTEGER REFERENCES region_profiles (id) ON DELETE SET NULL,
    verdict     TEXT,
    report_json TEXT    NOT NULL,
    created_at  TEXT    NOT NULL
);
CREATE INDEX idx_reports_kind_time ON diagnostic_reports (kind, created_at DESC);

CREATE TABLE firewall_changes (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    action             TEXT    NOT NULL CHECK (action IN ('apply', 'remove', 'rollback')),
    plan_json          TEXT    NOT NULL,
    previous_plan_json TEXT,
    script             TEXT    NOT NULL,
    status             TEXT    NOT NULL CHECK (status IN ('applied', 'failed', 'dry_run')),
    message            TEXT,
    created_at         TEXT    NOT NULL
);
CREATE INDEX idx_firewall_changes_time ON firewall_changes (created_at DESC);

-- Default matchmaking profiles.
INSERT INTO region_profiles (name, country_code, city, profile_type, notes, created_at, updated_at) VALUES
    ('Direct Connection', NULL, NULL, 'direct', 'No VPN. Baseline measurements from your real connection.', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Russia VPN', 'RU', NULL, 'russia_vpn', 'Full-tunnel WireGuard profile with a Russian exit. Select the VPN profile to use.', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Custom VPN', NULL, NULL, 'custom_vpn', 'Any other WireGuard profile.', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    ('Diagnostic Mode', NULL, NULL, 'diagnostic', 'Measures every Valve POP that publishes relays. No changes to the system.', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
