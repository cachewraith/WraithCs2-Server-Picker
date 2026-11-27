//! Derive country / city labels from Valve's free-text POP descriptions such
//! as `"Hetzner Helsinki (Finland)"` or `"Sterling (Virginia)"`.
//!
//! The result is labelled [`Confidence::Parsed`]: it is Valve's own text,
//! interpreted by us. Unrecognised names yield `Unknown`, never a guess.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use wraith_core::Confidence;

const MAPPING_JSON: &str = include_str!("../../../data/regions/sdr-locations.json");

#[derive(Deserialize)]
struct Mapping {
    countries: HashMap<String, String>,
    us_states: Vec<String>,
    standalone: HashMap<String, String>,
    providers: Vec<String>,
    country_names: HashMap<String, String>,
}

fn mapping() -> Option<&'static Mapping> {
    static MAP: OnceLock<Option<Mapping>> = OnceLock::new();
    MAP.get_or_init(|| serde_json::from_str(MAPPING_JSON).ok())
        .as_ref()
}

/// Location labels for a POP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PopLocation {
    pub country_code: Option<String>,
    pub country_name: Option<String>,
    /// Sub-national region when Valve names one (US states).
    pub region: Option<String>,
    pub city: Option<String>,
    /// Network/site qualifier, e.g. `Kista`, `Mobile`, `Telecom`.
    pub site: Option<String>,
    /// Hosting partner prefix such as `Hetzner` or `Alibaba Cloud`.
    pub provider: Option<String>,
    pub confidence: Confidence,
}

impl PopLocation {
    /// No information.
    pub fn unknown() -> Self {
        Self {
            country_code: None,
            country_name: None,
            region: None,
            city: None,
            site: None,
            provider: None,
            confidence: Confidence::Unknown,
        }
    }
}

/// Human readable country name for an ISO code, if known.
pub fn country_name(code: &str) -> Option<String> {
    mapping()?.country_names.get(code).cloned()
}

/// Parse a description.
pub fn parse_location(desc: &str) -> PopLocation {
    let Some(map) = mapping() else {
        return PopLocation::unknown();
    };
    let desc = desc.trim();
    let (place, paren) = match (desc.rfind('('), desc.ends_with(')')) {
        (Some(i), true) => (desc[..i].trim(), Some(desc[i + 1..desc.len() - 1].trim())),
        _ => (desc, None),
    };

    let mut loc = PopLocation::unknown();
    let mut place = place.to_owned();
    for p in &map.providers {
        if let Some(rest) = place.strip_prefix(p.as_str())
            && rest.starts_with(' ')
        {
            loc.provider = Some(p.clone());
            place = rest.trim().to_owned();
            break;
        }
    }
    let (city, site) = match place.split_once(" - ") {
        Some((c, s)) => (c.trim().to_owned(), Some(s.trim().to_owned())),
        None => (place.clone(), None),
    };
    loc.site = site;

    match paren {
        Some(inner) => {
            if let Some(cc) = map.countries.get(inner) {
                loc.country_code = Some(cc.clone());
            } else if map.us_states.iter().any(|s| s == inner) {
                loc.country_code = Some("US".into());
                loc.region = Some(inner.to_owned());
            }
            if !city.is_empty() {
                loc.city = Some(city);
            }
        }
        None => {
            if let Some(cc) = map.standalone.get(city.as_str()) {
                loc.country_code = Some(cc.clone());
                loc.city = Some(city);
            }
        }
    }
    if let Some(cc) = &loc.country_code {
        loc.country_name = map
            .country_names
            .get(cc)
            .cloned()
            .or_else(|| paren.map(str::to_owned));
        loc.confidence = Confidence::Parsed;
    } else {
        loc.city = None;
    }
    loc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cc(d: &str) -> Option<String> {
        parse_location(d).country_code
    }

    #[test]
    fn parses_known_shapes() {
        assert_eq!(cc("Amsterdam (Netherlands)").as_deref(), Some("NL"));
        assert_eq!(cc("Hong Kong").as_deref(), Some("HK"));
        assert_eq!(cc("Singapore").as_deref(), Some("SG"));
        assert_eq!(cc("London (England)").as_deref(), Some("GB"));
        let l = parse_location("Sterling (Virginia)");
        assert_eq!(
            (
                l.country_code.as_deref(),
                l.region.as_deref(),
                l.city.as_deref()
            ),
            (Some("US"), Some("Virginia"), Some("Sterling"))
        );
        let l = parse_location("Hetzner Helsinki (Finland)");
        assert_eq!(
            (
                l.provider.as_deref(),
                l.city.as_deref(),
                l.country_code.as_deref()
            ),
            (Some("Hetzner"), Some("Helsinki"), Some("FI"))
        );
        let l = parse_location("Alibaba Cloud Chengdu - Mobile (China)");
        assert_eq!(
            (l.provider.as_deref(), l.city.as_deref(), l.site.as_deref()),
            (Some("Alibaba Cloud"), Some("Chengdu"), Some("Mobile"))
        );
        let l = parse_location("Stockholm - Kista (Sweden)");
        assert_eq!(
            (l.city.as_deref(), l.site.as_deref(), l.confidence),
            (Some("Stockholm"), Some("Kista"), Confidence::Parsed)
        );
    }

    #[test]
    fn unknown_is_unknown() {
        let l = parse_location("Somewhere (Atlantis)");
        assert_eq!(l.country_code, None);
        assert_eq!(l.city, None);
        assert_eq!(l.confidence, Confidence::Unknown);
        assert_eq!(parse_location("").confidence, Confidence::Unknown);
    }
}
