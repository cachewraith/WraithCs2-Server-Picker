//! WireGuard support: configuration parsing, safe profile import, validation
//! for privileged use and parsing of `wg show` output.
//!
//! This crate never stores or returns private or preshared keys.

pub mod import;
pub mod status;
pub mod wgconf;

pub use import::{ImportedProfile, VpnError, import_profile, read_validated_for_privileged_use};
pub use status::{WgShowOutputs, parse_wg_show};
pub use wgconf::{WgConfigSummary, WgPeerSummary, parse_wg_config};
