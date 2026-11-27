//! Steam Datagram Relay (SDR) configuration inspection for CS2.
//!
//! Source: `https://api.steampowered.com/ISteamApps/GetSDRConfig/v1/?appid=730`
//! (see Valve's SDR documentation:
//! <https://partner.steamgames.com/doc/features/multiplayer/steamdatagramrelay>).
//!
//! What this data *is*: Valve's list of relay points of presence (POPs), their
//! relay addresses and port ranges, and typical POP-to-POP pings.
//!
//! What it is *not*: a list of matchmaking regions, or the location of the game
//! server you end up on. Relays forward traffic; the actual server is hidden.

pub mod fetch;
pub mod location;
pub mod model;

pub use fetch::{SDR_CONFIG_URL, SdrSnapshot, fetch_sdr_config, load_cache, save_cache};
pub use location::{PopLocation, country_name, parse_location};
pub use model::{Pop, Relay, SdrConfig, SdrDiff, TypicalPing, diff_configs, parse_sdr_config};

/// Errors from SDR handling.
#[derive(Debug, thiserror::Error)]
pub enum SdrError {
    #[error("SDR configuration endpoint unavailable: {0}")]
    Unavailable(String),
    #[error("SDR configuration could not be parsed: {0}")]
    Malformed(String),
    #[error("SDR cache error: {0}")]
    Cache(String),
}

/// Convenience alias.
pub type SdrResult<T> = Result<T, SdrError>;
