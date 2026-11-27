//! System dependency report with distribution-specific install hints.

use std::path::Path;

use serde::Serialize;
use wraith_core::distro::Distro;
use wraith_core::exec::{CommandRunner, Tool};

use crate::processes::find_polkit_agent;

/// One tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolStatus {
    pub tool: Tool,
    pub binary: &'static str,
    /// Package providing the tool on the detected distribution.
    pub package: &'static str,
    pub required: bool,
    pub installed: bool,
    pub purpose: &'static str,
}

/// Full report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DependencyReport {
    pub distro: Distro,
    pub tools: Vec<ToolStatus>,
    /// Running polkit agent; without one pkexec cannot prompt from the GUI.
    pub polkit_agent: Option<String>,
    /// How to get a polkit agent on this desktop, if none runs.
    pub polkit_agent_hint: Option<String>,
    pub missing_required: Vec<&'static str>,
    /// One command installing every missing tool, if the distro is known.
    pub install_command: Option<String>,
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
        Tool::Install => "installing the privileged helper",
        Tool::Rm => "removing the app-installed helper",
        Tool::Dpkg | Tool::Rpm => "package queries and uninstall",
    }
}

/// Build the report for the detected distribution.
pub fn check(runner: &dyn CommandRunner) -> DependencyReport {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    check_for(
        runner,
        Distro::detect(),
        &desktop,
        find_polkit_agent(Path::new("/proc")),
    )
}

/// Build the report for an explicit distribution (testable).
pub fn check_for(
    runner: &dyn CommandRunner,
    distro: Distro,
    desktop: &str,
    polkit_agent: Option<String>,
) -> DependencyReport {
    let tools: Vec<ToolStatus> = Tool::ALL
        .iter()
        .map(|t| ToolStatus {
            tool: *t,
            binary: t.binary(),
            package: distro.package_for(*t),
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
    let mut missing_pkgs: Vec<&str> = tools
        .iter()
        .filter(|t| !t.installed)
        .map(|t| t.package)
        .collect();
    missing_pkgs.sort_unstable();
    missing_pkgs.dedup();
    DependencyReport {
        install_command: distro.install_command(&missing_pkgs),
        polkit_agent_hint: polkit_agent
            .is_none()
            .then(|| distro.polkit_agent_hint(desktop)),
        distro,
        tools,
        polkit_agent,
        missing_required,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraith_core::exec::MockRunner;

    #[test]
    fn reports_missing_with_distro_commands() {
        let runner = MockRunner::new().without(Tool::Ping).without(Tool::Mtr);
        let r = check_for(
            &runner,
            Distro::parse("ID=ubuntu\nID_LIKE=debian"),
            "GNOME",
            Some("gnome-shell".into()),
        );
        assert_eq!(r.missing_required, vec!["ping"]);
        assert_eq!(
            r.install_command.as_deref(),
            Some("sudo apt install iputils-ping mtr-tiny")
        );
        assert!(r.polkit_agent_hint.is_none());

        let r = check_for(&runner, Distro::parse("ID=fedora"), "Hyprland", None);
        assert_eq!(
            r.install_command.as_deref(),
            Some("sudo dnf install iputils mtr")
        );
        assert!(
            r.polkit_agent_hint
                .is_some_and(|h| h.contains("hyprpolkitagent"))
        );

        let all = check_for(
            &MockRunner::new(),
            Distro::parse("ID=arch"),
            "",
            Some("x".into()),
        );
        assert!(all.install_command.is_none());
    }
}
