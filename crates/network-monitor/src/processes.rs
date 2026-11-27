//! Detection of running Steam and CS2 processes by scanning `/proc`.
//! Only process names are read; no process is inspected or modified.

use std::path::Path;

use serde::Serialize;

/// Running game-related processes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct GameProcesses {
    pub steam_pids: Vec<u32>,
    pub cs2_pids: Vec<u32>,
}

impl GameProcesses {
    pub fn steam_running(&self) -> bool {
        !self.steam_pids.is_empty()
    }
    pub fn cs2_running(&self) -> bool {
        !self.cs2_pids.is_empty()
    }
}

/// Scan a procfs root (normally `/proc`).
pub fn scan(proc_root: &Path) -> GameProcesses {
    let mut found = GameProcesses::default();
    let Ok(entries) = std::fs::read_dir(proc_root) else {
        return found;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) else {
            continue;
        };
        match comm.trim() {
            "steam" => found.steam_pids.push(pid),
            "cs2" => found.cs2_pids.push(pid),
            _ => {}
        }
    }
    found.steam_pids.sort_unstable();
    found.cs2_pids.sort_unstable();
    found
}

/// Names (argv[0] basenames) of known polkit authentication agents.
pub const POLKIT_AGENTS: &[&str] = &[
    "hyprpolkitagent",
    "polkit-gnome-authentication-agent-1",
    "polkit-kde-authentication-agent-1",
    "polkit-mate-authentication-agent-1",
    "lxqt-policykit-agent",
    "lxpolkit",
    "xfce-polkit",
    "mate-polkit",
    "polkit-efl-authentication-agent-1",
    "soteria",
    "polkit-agent-helper-1",
    "gnome-shell",
    "cinnamon",
    "pkttyagent",
];

/// Find a running polkit authentication agent, needed for pkexec prompts.
pub fn find_polkit_agent(proc_root: &Path) -> Option<String> {
    let entries = std::fs::read_dir(proc_root).ok()?;
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
            .is_none()
        {
            continue;
        }
        let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let argv0 = cmdline.split(|b| *b == 0).next().unwrap_or_default();
        let argv0 = String::from_utf8_lossy(argv0);
        let base = argv0.rsplit('/').next().unwrap_or_default();
        if let Some(agent) = POLKIT_AGENTS.iter().find(|a| **a == base) {
            return Some((*agent).to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_fake_proc() {
        let tmp = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        for (pid, comm, cmd) in [
            ("10", "steam\n", "/usr/bin/steam"),
            ("20", "cs2\n", "cs2"),
            ("30", "cs2.exe\n", "x"),
            ("40", "bash\n", "/usr/lib/hyprpolkitagent/hyprpolkitagent"),
        ] {
            let d = tmp.path().join(pid);
            std::fs::create_dir_all(&d).ok();
            std::fs::write(d.join("comm"), comm).ok();
            std::fs::write(d.join("cmdline"), format!("{cmd}\0--flag\0")).ok();
        }
        std::fs::create_dir_all(tmp.path().join("self")).ok();
        let p = scan(tmp.path());
        assert_eq!(p.steam_pids, vec![10]);
        assert_eq!(p.cs2_pids, vec![20], "lookalike cs2.exe must not count");
        assert_eq!(
            find_polkit_agent(tmp.path()).as_deref(),
            Some("hyprpolkitagent")
        );
    }
}
