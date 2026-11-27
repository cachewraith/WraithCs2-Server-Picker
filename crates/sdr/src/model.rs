//! Tolerant parser for Valve's `ISteamApps/GetSDRConfig` response.
//!
//! The response format is not a documented, versioned contract, so:
//! * only `pops` (an object) is required; every other field is optional,
//! * every individual POP / relay is parsed independently and invalid entries
//!   are skipped with a warning instead of failing the whole document,
//! * unknown fields are counted and reported so schema changes are visible,
//! * every relay address is validated as a public unicast IP.
//!
//! A POP ("point of presence") is a Valve relay cluster. It is **not** proof of
//! where a CS2 match server is; SDR hides game-server addresses behind relays.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::IpAddr;

use serde::Serialize;
use serde_json::{Map, Value};
use wraith_core::Confidence;
use wraith_core::validate::{is_public_unicast, parse_ip};

use crate::location::{PopLocation, parse_location};
use crate::{SdrError, SdrResult};

const KNOWN_TOP_LEVEL: &[&str] = &[
    "revision",
    "pops",
    "certs",
    "p2p_share_ip",
    "relay_public_key",
    "revoked_keys",
    "typical_pings",
    "success",
];
const KNOWN_POP_FIELDS: &[&str] = &["desc", "geo", "partners", "tier", "relays", "aliases"];
const KNOWN_RELAY_FIELDS: &[&str] = &["ipv4", "ipv6", "port_range"];

/// One relay endpoint inside a POP.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Relay {
    pub address: IpAddr,
    pub port_min: Option<u16>,
    pub port_max: Option<u16>,
}

/// One Valve point of presence.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pop {
    /// Short code such as `sto`, `hkg`, `sgp`.
    pub code: String,
    pub description: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub tier: Option<i64>,
    pub partners: Option<i64>,
    pub aliases: Vec<String>,
    pub relays: Vec<Relay>,
    pub location: PopLocation,
    /// Field names not recognised by this version.
    pub unknown_fields: Vec<String>,
}

impl Pop {
    /// Whether Valve publishes relay addresses for this POP.
    pub fn has_relays(&self) -> bool {
        !self.relays.is_empty()
    }
}

/// Typical POP-to-POP round trip time published by Valve.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TypicalPing {
    pub from: String,
    pub to: String,
    pub ms: u32,
}

/// Parsed configuration.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SdrConfig {
    pub revision: Option<u64>,
    pub success: Option<bool>,
    pub pops: Vec<Pop>,
    pub typical_pings: Vec<TypicalPing>,
    /// Field names present at top level but not recognised.
    pub unknown_top_level: Vec<String>,
    /// Problems found while parsing (skipped entries etc.).
    pub warnings: Vec<String>,
}

impl SdrConfig {
    /// Find a POP by code or alias.
    pub fn pop(&self, code: &str) -> Option<&Pop> {
        self.pops
            .iter()
            .find(|p| p.code == code || p.aliases.iter().any(|a| a == code))
    }

    /// Map relay address -> POP code.
    pub fn relay_index(&self) -> HashMap<IpAddr, &str> {
        self.pops
            .iter()
            .flat_map(|p| p.relays.iter().map(move |r| (r.address, p.code.as_str())))
            .collect()
    }

    /// Every relay address in the config.
    pub fn all_relay_addresses(&self) -> BTreeSet<IpAddr> {
        self.pops
            .iter()
            .flat_map(|p| p.relays.iter().map(|r| r.address))
            .collect()
    }

    /// Total number of relays.
    pub fn relay_count(&self) -> usize {
        self.pops.iter().map(|p| p.relays.len()).sum()
    }

    /// POPs whose parsed country equals `code`.
    pub fn pops_in_country<'a>(&'a self, code: &'a str) -> impl Iterator<Item = &'a Pop> + 'a {
        self.pops
            .iter()
            .filter(move |p| p.location.country_code.as_deref() == Some(code))
    }

    /// POPs ordered by great-circle distance from a point.
    pub fn nearest_pops(&self, lat: f64, lon: f64) -> Vec<(&Pop, f64)> {
        let mut v: Vec<_> = self
            .pops
            .iter()
            .filter_map(|p| {
                Some((
                    p,
                    wraith_core::geo::haversine_km(lat, lon, p.latitude?, p.longitude?),
                ))
            })
            .collect();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v
    }
}

/// Parse a raw JSON document.
pub fn parse_sdr_config(raw: &str) -> SdrResult<SdrConfig> {
    let root: Value =
        serde_json::from_str(raw).map_err(|e| SdrError::Malformed(format!("invalid JSON: {e}")))?;
    let obj = root
        .as_object()
        .ok_or_else(|| SdrError::Malformed("top level is not an object".into()))?;
    let pops_obj = obj.get("pops").and_then(Value::as_object).ok_or_else(|| {
        SdrError::Malformed("missing `pops` object; the response format may have changed".into())
    })?;

    let mut warnings = Vec::new();
    let revision = match obj.get("revision") {
        None => None,
        Some(v) => v
            .as_u64()
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
            .or_else(|| {
                warnings.push("`revision` has an unexpected type".into());
                None
            }),
    };
    let unknown_top_level: Vec<String> = obj
        .keys()
        .filter(|k| !KNOWN_TOP_LEVEL.contains(&k.as_str()))
        .map(|k| truncate(k))
        .collect();

    let mut pops = Vec::with_capacity(pops_obj.len());
    for (code, value) in pops_obj {
        if !valid_code(code) {
            warnings.push(format!(
                "skipped POP with invalid code {:?}",
                truncate(code)
            ));
            continue;
        }
        match value.as_object() {
            Some(p) => pops.push(parse_pop(code, p, &mut warnings)),
            None => warnings.push(format!("POP {code}: not an object, skipped")),
        }
    }
    pops.sort_by(|a, b| a.code.cmp(&b.code));

    let typical_pings = obj
        .get("typical_pings")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|e| {
                    let a = e.as_array()?;
                    let (from, to) = (a.first()?.as_str()?, a.get(1)?.as_str()?);
                    let ms = u32::try_from(a.get(2)?.as_u64()?).ok()?;
                    (valid_code(from) && valid_code(to)).then(|| TypicalPing {
                        from: from.into(),
                        to: to.into(),
                        ms,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(SdrConfig {
        revision,
        success: obj.get("success").and_then(Value::as_bool),
        pops,
        typical_pings,
        unknown_top_level,
        warnings,
    })
}

fn parse_pop(code: &str, p: &Map<String, Value>, warnings: &mut Vec<String>) -> Pop {
    let description = p
        .get("desc")
        .and_then(Value::as_str)
        .map(|s| s.chars().take(120).collect::<String>());
    // `geo` is [longitude, latitude].
    let (longitude, latitude) = match p.get("geo").and_then(Value::as_array) {
        Some(g) if g.len() >= 2 => {
            let lon = g[0].as_f64().filter(|v| (-180.0..=180.0).contains(v));
            let lat = g[1].as_f64().filter(|v| (-90.0..=90.0).contains(v));
            if lon.is_none() || lat.is_none() {
                warnings.push(format!("POP {code}: geo coordinates out of range"));
            }
            (lon, lat)
        }
        _ => (None, None),
    };
    let aliases = p
        .get("aliases")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter(|s| valid_code(s))
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();

    let mut relays = Vec::new();
    if let Some(list) = p.get("relays") {
        match list.as_array() {
            Some(arr) => {
                for (i, r) in arr.iter().enumerate() {
                    match parse_relay(r) {
                        Ok(mut rs) => relays.append(&mut rs),
                        Err(reason) => {
                            warnings.push(format!("POP {code}: relay #{i} skipped ({reason})"))
                        }
                    }
                }
            }
            None => warnings.push(format!("POP {code}: `relays` is not an array")),
        }
    }

    let location = match description.as_deref() {
        Some(d) => parse_location(d),
        None => PopLocation::unknown(),
    };
    let unknown_fields = p
        .keys()
        .filter(|k| !KNOWN_POP_FIELDS.contains(&k.as_str()))
        .map(|k| truncate(k))
        .collect();

    Pop {
        code: code.to_owned(),
        description,
        latitude,
        longitude,
        tier: p.get("tier").and_then(Value::as_i64),
        partners: p.get("partners").and_then(Value::as_i64),
        aliases,
        relays,
        location,
        unknown_fields,
    }
}

fn parse_relay(v: &Value) -> Result<Vec<Relay>, String> {
    let o = v.as_object().ok_or("not an object")?;
    let (port_min, port_max) = match o.get("port_range").and_then(Value::as_array) {
        Some(pr) if pr.len() == 2 => {
            let a = pr[0].as_u64().and_then(|v| u16::try_from(v).ok());
            let b = pr[1].as_u64().and_then(|v| u16::try_from(v).ok());
            match (a, b) {
                (Some(a), Some(b)) if a <= b => (Some(a), Some(b)),
                _ => return Err("invalid port_range".into()),
            }
        }
        Some(_) => return Err("invalid port_range".into()),
        None => (None, None),
    };
    let mut out = Vec::new();
    for key in ["ipv4", "ipv6"] {
        if let Some(raw) = o.get(key) {
            let s = raw
                .as_str()
                .ok_or_else(|| format!("{key} is not a string"))?;
            let ip = parse_ip(s).map_err(|_| format!("invalid {key} {:?}", truncate(s)))?;
            if (key == "ipv4") != ip.is_ipv4() {
                return Err(format!("{key} has the wrong address family"));
            }
            if !is_public_unicast(ip) {
                return Err(format!("{ip} is not a public unicast address"));
            }
            out.push(Relay {
                address: ip,
                port_min,
                port_max,
            });
        }
    }
    if out.is_empty() {
        return Err("no address".into());
    }
    let unknown: Vec<_> = o
        .keys()
        .filter(|k| !KNOWN_RELAY_FIELDS.contains(&k.as_str()))
        .collect();
    if !unknown.is_empty() {
        tracing::debug!(?unknown, "relay has unrecognised fields");
    }
    Ok(out)
}

fn valid_code(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 16
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn truncate(s: &str) -> String {
    s.chars().take(40).collect()
}

/// Differences between two configurations.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SdrDiff {
    pub old_revision: Option<u64>,
    pub new_revision: Option<u64>,
    pub added_pops: Vec<String>,
    pub removed_pops: Vec<String>,
    /// POPs whose relay address set changed.
    pub changed_pops: Vec<String>,
}

impl SdrDiff {
    /// Anything changed?
    pub fn has_changes(&self) -> bool {
        self.old_revision != self.new_revision
            || !self.added_pops.is_empty()
            || !self.removed_pops.is_empty()
            || !self.changed_pops.is_empty()
    }
}

/// Compare two configurations.
pub fn diff_configs(old: &SdrConfig, new: &SdrConfig) -> SdrDiff {
    let relays = |c: &SdrConfig| -> BTreeMap<String, BTreeSet<IpAddr>> {
        c.pops
            .iter()
            .map(|p| (p.code.clone(), p.relays.iter().map(|r| r.address).collect()))
            .collect()
    };
    let (a, b) = (relays(old), relays(new));
    SdrDiff {
        old_revision: old.revision,
        new_revision: new.revision,
        added_pops: b.keys().filter(|k| !a.contains_key(*k)).cloned().collect(),
        removed_pops: a.keys().filter(|k| !b.contains_key(*k)).cloned().collect(),
        changed_pops: a
            .iter()
            .filter(|(k, v)| b.get(*k).is_some_and(|nv| nv != *v))
            .map(|(k, _)| k.clone())
            .collect(),
    }
}

/// Confidence attached to relay data from this source.
pub const RELAY_CONFIDENCE: Confidence = Confidence::Sourced;
