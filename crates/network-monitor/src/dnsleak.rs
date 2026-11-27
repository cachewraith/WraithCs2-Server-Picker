//! Routing-based DNS leak assessment.
//!
//! This is a *local* check: for each configured DNS server we ask the kernel
//! which interface a packet to it would leave through (`ip route get`). If a
//! VPN is meant to carry all traffic but DNS queries would leave through a
//! physical interface, they bypass the tunnel. No external leak-test service
//! is contacted. It cannot detect leaks from applications that use their own
//! resolver (e.g. browser DNS-over-HTTPS).

use std::net::IpAddr;

use serde::Serialize;

use crate::dns::DnsServer;
use crate::routes::RouteLookup;

/// Outcome per DNS server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DnsServerPath {
    pub server: IpAddr,
    pub egress_device: Option<String>,
    pub via_vpn: bool,
    /// Loopback stub resolver (127.0.0.53 etc.): its upstreams are what matter.
    pub local_stub: bool,
}

/// Overall verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LeakVerdict {
    /// Every server is reached through the VPN interface.
    NoLeakDetected,
    /// At least one server is reached outside the VPN.
    LeakLikely,
    /// No VPN interface to compare against, or nothing could be determined.
    NotApplicable,
}

/// Full report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DnsLeakReport {
    pub vpn_interface: Option<String>,
    pub servers: Vec<DnsServerPath>,
    pub verdict: LeakVerdict,
    pub explanation: String,
}

/// Evaluate. `lookup` performs `ip route get` for an address.
pub fn assess(
    servers: &[DnsServer],
    vpn_interface: Option<&str>,
    lookup: impl Fn(IpAddr) -> Option<RouteLookup>,
) -> DnsLeakReport {
    let paths: Vec<DnsServerPath> = servers
        .iter()
        .map(|s| {
            let local_stub = s.address.is_loopback();
            // systemd-resolved binds servers to links; trust that when present.
            let device = s
                .link
                .clone()
                .or_else(|| lookup(s.address).and_then(|r| r.device));
            let via_vpn = vpn_interface.is_some_and(|v| device.as_deref() == Some(v));
            DnsServerPath {
                server: s.address,
                egress_device: device,
                via_vpn,
                local_stub,
            }
        })
        .collect();

    let Some(vpn) = vpn_interface else {
        return DnsLeakReport {
            vpn_interface: None,
            servers: paths,
            verdict: LeakVerdict::NotApplicable,
            explanation: "No VPN interface is active, so DNS cannot leak around it. Queries go to the servers listed.".into(),
        };
    };
    let relevant: Vec<&DnsServerPath> = paths.iter().filter(|p| !p.local_stub).collect();
    let (verdict, explanation) = if relevant.is_empty() {
        (LeakVerdict::NotApplicable, "Only a local stub resolver is configured; its upstream servers could not be determined.".to_string())
    } else if relevant.iter().all(|p| p.via_vpn) {
        (
            LeakVerdict::NoLeakDetected,
            format!("All configured DNS servers are routed through {vpn}."),
        )
    } else {
        let leaking: Vec<String> = relevant
            .iter()
            .filter(|p| !p.via_vpn)
            .map(|p| {
                format!(
                    "{} via {}",
                    p.server,
                    p.egress_device.as_deref().unwrap_or("unknown")
                )
            })
            .collect();
        (
            LeakVerdict::LeakLikely,
            format!(
                "DNS queries would bypass {vpn}: {}. Your ISP can see them and geo-DNS may answer for your real location.",
                leaking.join(", ")
            ),
        )
    };
    DnsLeakReport {
        vpn_interface: Some(vpn.to_owned()),
        servers: paths,
        verdict,
        explanation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn srv(s: &str) -> DnsServer {
        DnsServer {
            address: s.parse().unwrap_or(IpAddr::from([0, 0, 0, 0])),
            link: None,
        }
    }

    fn route(dev: &'static str) -> impl Fn(IpAddr) -> Option<RouteLookup> {
        move |ip| {
            Some(RouteLookup {
                destination: ip,
                device: Some(dev.into()),
                gateway: None,
                source: None,
            })
        }
    }

    #[test]
    fn verdicts() {
        let servers = [srv("1.1.1.1"), srv("1.0.0.1")];
        assert_eq!(
            assess(&servers, Some("wraith-ru"), route("wraith-ru")).verdict,
            LeakVerdict::NoLeakDetected
        );
        assert_eq!(
            assess(&servers, Some("wraith-ru"), route("wlo1")).verdict,
            LeakVerdict::LeakLikely
        );
        assert_eq!(
            assess(&servers, None, route("wlo1")).verdict,
            LeakVerdict::NotApplicable
        );
        assert_eq!(
            assess(&[srv("127.0.0.53")], Some("wg"), route("lo")).verdict,
            LeakVerdict::NotApplicable
        );
        let linked = [DnsServer {
            address: "10.66.0.1".parse().unwrap_or(IpAddr::from([0, 0, 0, 0])),
            link: Some("wraith-ru".into()),
        }];
        assert_eq!(
            assess(&linked, Some("wraith-ru"), route("wlo1")).verdict,
            LeakVerdict::NoLeakDetected
        );
    }
}
