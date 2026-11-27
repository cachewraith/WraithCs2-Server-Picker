//! Resolver configuration and lookups.

use std::net::IpAddr;
use std::time::Duration;

use serde::Serialize;
use wraith_core::exec::{CommandRunner, CommandSpec, Tool};
use wraith_core::validate::{Hostname, parse_ip};

use crate::{NetError, NetResult};

/// Where the DNS configuration came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DnsSource {
    /// systemd-resolved (`resolvectl dns`).
    SystemdResolved,
    /// `/etc/resolv.conf`.
    ResolvConf,
}

/// A configured DNS server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DnsServer {
    pub address: IpAddr,
    /// Link the server is bound to (systemd-resolved only).
    pub link: Option<String>,
}

/// DNS configuration snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DnsConfig {
    pub source: DnsSource,
    pub servers: Vec<DnsServer>,
    pub search: Vec<String>,
    /// resolv.conf points at the systemd-resolved stub (127.0.0.53).
    pub uses_resolved_stub: bool,
}

/// Parse `/etc/resolv.conf` content.
pub fn parse_resolv_conf(text: &str) -> DnsConfig {
    let mut servers = Vec::new();
    let mut search = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("nameserver") => {
                if let Some(ip) = parts.next().and_then(|v| parse_ip(v).ok()) {
                    servers.push(DnsServer {
                        address: ip,
                        link: None,
                    });
                }
            }
            Some("search" | "domain") => search.extend(
                parts
                    .filter(|d| Hostname::parse(d).is_ok())
                    .map(str::to_owned),
            ),
            _ => {}
        }
    }
    let uses_resolved_stub = servers
        .iter()
        .any(|s| s.address == IpAddr::from([127, 0, 0, 53]));
    DnsConfig {
        source: DnsSource::ResolvConf,
        servers,
        search,
        uses_resolved_stub,
    }
}

/// Parse `resolvectl dns` output: `Link 3 (wlo1): 192.168.1.1 fe80::1`.
pub fn parse_resolvectl_dns(text: &str) -> Vec<DnsServer> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some((head, servers)) = line.split_once(':') else {
            continue;
        };
        let link = head.find('(').and_then(|s| {
            head[s + 1..]
                .find(')')
                .map(|e| head[s + 1..s + 1 + e].to_owned())
        });
        for tok in servers.split_whitespace() {
            // Entries may carry `#servername` or `%ifindex` suffixes.
            let addr = tok.split(['#', '%']).next().unwrap_or_default();
            if let Ok(ip) = parse_ip(addr) {
                out.push(DnsServer {
                    address: ip,
                    link: link.clone(),
                });
            }
        }
    }
    out
}

/// Read the effective DNS configuration. Prefers systemd-resolved when
/// resolv.conf uses its stub and `resolvectl` works.
pub fn dns_config(runner: &dyn CommandRunner) -> DnsConfig {
    let mut cfg =
        parse_resolv_conf(&std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default());
    if cfg.uses_resolved_stub && runner.has_tool(Tool::Resolvectl) {
        let spec = CommandSpec::new(Tool::Resolvectl)
            .arg("dns")
            .timeout(Duration::from_secs(5));
        if let Ok(out) = runner.run(&spec)
            && out.success()
        {
            let servers = parse_resolvectl_dns(&out.stdout);
            if !servers.is_empty() {
                cfg.source = DnsSource::SystemdResolved;
                cfg.servers = servers;
            }
        }
    }
    cfg
}

/// Resolve a hostname with the system resolver.
pub async fn lookup(host: &Hostname) -> NetResult<Vec<IpAddr>> {
    let fut = tokio::net::lookup_host((host.as_str(), 0));
    let addrs = tokio::time::timeout(Duration::from_secs(8), fut)
        .await
        .map_err(|_| NetError::ToolFailed {
            tool: "dns",
            message: "lookup timed out".into(),
        })?
        .map_err(|e| NetError::ToolFailed {
            tool: "dns",
            message: e.to_string(),
        })?;
    let mut ips: Vec<IpAddr> = addrs.map(|a| a.ip()).collect();
    ips.sort();
    ips.dedup();
    Ok(ips)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolv_conf() {
        let c = parse_resolv_conf(
            "# generated\nnameserver 1.1.1.1\nnameserver 1.0.0.1\nnameserver bogus;rm\nsearch lan example.com\noptions edns0\n",
        );
        assert_eq!(c.servers.len(), 2);
        assert_eq!(c.search, vec!["lan".to_string(), "example.com".to_string()]);
        assert!(!c.uses_resolved_stub);
        assert!(parse_resolv_conf("nameserver 127.0.0.53\n").uses_resolved_stub);
    }

    #[test]
    fn resolvectl() {
        let s = parse_resolvectl_dns(
            "Global:\nLink 3 (wlo1): 192.168.1.1 fe80::1%3\nLink 9 (wraith-ru): 10.66.0.1#dns.example\n",
        );
        assert_eq!(s.len(), 3);
        assert_eq!(s[2].link.as_deref(), Some("wraith-ru"));
    }

    #[tokio::test]
    async fn lookup_localhost() {
        let h = Hostname::parse("localhost").unwrap_or_else(|_| unreachable!());
        let ips = lookup(&h).await.unwrap_or_default();
        assert!(ips.iter().any(IpAddr::is_loopback));
    }
}
