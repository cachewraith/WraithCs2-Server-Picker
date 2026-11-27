//! Shared building blocks for WraithCs2-Server-Picker.
//!
//! This crate deliberately has no async runtime and no network dependencies so
//! it can be linked into the small privileged helper binary.
//!
//! * [`validate`] – strict parsing of IPs, CIDRs, hostnames and interface names.
//! * [`exec`] – allow-listed, argument-vector-only process execution.
//! * [`stats`] – latency, jitter and packet-loss calculations.
//! * [`redact`] – removal of WireGuard secrets from text.
//! * [`distro`] – Linux distribution detection and package names.
//! * [`geo`] – country codes and great-circle distance.
//! * [`privileged`] – the request/response protocol spoken with the helper.

pub mod distro;
pub mod error;
pub mod exec;
pub mod geo;
pub mod privileged;
pub mod redact;
pub mod stats;
pub mod validate;

pub use error::{CoreError, CoreResult};

use serde::{Deserialize, Serialize};

/// How much a piece of information can be trusted. Displayed next to every
/// location-related value in the UI so estimates are never shown as facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Measured locally or confirmed by the user.
    Verified,
    /// Published by an authoritative source (e.g. Valve's SDR config).
    Sourced,
    /// Derived by parsing free text from an authoritative source.
    Parsed,
    /// Reported by a third-party estimate (e.g. IP geolocation).
    Estimated,
    /// Not known.
    Unknown,
}

impl Confidence {
    /// Stable string used in the database.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Sourced => "sourced",
            Self::Parsed => "parsed",
            Self::Estimated => "estimated",
            Self::Unknown => "unknown",
        }
    }

    /// Inverse of [`Confidence::as_str`]; unknown strings map to `Unknown`.
    pub fn from_db(s: &str) -> Self {
        match s {
            "verified" => Self::Verified,
            "sourced" => Self::Sourced,
            "parsed" => Self::Parsed,
            "estimated" => Self::Estimated,
            _ => Self::Unknown,
        }
    }
}
