//! Client for the privileged helper (`wraithcs2-helper`) via `pkexec`.
//!
//! Helper discovery:
//! 1. Installed locations (`/usr/lib/wraithcs2/`, `/usr/local/lib/wraithcs2/`):
//!    accepted only if the binary and its directory are owned by root and not
//!    writable by group/others.
//! 2. Development: `WRAITHCS2_DEV_HELPER=<path>` (set by `scripts/dev.sh`).
//!    Marked untrusted and clearly shown as such in the UI.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use wraith_core::exec::{CommandRunner, CommandSpec, Tool};
use wraith_core::privileged::{PrivilegedAction, PrivilegedRequest, PrivilegedResponse};
use wraith_core::redact::redact_wireguard_secrets;

use crate::errors::{AppError, AppResult};

const INSTALLED: &[&str] = &[
    "/usr/lib/wraithcs2/wraithcs2-helper",
    "/usr/local/lib/wraithcs2/wraithcs2-helper",
];

/// What the UI needs to know about privilege escalation.
#[derive(Debug, Clone, Serialize)]
pub struct HelperInfo {
    pub path: Option<PathBuf>,
    /// Root-owned installed helper.
    pub trusted: bool,
    /// Development helper from the build directory.
    pub development: bool,
    pub pkexec_available: bool,
    pub polkit_agent: Option<String>,
    /// Why privileged actions are unavailable, if they are.
    pub problem: Option<String>,
}

fn root_owned_and_locked(path: &Path) -> bool {
    let ok = |p: &Path| {
        std::fs::metadata(p)
            .map(|m| m.uid() == 0 && m.mode() & 0o022 == 0)
            .unwrap_or(false)
    };
    ok(path) && path.parent().is_some_and(ok)
}

/// Locate the helper.
pub fn discover(runner: &dyn CommandRunner, polkit_agent: Option<String>) -> HelperInfo {
    let pkexec_available = runner.has_tool(Tool::Pkexec);
    let mut info = HelperInfo {
        path: None,
        trusted: false,
        development: false,
        pkexec_available,
        polkit_agent,
        problem: None,
    };
    if let Some(p) = INSTALLED.iter().map(Path::new).find(|p| p.is_file()) {
        if root_owned_and_locked(p) {
            info.path = Some(p.to_path_buf());
            info.trusted = true;
        } else {
            info.problem = Some(format!(
                "{} exists but is not root-owned and locked down; refusing to use it",
                p.display()
            ));
        }
    }
    if info.path.is_none()
        && let Some(dev) = std::env::var_os("WRAITHCS2_DEV_HELPER").map(PathBuf::from)
        && dev.is_absolute()
        && dev.is_file()
    {
        info.path = Some(dev);
        info.development = true;
        info.problem = None;
    }
    if info.path.is_none() && info.problem.is_none() {
        info.problem =
            Some("privileged helper not installed (see scripts/install-helper.sh)".into());
    } else if !pkexec_available {
        info.problem = Some("pkexec is not installed (pacman -S polkit)".into());
    } else if info.polkit_agent.is_none() {
        info.problem = Some(
            "no polkit authentication agent is running, so pkexec cannot ask for your password. On Hyprland: sudo pacman -S hyprpolkitagent, then add `exec-once = systemctl --user start hyprpolkitagent` to hyprland.conf".into(),
        );
    }
    info
}

/// Run one privileged action. Blocks while the user authenticates.
pub fn call(
    runner: &dyn CommandRunner,
    info: &HelperInfo,
    action: PrivilegedAction,
) -> AppResult<serde_json::Value> {
    let path = info.path.as_ref().ok_or_else(|| {
        AppError::Privileged(
            info.problem
                .clone()
                .unwrap_or_else(|| "helper unavailable".into()),
        )
    })?;
    let request = serde_json::to_vec(&PrivilegedRequest::new(action))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let spec = CommandSpec::new(Tool::Pkexec)
        .arg(path.as_os_str())
        .arg("--stdin-json")
        .stdin(request)
        .timeout(Duration::from_secs(180));
    let out = runner.run(&spec)?;
    // pkexec: 126 = dismissed / not authorized, 127 = could not authenticate (e.g. no agent).
    match out.status {
        Some(126) => {
            return Err(AppError::Privileged(
                "authentication was cancelled or not authorized".into(),
            ));
        }
        Some(127) => {
            let detail = redact_wireguard_secrets(out.stderr.trim());
            return Err(AppError::Privileged(
                if detail.contains("authentication agent") {
                    "no polkit authentication agent is running; install and start one (e.g. hyprpolkitagent)".into()
                } else {
                    format!("pkexec could not authenticate: {detail}")
                },
            ));
        }
        _ => {}
    }
    let line = out
        .stdout
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('{'))
        .unwrap_or_default();
    let resp: PrivilegedResponse = serde_json::from_str(line).map_err(|_| {
        AppError::Privileged(format!(
            "unexpected helper output: {}",
            redact_wireguard_secrets(out.stderr.trim())
                .chars()
                .take(400)
                .collect::<String>()
        ))
    })?;
    if resp.ok {
        Ok(resp.data)
    } else {
        Err(AppError::Privileged(resp.message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraith_core::exec::MockRunner;

    fn info() -> HelperInfo {
        HelperInfo {
            path: Some("/usr/lib/wraithcs2/wraithcs2-helper".into()),
            trusted: true,
            development: false,
            pkexec_available: true,
            polkit_agent: Some("hyprpolkitagent".into()),
            problem: None,
        }
    }

    #[test]
    fn maps_pkexec_results() {
        let ok = MockRunner::new().respond(
            Tool::Pkexec,
            "{\"ok\":true,\"message\":\"x\",\"data\":{\"a\":1}}\n",
        );
        assert_eq!(
            call(&ok, &info(), PrivilegedAction::FirewallInspect).ok(),
            Some(serde_json::json!({"a":1}))
        );
        let cancelled = MockRunner::new().fail(Tool::Pkexec, 126, "");
        assert!(matches!(
            call(&cancelled, &info(), PrivilegedAction::FirewallInspect),
            Err(AppError::Privileged(_))
        ));
        let no_agent = MockRunner::new().fail(
            Tool::Pkexec,
            127,
            "Error executing command as another user: No authentication agent found.",
        );
        let err = call(&no_agent, &info(), PrivilegedAction::FirewallInspect)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(err.contains("polkit"));
        let helper_err = MockRunner::new().respond(
            Tool::Pkexec,
            "{\"ok\":false,\"message\":\"nope\",\"data\":null}",
        );
        assert_eq!(
            call(&helper_err, &info(), PrivilegedAction::FirewallRemove)
                .err()
                .map(|e| e.to_string())
                .as_deref(),
            Some("nope")
        );
        let missing = HelperInfo {
            path: None,
            problem: Some("not installed".into()),
            ..info()
        };
        assert!(call(&ok, &missing, PrivilegedAction::FirewallInspect).is_err());
    }

    #[test]
    fn request_is_sent_on_stdin_not_argv() {
        let m =
            MockRunner::new().respond(Tool::Pkexec, "{\"ok\":true,\"message\":\"\",\"data\":null}");
        let _ = call(&m, &info(), PrivilegedAction::FirewallRemove);
        let calls = m.calls();
        assert_eq!(calls[0].args.len(), 2);
        assert!(
            calls[0]
                .stdin
                .as_ref()
                .is_some_and(|s| String::from_utf8_lossy(s).contains("firewall_remove"))
        );
    }
}
