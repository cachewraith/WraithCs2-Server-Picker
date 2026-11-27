//! Strict validation of untrusted network identifiers.
//!
//! Every value that may end up as an argument to a system tool, in a firewall
//! rule, or in the database passes through one of these parsers first. The
//! parsers reject anything that is not exactly the expected shape, which also
//! makes shell-metacharacter injection structurally impossible (and we never
//! use a shell anyway, see [`crate::exec`]).

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::str::FromStr;

use ipnet::IpNet;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};

/// Maximum length we accept for any textual identifier before parsing.
const MAX_INPUT_LEN: usize = 253;

/// Parse an IPv4 or IPv6 address. Surrounding whitespace is rejected, as are
/// zone identifiers (`fe80::1%eth0`) and IPv4 octets with leading zeros.
pub fn parse_ip(input: &str) -> CoreResult<IpAddr> {
    if input.is_empty() || input.len() > 45 || input.trim() != input {
        return Err(CoreError::InvalidIp(truncate(input)));
    }
    IpAddr::from_str(input).map_err(|_| CoreError::InvalidIp(truncate(input)))
}

/// Parse a CIDR such as `155.133.248.0/24`. The address must be the network
/// address (no host bits set) so that `10.0.0.1/8` is rejected as ambiguous.
/// A bare IP is accepted and treated as a host route (`/32` or `/128`).
pub fn parse_cidr(input: &str) -> CoreResult<IpNet> {
    if input.is_empty() || input.len() > 49 || input.trim() != input {
        return Err(CoreError::InvalidCidr(truncate(input)));
    }
    if !input.contains('/') {
        let ip = parse_ip(input).map_err(|_| CoreError::InvalidCidr(truncate(input)))?;
        return Ok(IpNet::from(ip));
    }
    let net = IpNet::from_str(input).map_err(|_| CoreError::InvalidCidr(truncate(input)))?;
    if net.trunc() != net {
        return Err(CoreError::InvalidCidr(truncate(input)));
    }
    Ok(net)
}

/// Returns true if the address is a globally routable unicast address, i.e.
/// not loopback, private (RFC 1918 / ULA), link-local, CGNAT, multicast,
/// broadcast, documentation, benchmarking or otherwise reserved.
pub fn is_public_unicast(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_broadcast()
        || ip.is_documentation()
        || o[0] == 0
        || (o[0] == 100 && (o[1] & 0xc0) == 64) // 100.64.0.0/10 CGNAT
        || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24 IETF
        || (o[0] == 198 && (o[1] & 0xfe) == 18) // 198.18.0.0/15 benchmarking
        || o[0] >= 240) // 240.0.0.0/4 reserved
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let s = ip.segments();
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_public_v4(v4);
    }
    !(ip.is_unspecified()
        || ip.is_loopback()
        || ip.is_multicast()
        || (s[0] & 0xfe00) == 0xfc00 // fc00::/7 unique local
        || (s[0] & 0xffc0) == 0xfe80 // fe80::/10 link local
        || (s[0] == 0x2001 && s[1] == 0x0db8)) // 2001:db8::/32 documentation
}

/// A validated Linux network interface name (`IFNAMSIZ` - 1 = 15 bytes).
///
/// Only `[A-Za-z0-9_=+.-]` is allowed, matching what `wg-quick` accepts, and the
/// name may not start with `-` (so it can never be mistaken for an option).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct InterfaceName(String);

impl InterfaceName {
    /// Validate and wrap an interface name.
    pub fn parse(input: &str) -> CoreResult<Self> {
        let ok = !input.is_empty()
            && input.len() <= 15
            && input != "."
            && input != ".."
            && !input.starts_with('-')
            && input.bytes().all(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'_' | b'=' | b'+' | b'.' | b'-')
            });
        if ok {
            Ok(Self(input.to_owned()))
        } else {
            Err(CoreError::InvalidInterface(truncate(input)))
        }
    }

    /// Borrow as `&str`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for InterfaceName {
    type Error = CoreError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<InterfaceName> for String {
    fn from(value: InterfaceName) -> Self {
        value.0
    }
}

impl fmt::Display for InterfaceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A validated DNS hostname (RFC 1123 letters/digits/hyphen labels).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hostname(String);

impl Hostname {
    /// Validate and wrap a hostname. A single trailing dot is accepted and removed.
    pub fn parse(input: &str) -> CoreResult<Self> {
        let err = || CoreError::InvalidHostname(truncate(input));
        if input.is_empty() || input.len() > MAX_INPUT_LEN {
            return Err(err());
        }
        let name = input.strip_suffix('.').unwrap_or(input);
        if name.is_empty() {
            return Err(err());
        }
        for label in name.split('.') {
            let valid = !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-');
            if !valid {
                return Err(err());
            }
        }
        // An all-numeric name would be confused with an IP address.
        if name.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return Err(err());
        }
        Ok(Self(name.to_ascii_lowercase()))
    }

    /// Borrow as `&str`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Hostname {
    type Error = CoreError;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

impl From<Hostname> for String {
    fn from(value: Hostname) -> Self {
        value.0
    }
}

impl fmt::Display for Hostname {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A diagnostic target: either a literal IP address or a hostname.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Target {
    Ip(IpAddr),
    Host(Hostname),
}

impl Target {
    /// Parse an IP literal first, then fall back to a hostname.
    pub fn parse(input: &str) -> CoreResult<Self> {
        if let Ok(ip) = parse_ip(input) {
            return Ok(Self::Ip(ip));
        }
        Hostname::parse(input).map(Self::Host).map_err(|_| {
            CoreError::InvalidInput(format!(
                "not an IP address or hostname: {:?}",
                truncate(input)
            ))
        })
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ip(ip) => write!(f, "{ip}"),
            Self::Host(h) => write!(f, "{h}"),
        }
    }
}

/// Parse `host:port` / `[v6]:port` endpoints as used by WireGuard.
pub fn parse_endpoint(input: &str) -> CoreResult<(Target, u16)> {
    let err = || CoreError::InvalidInput(format!("invalid endpoint: {:?}", truncate(input)));
    if input.len() > MAX_INPUT_LEN + 8 {
        return Err(err());
    }
    let (host, port) = if let Some(rest) = input.strip_prefix('[') {
        let (h, p) = rest.split_once("]:").ok_or_else(err)?;
        (h, p)
    } else {
        input.rsplit_once(':').ok_or_else(err)?
    };
    let port: u16 = port.parse().map_err(|_| err())?;
    if port == 0 {
        return Err(err());
    }
    Ok((Target::parse(host).map_err(|_| err())?, port))
}

/// Truncate untrusted input before putting it into an error message.
fn truncate(input: &str) -> String {
    input.chars().take(64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_ips() {
        assert!(parse_ip("1.1.1.1").is_ok());
        assert!(parse_ip("155.133.248.36").is_ok());
        assert!(parse_ip("2606:4700:4700::1111").is_ok());
    }

    #[test]
    fn rejects_invalid_ips() {
        for bad in [
            "",
            " 1.1.1.1",
            "1.1.1.1 ",
            "1.1.1",
            "256.1.1.1",
            "01.1.1.1",
            "1.1.1.1/32",
            "fe80::1%eth0",
            "1.1.1.1;rm -rf /",
            "$(id)",
            "1.1.1.1\n",
            "localhost",
        ] {
            assert!(parse_ip(bad).is_err(), "should reject {bad:?}");
        }
    }

    #[test]
    fn cidr_validation() {
        assert_eq!(
            parse_cidr("155.133.248.0/24").map(|n| n.prefix_len()).ok(),
            Some(24)
        );
        assert_eq!(
            parse_cidr("155.133.248.36").map(|n| n.prefix_len()).ok(),
            Some(32)
        );
        assert!(parse_cidr("2001:db8::/32").is_ok());
        for bad in [
            "10.0.0.1/8",
            "10.0.0.0/33",
            "10.0.0.0/",
            "/24",
            "10.0.0.0/24 ",
            "10.0.0.0/24;ls",
            "abc/8",
        ] {
            assert!(parse_cidr(bad).is_err(), "should reject {bad:?}");
        }
    }

    #[test]
    fn public_unicast_classification() {
        for public in ["155.133.248.36", "1.1.1.1", "2606:4700:4700::1111"] {
            assert!(
                is_public_unicast(parse_ip(public).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))),
                "{public}"
            );
        }
        for private in [
            "10.0.0.1",
            "192.168.1.1",
            "172.16.0.1",
            "127.0.0.1",
            "100.64.0.1",
            "169.254.1.1",
            "224.0.0.1",
            "255.255.255.255",
            "0.0.0.0",
            "192.0.2.1",
            "198.18.0.1",
            "240.0.0.1",
            "::1",
            "fe80::1",
            "fd00::1",
            "2001:db8::1",
            "::ffff:192.168.1.1",
        ] {
            let ip = parse_ip(private).unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));
            assert!(!is_public_unicast(ip), "{private} should not be public");
        }
    }

    #[test]
    fn interface_names() {
        for good in ["wg0", "wraith-ru", "wg_ru.1", "a"] {
            assert!(InterfaceName::parse(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "-wg0",
            "wg0;id",
            "wg 0",
            "toolonginterface",
            "..",
            "wg0\n",
            "wg/0",
            "$(x)",
        ] {
            assert!(InterfaceName::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn hostnames() {
        assert_eq!(
            Hostname::parse("Example.COM.").map(|h| h.0).ok().as_deref(),
            Some("example.com")
        );
        for bad in [
            "", "-a.com", "a-.com", "a..com", "a_b.com", "1.2.3.4", "a.com;id", "`id`", "a com",
        ] {
            assert!(Hostname::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn targets_and_endpoints() {
        assert!(matches!(Target::parse("8.8.8.8"), Ok(Target::Ip(_))));
        assert!(matches!(
            Target::parse("api.steampowered.com"),
            Ok(Target::Host(_))
        ));
        assert!(Target::parse("8.8.8.8 && reboot").is_err());
        let (t, p) = parse_endpoint("vpn.example.net:51820")
            .unwrap_or((Target::Ip(IpAddr::V4(Ipv4Addr::UNSPECIFIED)), 0));
        assert_eq!((t.to_string().as_str(), p), ("vpn.example.net", 51820));
        assert!(parse_endpoint("[2001:db8::1]:51820").is_ok());
        assert!(parse_endpoint("host:0").is_err());
        assert!(parse_endpoint("host").is_err());
        assert!(parse_endpoint("host:99999").is_err());
    }
}
