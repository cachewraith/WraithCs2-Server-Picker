//! Privileged helper (`wraithcs2-helper`) discovery, installation and calls.
//!
//! Where the helper comes from:
//! * `.deb` / `.rpm`: installed by the package to `/usr/lib/wraithcs2/` (root-owned).
//! * AppImage: shipped inside the image at `$APPDIR/usr/lib/wraithcs2/`. A FUSE
//!   mount is not usable by root, so "Install helper" stages a copy in the
//!   user's cache directory and runs `pkexec install` to place it, root-owned,
//!   in `/usr/local/lib/wraithcs2/`.
//! * Development: `WRAITHCS2_DEV_HELPER=<path>` (set by `scripts/dev.sh`),
//!   shown as untrusted.
//!
//! Installed helpers are only used if the binary and its directory are owned by
//! root and not writable by group/others.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Serialize;
use wraith_core::exec::{CommandOutput, CommandRunner, CommandSpec, Tool};
use wraith_core::privileged::{
    PROTOCOL_VERSION, PrivilegedAction, PrivilegedRequest, PrivilegedResponse,
};
use wraith_core::redact::redact_wireguard_secrets;

use crate::errors::{AppError, AppResult};

/// Installed by `.deb` / `.rpm` packages.
pub const PACKAGED_HELPER: &str = "/usr/lib/wraithcs2/wraithcs2-helper";
/// Installed from the AppImage or `scripts/install-helper.sh`.
pub const LOCAL_HELPER: &str = "/usr/local/lib/wraithcs2/wraithcs2-helper";

/// What the UI needs to know about privilege escalation.
#[derive(Debug, Clone, Default, Serialize)]
pub struct HelperInfo {
    pub path: Option<PathBuf>,
    /// Root-owned installed helper.
    pub trusted: bool,
    /// Development helper from the build directory.
    pub development: bool,
    /// Helper version string (e.g. "0.2.0"), if it could be queried.
    pub version: Option<String>,
    /// Protocol differs from this app: it must be updated before use.
    pub outdated: bool,
    /// Works, but is an older/newer release than the app.
    pub version_mismatch: bool,
    /// A helper is bundled (AppImage) and can be installed or updated in one click.
    pub can_install: bool,
    pub pkexec_available: bool,
    pub polkit_agent: Option<String>,
    pub polkit_agent_hint: Option<String>,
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

/// Helper binary shipped inside a running AppImage.
pub fn bundled_helper() -> Option<PathBuf> {
    let appdir = std::env::var_os("APPDIR")?;
    let p = PathBuf::from(appdir).join("usr/lib/wraithcs2/wraithcs2-helper");
    p.is_file().then_some(p)
}

/// Parse `wraithcs2-helper 0.2.0 protocol 1`.
pub fn parse_version_line(line: &str) -> Option<(String, u32)> {
    let mut it = line.split_whitespace();
    (it.next()? == "wraithcs2-helper").then_some(())?;
    let version = it.next()?.to_owned();
    (it.next()? == "protocol").then_some(())?;
    Some((version, it.next()?.parse().ok()?))
}

fn query_version(path: &Path) -> Option<(String, u32)> {
    let out = Command::new(path)
        .arg("--version")
        .env_clear()
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    parse_version_line(String::from_utf8_lossy(&out.stdout).trim())
}

/// Locate the helper and assess whether privileged actions can work.
pub fn discover(
    runner: &dyn CommandRunner,
    polkit_agent: Option<String>,
    polkit_agent_hint: Option<String>,
) -> HelperInfo {
    let pkexec_available = runner.has_tool(Tool::Pkexec);
    let bundled = bundled_helper();
    let mut info = HelperInfo {
        pkexec_available,
        polkit_agent,
        polkit_agent_hint,
        ..HelperInfo::default()
    };
    let mut untrusted_found = None;

    for candidate in [PACKAGED_HELPER, LOCAL_HELPER].map(Path::new) {
        if !candidate.is_file() {
            continue;
        }
        if root_owned_and_locked(candidate) {
            info.path = Some(candidate.to_path_buf());
            info.trusted = true;
            break;
        }
        untrusted_found.get_or_insert(candidate);
    }
    if info.path.is_none()
        && let Some(dev) = std::env::var_os("WRAITHCS2_DEV_HELPER").map(PathBuf::from)
        && dev.is_absolute()
        && dev.is_file()
    {
        info.path = Some(dev);
        info.development = true;
    }
    if let Some(path) = &info.path {
        match query_version(path) {
            Some((v, proto)) => {
                info.outdated = proto != PROTOCOL_VERSION;
                info.version_mismatch = v != env!("CARGO_PKG_VERSION");
                info.version = Some(v);
            }
            // Helpers older than the --version flag.
            None => info.outdated = true,
        }
    }
    let local_or_missing = info
        .path
        .as_deref()
        .is_none_or(|p| p == Path::new(LOCAL_HELPER));
    info.can_install = bundled.is_some()
        && local_or_missing
        && (info.path.is_none() || info.outdated || info.version_mismatch);

    info.problem = if info.path.is_none() {
        Some(match (untrusted_found, &bundled) {
            (Some(p), _) => format!("{} exists but is not root-owned and locked down; refusing to use it", p.display()),
            (None, Some(_)) => "the privileged helper is not installed yet; use Install helper".into(),
            (None, None) => "the privileged helper is not installed (install the .deb/.rpm package, or run scripts/install-helper.sh)".into(),
        })
    } else if info.outdated {
        Some(if info.can_install {
            "the installed helper is from an older release; use Update helper".into()
        } else {
            "the installed helper is from an incompatible release; reinstall the package".into()
        })
    } else if !pkexec_available {
        Some("pkexec is not installed (package: polkit / pkexec)".into())
    } else if info.polkit_agent.is_none() {
        Some(format!(
            "no polkit authentication agent is running, so pkexec cannot ask for your password. {}",
            info.polkit_agent_hint.clone().unwrap_or_default()
        ))
    } else {
        None
    };
    info
}

/// Map pkexec exit codes to friendly errors.
fn pkexec_result(out: CommandOutput) -> AppResult<CommandOutput> {
    match out.status {
        Some(126) => Err(AppError::Privileged(
            "authentication was cancelled or not authorized".into(),
        )),
        Some(127) => {
            let detail = redact_wireguard_secrets(out.stderr.trim());
            Err(AppError::Privileged(
                if detail.contains("authentication agent") {
                    "no polkit authentication agent is running; start one and try again".into()
                } else {
                    format!("pkexec could not authenticate: {detail}")
                },
            ))
        }
        _ => Ok(out),
    }
}

/// Run an allow-listed system tool as root through pkexec.
pub fn pkexec_tool(
    runner: &dyn CommandRunner,
    tool: Tool,
    args: &[&std::ffi::OsStr],
) -> AppResult<CommandOutput> {
    let program = tool
        .resolve()
        .ok_or(wraith_core::CoreError::ToolMissing(tool.binary()))?;
    let spec = CommandSpec::new(Tool::Pkexec)
        .arg(program.into_os_string())
        .args(args.iter().copied())
        .timeout(Duration::from_secs(180));
    let out = pkexec_result(runner.run(&spec)?)?;
    if out.success() {
        Ok(out)
    } else {
        Err(AppError::Privileged(format!(
            "{} failed: {}",
            tool.binary(),
            out.stderr.trim()
        )))
    }
}

/// Install (or update) the helper bundled in the AppImage to [`LOCAL_HELPER`].
pub fn install_bundled(runner: &dyn CommandRunner, staging_dir: &Path) -> AppResult<()> {
    let src = bundled_helper().ok_or_else(|| {
        AppError::Unavailable("no bundled helper (this is not an AppImage build)".into())
    })?;
    // Root cannot read the user's FUSE mount: stage a private copy first.
    std::fs::create_dir_all(staging_dir).map_err(|e| AppError::Internal(e.to_string()))?;
    std::fs::set_permissions(staging_dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let staged = staging_dir.join("wraithcs2-helper");
    let _ = std::fs::remove_file(&staged);
    std::fs::copy(&src, &staged).map_err(|e| AppError::Internal(format!("staging helper: {e}")))?;
    let result = pkexec_tool(
        runner,
        Tool::Install,
        &["-D", "-o", "root", "-g", "root", "-m", "0755"]
            .map(std::ffi::OsStr::new)
            .into_iter()
            .chain([staged.as_os_str(), std::ffi::OsStr::new(LOCAL_HELPER)])
            .collect::<Vec<_>>(),
    );
    let _ = std::fs::remove_file(&staged);
    result.map(|_| ())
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
    if info.outdated {
        return Err(AppError::Privileged(
            info.problem
                .clone()
                .unwrap_or_else(|| "helper is outdated".into()),
        ));
    }
    let request = serde_json::to_vec(&PrivilegedRequest::new(action))
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let spec = CommandSpec::new(Tool::Pkexec)
        .arg(path.as_os_str())
        .arg("--stdin-json")
        .stdin(request)
        .timeout(Duration::from_secs(180));
    let out = pkexec_result(runner.run(&spec)?)?;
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
            path: Some(PACKAGED_HELPER.into()),
            trusted: true,
            pkexec_available: true,
            polkit_agent: Some("hyprpolkitagent".into()),
            version: Some(env!("CARGO_PKG_VERSION").into()),
            ..HelperInfo::default()
        }
    }

    #[test]
    fn version_line() {
        assert_eq!(
            parse_version_line("wraithcs2-helper 0.2.0 protocol 1"),
            Some(("0.2.0".into(), 1))
        );
        assert_eq!(parse_version_line("something else"), None);
        assert_eq!(
            parse_version_line("wraithcs2-helper 0.2.0 protocol x"),
            None
        );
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
        let outdated = HelperInfo {
            outdated: true,
            ..info()
        };
        assert!(
            call(&ok, &outdated, PrivilegedAction::FirewallInspect).is_err(),
            "outdated helpers are never called"
        );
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
