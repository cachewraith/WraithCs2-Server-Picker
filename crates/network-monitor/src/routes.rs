//! Routing inspection with `ip -j route` / `ip -j rule`. Read-only.

use std::net::IpAddr;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use wraith_core::exec::{CommandRunner, CommandSpec, Tool};

use crate::{NetError, NetResult, tool_failed};

/// One route entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Route {
    pub destination: String,
    pub gateway: Option<IpAddr>,
    pub device: Option<String>,
    pub protocol: Option<String>,
    pub metric: Option<u32>,
    pub preferred_source: Option<IpAddr>,
    pub table: Option<String>,
}

/// Result of `ip route get <ip>`: how the kernel would send a packet now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RouteLookup {
    pub destination: IpAddr,
    pub device: Option<String>,
    pub gateway: Option<IpAddr>,
    pub source: Option<IpAddr>,
}

/// Policy routing rule (wg-quick full tunnels add some).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rule {
    pub priority: Option<u32>,
    pub summary: String,
}

fn ip(runner: &dyn CommandRunner, args: &[&str]) -> NetResult<String> {
    let out = runner.run(
        &CommandSpec::new(Tool::Ip)
            .args(args.iter().copied())
            .timeout(Duration::from_secs(10)),
    )?;
    if out.success() {
        Ok(out.stdout)
    } else {
        Err(tool_failed("ip", &out))
    }
}

fn json(text: &str, what: &'static str) -> NetResult<Vec<Value>> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let v: Value = serde_json::from_str(text).map_err(|e| NetError::Parse {
        what,
        reason: e.to_string(),
    })?;
    v.as_array().cloned().ok_or_else(|| NetError::Parse {
        what,
        reason: "not an array".into(),
    })
}

fn str_field(v: &Value, k: &str) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(|s| s.chars().take(64).collect())
}

/// Parse `ip -j route show ...`.
pub fn parse_routes(text: &str) -> NetResult<Vec<Route>> {
    Ok(json(text, "ip route json")?
        .iter()
        .filter_map(|r| {
            Some(Route {
                destination: str_field(r, "dst")?,
                gateway: r
                    .get("gateway")
                    .and_then(Value::as_str)
                    .and_then(|g| g.parse().ok()),
                device: str_field(r, "dev"),
                protocol: str_field(r, "protocol"),
                metric: r
                    .get("metric")
                    .and_then(Value::as_u64)
                    .and_then(|m| u32::try_from(m).ok()),
                preferred_source: r
                    .get("prefsrc")
                    .and_then(Value::as_str)
                    .and_then(|g| g.parse().ok()),
                table: r.get("table").map(|t| {
                    t.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| t.to_string())
                }),
            })
        })
        .collect())
}

/// Parse `ip -j route get <ip>`.
pub fn parse_route_get(destination: IpAddr, text: &str) -> NetResult<RouteLookup> {
    let arr = json(text, "ip route get json")?;
    let r = arr.first().ok_or_else(|| NetError::Parse {
        what: "ip route get json",
        reason: "empty".into(),
    })?;
    Ok(RouteLookup {
        destination,
        device: str_field(r, "dev"),
        gateway: r
            .get("gateway")
            .and_then(Value::as_str)
            .and_then(|g| g.parse().ok()),
        source: r
            .get("prefsrc")
            .and_then(Value::as_str)
            .and_then(|g| g.parse().ok()),
    })
}

/// Parse `ip -j rule show`.
pub fn parse_rules(text: &str) -> NetResult<Vec<Rule>> {
    Ok(json(text, "ip rule json")?
        .iter()
        .map(|r| {
            let mut parts = Vec::new();
            if r.get("not").is_some() {
                parts.push("not".to_owned());
            }
            for k in [
                "src",
                "dst",
                "fwmark",
                "iif",
                "oif",
                "suppress_prefixlength",
            ] {
                if let Some(v) = r.get(k) {
                    let val = v
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| v.to_string());
                    parts.push(format!("{k} {val}"));
                }
            }
            if let Some(t) = r.get("table") {
                parts.push(format!(
                    "table {}",
                    t.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| t.to_string())
                ));
            }
            Rule {
                priority: r
                    .get("priority")
                    .and_then(Value::as_u64)
                    .and_then(|p| u32::try_from(p).ok()),
                summary: parts.join(" "),
            }
        })
        .collect())
}

/// Default routes (IPv4 and IPv6).
pub fn default_routes(runner: &dyn CommandRunner) -> NetResult<Vec<Route>> {
    let mut routes = parse_routes(&ip(runner, &["-j", "-4", "route", "show", "default"])?)?;
    // IPv6 may be disabled entirely; that is not an error.
    if let Ok(text) = ip(runner, &["-j", "-6", "route", "show", "default"]) {
        routes.extend(parse_routes(&text).unwrap_or_default());
    }
    Ok(routes)
}

/// Main routing table (IPv4).
pub fn main_routes(runner: &dyn CommandRunner) -> NetResult<Vec<Route>> {
    parse_routes(&ip(runner, &["-j", "-4", "route", "show"])?)
}

/// Policy rules (IPv4).
pub fn rules(runner: &dyn CommandRunner) -> NetResult<Vec<Rule>> {
    parse_rules(&ip(runner, &["-j", "-4", "rule", "show"])?)
}

/// How would a packet to `destination` be routed right now?
pub fn route_get(runner: &dyn CommandRunner, destination: IpAddr) -> NetResult<RouteLookup> {
    let fam = if destination.is_ipv4() { "-4" } else { "-6" };
    let text = ip(
        runner,
        &["-j", fam, "route", "get", &destination.to_string()],
    )?;
    parse_route_get(destination, &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraith_core::exec::MockRunner;

    #[test]
    fn parses_real_shapes() {
        let routes = parse_routes(r#"[{"dst":"default","gateway":"192.168.1.1","dev":"wlo1","protocol":"dhcp","prefsrc":"192.168.1.7","metric":600,"flags":[]},{"dst":"10.100.0.0/24","dev":"wg0","scope":"link","flags":[]}]"#).unwrap_or_default();
        assert_eq!(routes.len(), 2);
        assert_eq!(routes[0].metric, Some(600));
        assert_eq!(
            routes[0].gateway.map(|g| g.to_string()).as_deref(),
            Some("192.168.1.1")
        );
        let get = parse_route_get(
            "155.133.248.36"
                .parse()
                .unwrap_or(IpAddr::from([0, 0, 0, 0])),
            r#"[{"dst":"155.133.248.36","gateway":"192.168.1.1","dev":"wlo1","prefsrc":"192.168.1.7","flags":[],"uid":1000,"cache":[]}]"#,
        );
        assert_eq!(get.ok().and_then(|g| g.device).as_deref(), Some("wlo1"));
        let rules = parse_rules(r#"[{"priority":32764,"src":"all","table":"main","suppress_prefixlength":0},{"priority":32765,"not":null,"src":"all","fwmark":"0xca6c","table":"51820"}]"#).unwrap_or_default();
        assert_eq!(rules[1].summary, "not src all fwmark 0xca6c table 51820");
        assert!(parse_routes("").map(|r| r.is_empty()).unwrap_or(false));
        assert!(parse_routes("nope").is_err());
    }

    #[test]
    fn ipv6_failure_is_tolerated() {
        let m = MockRunner::new()
            .respond_when(
                Tool::Ip,
                "-4 route show default",
                r#"[{"dst":"default","gateway":"192.168.1.1","dev":"wlo1"}]"#,
            )
            .fail(Tool::Ip, 2, "IPv6 disabled");
        let r = default_routes(&m).unwrap_or_default();
        assert_eq!(r.len(), 1);
    }
}
