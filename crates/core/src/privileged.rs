//! Protocol between the unprivileged desktop application and the privileged
//! helper (`wraithcs2-helper`, launched through `pkexec`).
//!
//! The helper accepts exactly one JSON [`PrivilegedRequest`] on stdin and
//! writes exactly one JSON [`PrivilegedResponse`] on stdout. Requests contain
//! *structured data only* – never command lines or nftables scripts – and the
//! helper re-validates every field because it cannot trust its caller.

use std::net::IpAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::validate::InterfaceName;

/// Protocol version; the helper refuses requests with a different version.
pub const PROTOCOL_VERSION: u32 = 1;

/// Hard upper bound on firewall set elements accepted by the helper.
pub const MAX_FIREWALL_ELEMENTS: usize = 4096;

/// Desired state of the application-owned nftables table.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirewallPlan {
    /// Relay addresses whose outbound traffic is counted (never blocked).
    pub observe: Vec<IpAddr>,
    /// Relay addresses whose outbound UDP traffic is dropped.
    pub block: Vec<IpAddr>,
}

impl FirewallPlan {
    /// A plan with nothing to do means "the table should not exist".
    pub fn is_empty(&self) -> bool {
        self.observe.is_empty() && self.block.is_empty()
    }
}

/// Everything the helper can be asked to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PrivilegedAction {
    /// List table names of the whole ruleset (read-only) and dump the
    /// application-owned table if it exists.
    FirewallInspect,
    /// Replace the application-owned table atomically with `plan`.
    FirewallApply { plan: FirewallPlan },
    /// Delete the application-owned table if it exists.
    FirewallRemove,
    /// `wg-quick up` a validated profile configuration.
    WgUp {
        config_path: PathBuf,
        interface: InterfaceName,
    },
    /// `wg-quick down` an interface previously brought up by the helper.
    WgDown { interface: InterfaceName },
    /// Read peer status of a WireGuard interface (never includes private keys).
    WgStatus { interface: InterfaceName },
}

/// Envelope sent on the helper's stdin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrivilegedRequest {
    pub version: u32,
    #[serde(flatten)]
    pub action: PrivilegedAction,
}

impl PrivilegedRequest {
    /// Wrap an action with the current protocol version.
    pub fn new(action: PrivilegedAction) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            action,
        }
    }
}

/// Envelope written on the helper's stdout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrivilegedResponse {
    pub ok: bool,
    /// Human readable summary (already redacted).
    pub message: String,
    /// Action-specific payload.
    #[serde(default)]
    pub data: serde_json::Value,
}

/// Payload of a successful [`PrivilegedAction::FirewallInspect`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FirewallInspection {
    /// `(family, name)` of every table in the ruleset. Read-only information.
    pub tables: Vec<(String, String)>,
    /// Raw `nft -j list table inet wraithcs2` output, if the table exists.
    pub app_table_json: Option<String>,
}

/// One WireGuard peer as reported by `wg show`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WgPeerStatus {
    pub public_key: String,
    pub endpoint: Option<String>,
    /// Unix seconds, `None` if never.
    pub latest_handshake: Option<u64>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

/// Payload of a successful [`PrivilegedAction::WgStatus`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WgStatus {
    pub interface: String,
    pub public_key: Option<String>,
    pub listen_port: Option<u16>,
    pub peers: Vec<WgPeerStatus>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_roundtrip() {
        let req = PrivilegedRequest::new(PrivilegedAction::FirewallApply {
            plan: FirewallPlan {
                observe: vec![],
                block: vec![
                    "155.133.248.36"
                        .parse()
                        .unwrap_or(IpAddr::from([0, 0, 0, 0])),
                ],
            },
        });
        let json = serde_json::to_string(&req).unwrap_or_default();
        assert!(json.contains("\"action\":\"firewall_apply\""));
        let back: Result<PrivilegedRequest, _> = serde_json::from_str(&json);
        assert_eq!(back.ok(), Some(req));
    }

    #[test]
    fn rejects_bad_interface_in_request() {
        let json = r#"{"version":1,"action":"wg_down","interface":"wg0; reboot"}"#;
        assert!(serde_json::from_str::<PrivilegedRequest>(json).is_err());
    }

    #[test]
    fn rejects_unknown_action() {
        let json = r#"{"version":1,"action":"run_shell","cmd":"id"}"#;
        assert!(serde_json::from_str::<PrivilegedRequest>(json).is_err());
    }
}
