//! In-app uninstall. Shows exactly what will run, then:
//! * `.deb`: `pkexec dpkg -r <package>` (the package's prerm removes the app's
//!   nftables table and stops app-started tunnels),
//! * `.rpm`: `pkexec rpm -e <package>` (same cleanup in %preun),
//! * AppImage: deletes the AppImage file and, if installed, removes the helper
//!   from `/usr/local/lib/wraithcs2` (pkexec),
//! * optionally deletes the app's own config/data/cache directories.

use std::ffi::OsStr;
use std::path::PathBuf;

use serde::Serialize;
use wraith_config::AppPaths;
use wraith_core::exec::{CommandRunner, CommandSpec, Tool};

use crate::errors::{AppError, AppResult};
use crate::services::privileged::{LOCAL_HELPER, pkexec_tool};
use crate::services::updater::InstallKind;

/// What uninstalling will do.
#[derive(Debug, Clone, Serialize)]
pub struct UninstallPlan {
    pub install_kind: InstallKind,
    pub supported: bool,
    pub package: Option<String>,
    pub appimage_path: Option<PathBuf>,
    pub removes_local_helper: bool,
    /// Human-readable commands that will run.
    pub commands: Vec<String>,
    pub data_dirs: Vec<PathBuf>,
    pub note: Option<String>,
}

fn package_owning_exe(runner: &dyn CommandRunner, kind: InstallKind) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let (tool, args): (Tool, Vec<&OsStr>) = match kind {
        InstallKind::Deb => (Tool::Dpkg, vec![OsStr::new("-S"), exe.as_os_str()]),
        InstallKind::Rpm => (
            Tool::Rpm,
            vec![
                OsStr::new("-qf"),
                OsStr::new("--qf"),
                OsStr::new("%{NAME}"),
                exe.as_os_str(),
            ],
        ),
        _ => return None,
    };
    let out = runner.run(&CommandSpec::new(tool).args(args)).ok()?;
    if !out.success() {
        return None;
    }
    // dpkg: "package-name: /usr/bin/x"; rpm: "package-name"
    let name = out
        .stdout
        .lines()
        .next()?
        .split(':')
        .next()?
        .trim()
        .to_owned();
    let valid = !name.is_empty()
        && name.len() < 100
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'+' | b'_'));
    valid.then_some(name)
}

/// Build the plan (no changes).
pub fn plan(runner: &dyn CommandRunner, paths: &AppPaths) -> UninstallPlan {
    let kind = InstallKind::detect();
    let data_dirs = vec![
        paths.config_dir.clone(),
        paths.data_dir.clone(),
        paths.cache_dir.clone(),
    ];
    let mut plan = UninstallPlan {
        install_kind: kind,
        supported: false,
        package: None,
        appimage_path: None,
        removes_local_helper: false,
        commands: Vec::new(),
        data_dirs,
        note: None,
    };
    match kind {
        InstallKind::Deb | InstallKind::Rpm => {
            plan.package = package_owning_exe(runner, kind);
            match &plan.package {
                Some(p) => {
                    plan.supported = true;
                    plan.commands.push(if kind == InstallKind::Deb {
                        format!("pkexec dpkg -r {p}")
                    } else {
                        format!("pkexec rpm -e {p}")
                    });
                }
                None => {
                    plan.note = Some("could not determine which package installed this app".into())
                }
            }
        }
        InstallKind::AppImage => {
            plan.appimage_path = std::env::var_os("APPIMAGE").map(PathBuf::from);
            plan.supported = plan.appimage_path.is_some();
            if let Some(p) = &plan.appimage_path {
                plan.commands.push(format!("rm {}", p.display()));
            }
            if std::path::Path::new(LOCAL_HELPER).exists() {
                plan.removes_local_helper = true;
                plan.commands
                    .push("pkexec rm -rf /usr/local/lib/wraithcs2".into());
            }
        }
        InstallKind::Development | InstallKind::Unknown => {
            plan.note = Some("This copy was not installed from a release package; delete the build directory to remove it.".into());
        }
    }
    plan
}

/// Execute the plan. The caller exits the app afterwards.
pub fn execute(
    runner: &dyn CommandRunner,
    plan: &UninstallPlan,
    remove_data: bool,
) -> AppResult<()> {
    if !plan.supported {
        return Err(AppError::Unavailable(plan.note.clone().unwrap_or_else(
            || "uninstall is not supported for this build".into(),
        )));
    }
    match plan.install_kind {
        InstallKind::Deb => {
            let pkg = plan.package.as_deref().unwrap_or_default();
            pkexec_tool(runner, Tool::Dpkg, &[OsStr::new("-r"), OsStr::new(pkg)])?;
        }
        InstallKind::Rpm => {
            let pkg = plan.package.as_deref().unwrap_or_default();
            pkexec_tool(runner, Tool::Rpm, &[OsStr::new("-e"), OsStr::new(pkg)])?;
        }
        InstallKind::AppImage => {
            if plan.removes_local_helper {
                pkexec_tool(
                    runner,
                    Tool::Rm,
                    &[OsStr::new("-rf"), OsStr::new("/usr/local/lib/wraithcs2")],
                )?;
            }
            if let Some(p) = &plan.appimage_path {
                std::fs::remove_file(p).map_err(|e| {
                    AppError::Internal(format!("could not delete {}: {e}", p.display()))
                })?;
            }
        }
        _ => {}
    }
    if remove_data {
        for d in &plan.data_dirs {
            // Only ever the app's own wraithcs2 directories.
            if d.file_name().and_then(|n| n.to_str()) == Some("wraithcs2")
                || d.ends_with("config")
                || d.ends_with("data")
                || d.ends_with("cache")
            {
                let _ = std::fs::remove_dir_all(d);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraith_core::exec::MockRunner;

    #[test]
    fn dev_builds_are_not_uninstallable() {
        let tmp = std::env::temp_dir().join("wraith-uninstall-test");
        let plan = plan(&MockRunner::new(), &AppPaths::rooted(&tmp));
        assert!(!plan.supported);
        assert!(plan.note.is_some());
        assert!(execute(&MockRunner::new(), &plan, true).is_err());
    }
}
