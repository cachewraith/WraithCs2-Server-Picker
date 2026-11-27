//! Public IP and IP-geolocation lookup through a user-selected HTTPS service.
//!
//! Geolocation databases are *estimates*. Results are always labelled with the
//! provider and [`wraith_core::Confidence::Estimated`].

use std::net::IpAddr;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use wraith_core::Confidence;
use wraith_core::geo::CountryCode;
use wraith_core::validate::parse_ip;

use crate::{NetError, NetResult};

const MAX_BODY: usize = 64 * 1024;

/// Which response schema to expect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderSchema {
    Ipinfo,
    IfconfigCo,
    IpapiCo,
}

/// Public IP information.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PublicIpInfo {
    pub ip: IpAddr,
    pub country_code: Option<String>,
    pub country_name: Option<String>,
    pub city: Option<String>,
    /// Organisation / ISP name as reported by the provider.
    pub isp: Option<String>,
    pub asn: Option<String>,
    pub provider: String,
    pub confidence: Confidence,
}

fn text(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(120).collect())
}

/// Parse a provider response.
pub fn parse_provider_response(
    schema: ProviderSchema,
    provider: &str,
    body: &str,
) -> NetResult<PublicIpInfo> {
    let v: Value = serde_json::from_str(body).map_err(|e| NetError::Parse {
        what: "geolocation response",
        reason: e.to_string(),
    })?;
    if v.get("error").and_then(Value::as_bool) == Some(true)
        || v.get("bogon").and_then(Value::as_bool) == Some(true)
    {
        let reason = text(&v, "reason")
            .or_else(|| text(&v, "message"))
            .unwrap_or_else(|| "provider returned an error".into());
        return Err(NetError::Http(format!("{provider}: {reason}")));
    }
    let ip = text(&v, "ip")
        .and_then(|s| parse_ip(&s).ok())
        .ok_or_else(|| NetError::Parse {
            what: "geolocation response",
            reason: "missing or invalid `ip`".into(),
        })?;
    let cc = |k: &str| {
        text(&v, k)
            .and_then(|c| CountryCode::parse(&c).ok())
            .map(|c| c.to_string())
    };
    let (country_code, country_name, isp, asn) = match schema {
        ProviderSchema::Ipinfo => {
            // org = "AS38623 Example ISP"
            let org = text(&v, "org");
            let (asn, isp) = match org.as_deref().and_then(|o| o.split_once(' ')) {
                Some((a, rest)) if a.starts_with("AS") => {
                    (Some(a.to_owned()), Some(rest.to_owned()))
                }
                _ => (None, org),
            };
            (cc("country"), None, isp, asn)
        }
        ProviderSchema::IfconfigCo => (
            cc("country_iso"),
            text(&v, "country"),
            text(&v, "asn_org"),
            text(&v, "asn"),
        ),
        ProviderSchema::IpapiCo => (
            cc("country_code"),
            text(&v, "country_name"),
            text(&v, "org"),
            text(&v, "asn"),
        ),
    };
    Ok(PublicIpInfo {
        ip,
        country_name: country_name
            .or_else(|| country_code.as_deref().and_then(wraith_country_name)),
        country_code,
        city: text(&v, "city"),
        isp,
        asn,
        provider: provider.to_owned(),
        confidence: Confidence::Estimated,
    })
}

fn wraith_country_name(code: &str) -> Option<String> {
    // Minimal built-in names for the regions this app cares most about; the
    // UI falls back to the code otherwise.
    let name = match code {
        "RU" => "Russia",
        "KH" => "Cambodia",
        "SG" => "Singapore",
        "HK" => "Hong Kong",
        "JP" => "Japan",
        "IN" => "India",
        "DE" => "Germany",
        "FI" => "Finland",
        "NL" => "Netherlands",
        "SE" => "Sweden",
        "US" => "United States",
        _ => return None,
    };
    Some(name.to_owned())
}

/// Shared HTTP client: HTTPS, generic user agent, no cookies, short timeouts.
pub fn http_client() -> NetResult<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!(
            "WraithCs2-Server-Picker/",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| NetError::Http(e.to_string()))
}

/// Query a provider.
pub async fn fetch_public_ip(
    client: &reqwest::Client,
    url: &str,
    schema: ProviderSchema,
    provider: &str,
) -> NetResult<PublicIpInfo> {
    let mut resp = client
        .get(url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| NetError::Http(format!("{provider}: {e}")))?;
    let status = resp.status();
    let mut body = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| NetError::Http(e.to_string()))?
    {
        if body.len() + chunk.len() > MAX_BODY {
            return Err(NetError::Http(format!("{provider}: response too large")));
        }
        body.extend_from_slice(&chunk);
    }
    let body = String::from_utf8_lossy(&body);
    if !status.is_success() {
        return Err(NetError::Http(format!("{provider}: HTTP {status}")));
    }
    parse_provider_response(schema, provider, &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Real response shapes (2026-11-27) with the address replaced by a
    // documentation IP and personal location fields removed.
    const IPINFO: &str = include_str!("../../../tests/fixtures/geo/ipinfo.json");
    const IFCONFIG: &str = include_str!("../../../tests/fixtures/geo/ifconfig_co.json");
    const IPAPI_RATE: &str = r#"{"error": true, "reason": "RateLimited", "message": "Visit https://ipapi.co/ratelimited/ for details"}"#;

    #[test]
    fn ipinfo() {
        let r = parse_provider_response(ProviderSchema::Ipinfo, "ipinfo.io", IPINFO);
        let r = r.unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(r.ip.to_string(), "203.0.113.45");
        assert_eq!(r.country_code.as_deref(), Some("KH"));
        assert_eq!(r.asn.as_deref(), Some("AS38623"));
        assert_eq!(r.confidence, Confidence::Estimated);
    }

    #[test]
    fn ifconfig() {
        let r = parse_provider_response(ProviderSchema::IfconfigCo, "ifconfig.co", IFCONFIG)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(r.country_code.as_deref(), Some("KH"));
        assert_eq!(r.country_name.as_deref(), Some("Cambodia"));
    }

    #[test]
    fn errors_and_untrusted_input() {
        assert!(parse_provider_response(ProviderSchema::IpapiCo, "ipapi.co", IPAPI_RATE).is_err());
        assert!(parse_provider_response(ProviderSchema::Ipinfo, "x", "<html>").is_err());
        assert!(
            parse_provider_response(ProviderSchema::Ipinfo, "x", r#"{"ip":"1.2.3.4; rm -rf /"}"#)
                .is_err()
        );
        let r = parse_provider_response(
            ProviderSchema::Ipinfo,
            "x",
            r#"{"ip":"203.0.113.9","country":"<script>"}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            r.country_code, None,
            "invalid country codes are dropped, not displayed"
        );
    }
}
