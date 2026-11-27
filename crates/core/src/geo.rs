//! Geography helpers.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

/// ISO 3166-1 alpha-2 country code, upper case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CountryCode([u8; 2]);

impl CountryCode {
    /// Parse a two-letter code (case-insensitive).
    pub fn parse(input: &str) -> CoreResult<Self> {
        let b = input.as_bytes();
        if b.len() == 2 && b.iter().all(u8::is_ascii_alphabetic) {
            Ok(Self([b[0].to_ascii_uppercase(), b[1].to_ascii_uppercase()]))
        } else {
            Err(CoreError::InvalidCountryCode(
                input.chars().take(8).collect(),
            ))
        }
    }

    /// Borrow as `&str`.
    pub fn as_str(&self) -> &str {
        // Always ASCII letters by construction.
        std::str::from_utf8(&self.0).unwrap_or("??")
    }
}

impl TryFrom<String> for CountryCode {
    type Error = CoreError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<CountryCode> for String {
    fn from(value: CountryCode) -> Self {
        value.as_str().to_owned()
    }
}

impl fmt::Display for CountryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Great-circle distance in kilometres between two (latitude, longitude) points.
pub fn haversine_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0088;
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * a.sqrt().asin()
}

/// Theoretical lower bound for round-trip time over fibre for a straight-line
/// distance (light in fibre travels at roughly 200 km per millisecond).
pub fn min_fibre_rtt_ms(distance_km: f64) -> f64 {
    distance_km * 2.0 / 200.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn country_codes() {
        assert_eq!(
            CountryCode::parse("ru")
                .map(|c| c.to_string())
                .ok()
                .as_deref(),
            Some("RU")
        );
        assert!(CountryCode::parse("RUS").is_err());
        assert!(CountryCode::parse("R1").is_err());
    }

    #[test]
    fn distance() {
        // Moscow -> Stockholm is about 1,230 km.
        let d = haversine_km(55.7558, 37.6173, 59.3293, 18.0686);
        assert!((1200.0..1260.0).contains(&d), "{d}");
        assert!((min_fibre_rtt_ms(1000.0) - 10.0).abs() < 1e-9);
    }
}
