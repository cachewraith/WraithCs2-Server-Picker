//! Network interfaces from `ip -j -d addr show`.

use std::net::IpAddr;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use wraith_core::exec::{CommandRunner, CommandSpec, Tool};

use crate::{NetError, NetResult, tool_failed};

/// Kind of interface, derived from `linkinfo.info_kind` / `link_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceKind {
    Loopback,
    Ethernet,
    Wireless,
    WireGuard,
    Tunnel,
    Bridge,
    Virtual,
    Other,
}

/// One address on an interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InterfaceAddress {
    pub address: IpAddr,
    pub prefix_len: u8,
    pub scope: String,
}

/// One interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NetInterface {
    pub name: String,
    pub kind: InterfaceKind,
    pub operstate: String,
    /// Administratively up (`UP` flag).
    pub up: bool,
    /// Carrier present (`LOWER_UP`).
    pub lower_up: bool,
    pub mtu: Option<u32>,
    pub addresses: Vec<InterfaceAddress>,
}

impl NetInterface {
    /// Interface is usable (UP and LOWER_UP).
    pub fn is_active(&self) -> bool {
        self.up && self.lower_up
    }
}

/// Parse `ip -j -d addr show`. `is_wireless` decides whether an Ethernet-type
/// link is Wi-Fi (checked via `/sys/class/net/<if>/wireless` in production).
pub fn parse_interfaces(
    json: &str,
    is_wireless: impl Fn(&str) -> bool,
) -> NetResult<Vec<NetInterface>> {
    let v: Value = serde_json::from_str(json).map_err(|e| NetError::Parse {
        what: "ip addr json",
        reason: e.to_string(),
    })?;
    let arr = v.as_array().ok_or_else(|| NetError::Parse {
        what: "ip addr json",
        reason: "not an array".into(),
    })?;
    Ok(arr
        .iter()
        .filter_map(|i| {
            let name = i.get("ifname")?.as_str()?.to_owned();
            let flags: Vec<&str> = i
                .get("flags")
                .and_then(Value::as_array)
                .map(|f| f.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let info_kind = i
                .pointer("/linkinfo/info_kind")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let link_type = i
                .get("link_type")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let kind = match (info_kind, link_type) {
                ("wireguard", _) => InterfaceKind::WireGuard,
                ("bridge", _) => InterfaceKind::Bridge,
                ("veth" | "dummy" | "macvlan" | "vlan" | "tap" | "vxlan", _) => {
                    InterfaceKind::Virtual
                }
                ("tun" | "ipip" | "gre" | "sit" | "ip6tnl", _) => InterfaceKind::Tunnel,
                (_, "loopback") => InterfaceKind::Loopback,
                ("", "ether") if is_wireless(&name) => InterfaceKind::Wireless,
                ("", "ether") => InterfaceKind::Ethernet,
                (_, "none") => InterfaceKind::Tunnel,
                _ => InterfaceKind::Other,
            };
            let addresses = i
                .get("addr_info")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|ai| {
                            Some(InterfaceAddress {
                                address: ai.get("local")?.as_str()?.parse().ok()?,
                                prefix_len: u8::try_from(ai.get("prefixlen")?.as_u64()?).ok()?,
                                scope: ai
                                    .get("scope")
                                    .and_then(Value::as_str)
                                    .unwrap_or("global")
                                    .to_owned(),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(NetInterface {
                name,
                kind,
                operstate: i
                    .get("operstate")
                    .and_then(Value::as_str)
                    .unwrap_or("UNKNOWN")
                    .to_owned(),
                up: flags.contains(&"UP"),
                lower_up: flags.contains(&"LOWER_UP"),
                mtu: i
                    .get("mtu")
                    .and_then(Value::as_u64)
                    .and_then(|m| u32::try_from(m).ok()),
                addresses,
            })
        })
        .collect())
}

/// List interfaces.
pub fn list_interfaces(runner: &dyn CommandRunner) -> NetResult<Vec<NetInterface>> {
    let out = runner.run(
        &CommandSpec::new(Tool::Ip)
            .args(["-j", "-d", "addr", "show"])
            .timeout(Duration::from_secs(10)),
    )?;
    if !out.success() {
        return Err(tool_failed("ip", &out));
    }
    parse_interfaces(&out.stdout, |name| {
        std::path::Path::new("/sys/class/net")
            .join(name)
            .join("wireless")
            .exists()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Captured on Arch (iproute2 7.3.0), MAC addresses removed.
    const SAMPLE: &str = r#"[
      {"ifindex":1,"ifname":"lo","flags":["LOOPBACK","UP","LOWER_UP"],"mtu":65536,"operstate":"UNKNOWN","link_type":"loopback","addr_info":[{"family":"inet","local":"127.0.0.1","prefixlen":8,"scope":"host"}]},
      {"ifindex":3,"ifname":"wlo1","flags":["BROADCAST","MULTICAST","UP","LOWER_UP"],"mtu":1500,"operstate":"UP","link_type":"ether","addr_info":[{"family":"inet","local":"192.168.1.7","prefixlen":24,"scope":"global"},{"family":"inet6","local":"fe80::ef55:1969:9faa:b2db","prefixlen":64,"scope":"link"}]},
      {"ifindex":2,"ifname":"enp3s0","flags":["NO-CARRIER","BROADCAST","MULTICAST","UP"],"mtu":1500,"operstate":"DOWN","link_type":"ether","addr_info":[]},
      {"ifindex":5,"ifname":"wg0","flags":["POINTOPOINT","NOARP","UP","LOWER_UP"],"mtu":1420,"operstate":"UNKNOWN","link_type":"none","linkinfo":{"info_kind":"wireguard"},"addr_info":[{"family":"inet","local":"10.100.0.12","prefixlen":32,"scope":"global","label":"wg0"}]},
      {"ifindex":7,"ifname":"docker0","flags":["NO-CARRIER","BROADCAST","MULTICAST","UP"],"mtu":1500,"operstate":"DOWN","link_type":"ether","linkinfo":{"info_kind":"bridge"},"addr_info":[]}
    ]"#;

    #[test]
    fn classifies() {
        let ifs = parse_interfaces(SAMPLE, |n| n.starts_with("wl")).unwrap_or_default();
        let kind = |n: &str| ifs.iter().find(|i| i.name == n).map(|i| i.kind);
        assert_eq!(kind("lo"), Some(InterfaceKind::Loopback));
        assert_eq!(kind("wlo1"), Some(InterfaceKind::Wireless));
        assert_eq!(kind("enp3s0"), Some(InterfaceKind::Ethernet));
        assert_eq!(kind("wg0"), Some(InterfaceKind::WireGuard));
        assert_eq!(kind("docker0"), Some(InterfaceKind::Bridge));
        let wg = ifs.iter().find(|i| i.name == "wg0");
        assert!(wg.is_some_and(|w| w.is_active() && w.addresses.len() == 1));
        assert!(
            ifs.iter()
                .find(|i| i.name == "enp3s0")
                .is_some_and(|e| !e.is_active())
        );
        assert!(parse_interfaces("{}", |_| false).is_err());
    }
}
