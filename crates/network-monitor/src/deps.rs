//! System dependency report.

use std::path::Path;

use serde::Serialize;
use wraith_core::exec::{CommandRunner, Tool};

use crate::processes::find_polkit_agent;

/// One tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolStatus {
    pub tool: Tool,
    pub binary: &'static str,
    pub arch_package: &'static str,
    pub required: bool,
    pub installed: bool,
    pub purpose: &'static str,
}

/// Full report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DependencyReport {
    pub tools: Vec<ToolStatus>,
    /// Running polkit agent; without one pkexec cannot prompt from the GUI.
    pub polkit_agent: Option<String>,
    pub missing_required: Vec<&'static str>,
}

fn purpose(tool: Tool) -> &'static str {
    match tool {
        Tool::Ip => "interfaces, routes, route lookups",
        Tool::Ping => "latency, jitter and packet-loss tests",
        Tool::Traceroute => "path discovery",
        Tool::Mtr => "per-hop loss and latency",
        Tool::Nft => "firewall inspection and region filters",
        Tool::Wg => "WireGuard peer status",
        Tool::WgQuick => "connecting / disconnecting WireGuard profiles",
        Tool::Resolvectl => "DNS inspection with systemd-resolved",
        Tool::Pkexec => "privilege escalation for the helper",
        Tool::Unshare => "unprivileged firewall syntax validation",
        Tool::Resolvconf => "DNS handling for WireGuard profiles with DNS=",
    }
}

/// Build the report.
pub fn check(runner: &dyn CommandRunner) -> DependencyReport {
    let tools: Vec<ToolStatus> = Tool::ALL
        .iter()
        .map(|t| ToolStatus {
            tool: *t,
            binary: t.binary(),
            arch_package: t.arch_package(),
            required: t.required(),
            installed: runner.has_tool(*t),
            purpose: purpose(*t),
        })
        .collect();
    let missing_required = tools
        .iter()
        .filter(|t| t.required && !t.installed)
        .map(|t| t.binary)
        .collect();
    DependencyReport {
        tools,
        polkit_agent: find_polkit_agent(Path::new("/proc")),
        missing_required,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraith_core::exec::MockRunner;

    #[test]
    fn reports_missing() {
        let r = check(&MockRunner::new().without(Tool::Ping).without(Tool::Mtr));
        assert_eq!(r.missing_required, vec!["ping"]);
        assert!(
            r.tools
                .iter()
                .any(|t| t.binary == "mtr" && !t.installed && !t.required)
        );
    }
}
