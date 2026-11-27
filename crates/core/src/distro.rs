//! Linux distribution detection (`/etc/os-release`) and per-family package
//! names, so dependency hints show the right `pacman` / `apt` / `dnf` command.

use serde::Serialize;

use crate::exec::Tool;

/// Package-manager family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DistroFamily {
    /// Arch, Manjaro, EndeavourOS, CachyOS … (pacman)
    Arch,
    /// Debian, Ubuntu, Mint, Pop!_OS … (apt)
    Debian,
    /// Fedora, RHEL, Rocky, Alma, Nobara … (dnf)
    Fedora,
    /// Anything else (no package hints).
    Other,
}

/// Detected distribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Distro {
    pub family: DistroFamily,
    /// `PRETTY_NAME`, e.g. "Ubuntu 24.04.1 LTS".
    pub name: String,
    pub id: String,
    pub version_id: Option<String>,
}

impl Distro {
    /// Read `/etc/os-release` (falling back to `/usr/lib/os-release`).
    pub fn detect() -> Self {
        let text = std::fs::read_to_string("/etc/os-release")
            .or_else(|_| std::fs::read_to_string("/usr/lib/os-release"))
            .unwrap_or_default();
        Self::parse(&text)
    }

    /// Parse os-release content.
    pub fn parse(text: &str) -> Self {
        let get = |key: &str| {
            text.lines().find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == key).then(|| v.trim().trim_matches('"').trim_matches('\'').to_owned())
            })
        };
        let id = get("ID")
            .unwrap_or_else(|| "linux".into())
            .to_ascii_lowercase();
        let like = get("ID_LIKE").unwrap_or_default().to_ascii_lowercase();
        let ids: Vec<&str> = std::iter::once(id.as_str())
            .chain(like.split_whitespace())
            .collect();
        let family = if ids.iter().any(|i| *i == "arch" || *i == "archlinux") {
            DistroFamily::Arch
        } else if ids.iter().any(|i| matches!(*i, "debian" | "ubuntu")) {
            DistroFamily::Debian
        } else if ids
            .iter()
            .any(|i| matches!(*i, "fedora" | "rhel" | "centos"))
        {
            DistroFamily::Fedora
        } else {
            DistroFamily::Other
        };
        Self {
            family,
            name: get("PRETTY_NAME")
                .or_else(|| get("NAME"))
                .unwrap_or_else(|| "Linux".into()),
            id,
            version_id: get("VERSION_ID"),
        }
    }

    /// Package providing a tool on this distribution.
    pub fn package_for(&self, tool: Tool) -> &'static str {
        use DistroFamily::*;
        match (tool, self.family) {
            (Tool::Ip, Fedora) => "iproute",
            (Tool::Ip, _) => "iproute2",
            (Tool::Ping, Debian) => "iputils-ping",
            (Tool::Ping, _) => "iputils",
            (Tool::Traceroute, _) => "traceroute",
            (Tool::Mtr, Debian) => "mtr-tiny",
            (Tool::Mtr, _) => "mtr",
            (Tool::Nft, _) => "nftables",
            (Tool::Wg | Tool::WgQuick, _) => "wireguard-tools",
            (Tool::Resolvectl, Arch) => "systemd",
            (Tool::Resolvectl, _) => "systemd-resolved",
            (Tool::Pkexec, Debian) => "pkexec",
            (Tool::Pkexec, _) => "polkit",
            (Tool::Unshare, _) => "util-linux",
            (Tool::Resolvconf, Fedora) => "systemd-resolved",
            (Tool::Resolvconf, _) => "openresolv",
            (Tool::Install | Tool::Rm, _) => "coreutils",
            (Tool::Dpkg, _) => "dpkg",
            (Tool::Rpm, _) => "rpm",
        }
    }

    /// Command line that installs `packages`, or `None` for unknown families.
    pub fn install_command(&self, packages: &[&str]) -> Option<String> {
        if packages.is_empty() {
            return None;
        }
        let joined = packages.join(" ");
        match self.family {
            DistroFamily::Arch => Some(format!("sudo pacman -S --needed {joined}")),
            DistroFamily::Debian => Some(format!("sudo apt install {joined}")),
            DistroFamily::Fedora => Some(format!("sudo dnf install {joined}")),
            DistroFamily::Other => None,
        }
    }

    /// Suggested polkit agent for the current desktop.
    pub fn polkit_agent_hint(&self, desktop: &str) -> String {
        let d = desktop.to_ascii_lowercase();
        if d.contains("hyprland") {
            match self.family {
                DistroFamily::Arch => "sudo pacman -S hyprpolkitagent, then start it from your Hyprland config (exec-once = systemctl --user start hyprpolkitagent)".into(),
                _ => "install hyprpolkitagent (or polkit-gnome) and start it from hyprland.conf with exec-once".into(),
            }
        } else if d.contains("sway")
            || d.contains("i3")
            || d.contains("river")
            || d.contains("niri")
        {
            let pkg = match self.family {
                DistroFamily::Debian => "policykit-1-gnome",
                _ => "polkit-gnome",
            };
            format!(
                "install {pkg} and autostart /usr/lib/polkit-gnome/polkit-gnome-authentication-agent-1"
            )
        } else {
            "GNOME, KDE, Cinnamon, XFCE and MATE start a polkit agent automatically; log into a full desktop session".into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families() {
        let cases = [
            ("ID=arch\nPRETTY_NAME=\"Arch Linux\"", DistroFamily::Arch),
            ("ID=endeavouros\nID_LIKE=arch", DistroFamily::Arch),
            (
                "ID=ubuntu\nID_LIKE=debian\nVERSION_ID=\"24.04\"",
                DistroFamily::Debian,
            ),
            ("ID=debian\nVERSION_ID=\"12\"", DistroFamily::Debian),
            (
                "ID=linuxmint\nID_LIKE=\"ubuntu debian\"",
                DistroFamily::Debian,
            ),
            ("ID=fedora\nVERSION_ID=41", DistroFamily::Fedora),
            (
                "ID=\"rocky\"\nID_LIKE=\"rhel centos fedora\"",
                DistroFamily::Fedora,
            ),
            (
                "ID=opensuse-tumbleweed\nID_LIKE=\"opensuse suse\"",
                DistroFamily::Other,
            ),
            ("", DistroFamily::Other),
        ];
        for (text, fam) in cases {
            assert_eq!(Distro::parse(text).family, fam, "{text}");
        }
        assert_eq!(
            Distro::parse("ID=ubuntu\nVERSION_ID=\"24.04\"")
                .version_id
                .as_deref(),
            Some("24.04")
        );
    }

    #[test]
    fn package_names_and_commands() {
        let deb = Distro::parse("ID=ubuntu");
        let fed = Distro::parse("ID=fedora");
        let arch = Distro::parse("ID=arch");
        assert_eq!(deb.package_for(Tool::Ping), "iputils-ping");
        assert_eq!(fed.package_for(Tool::Ip), "iproute");
        assert_eq!(arch.package_for(Tool::Mtr), "mtr");
        assert_eq!(
            deb.install_command(&["mtr-tiny"]).as_deref(),
            Some("sudo apt install mtr-tiny")
        );
        assert_eq!(
            fed.install_command(&["mtr"]).as_deref(),
            Some("sudo dnf install mtr")
        );
        assert!(Distro::parse("ID=nixos").install_command(&["x"]).is_none());
    }
}
