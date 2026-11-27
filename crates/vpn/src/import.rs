//! Importing user-supplied configurations into the application's private
//! profile directory, and re-validating them inside the privileged helper.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::Serialize;
use wraith_core::validate::InterfaceName;

use crate::wgconf::{MAX_CONFIG_BYTES, WgConfigSummary, parse_wg_config};

/// Errors from VPN profile handling.
#[derive(Debug, thiserror::Error)]
pub enum VpnError {
    #[error("{0}")]
    Invalid(String),
    #[error("a profile file already exists at {0}; refusing to overwrite it")]
    AlreadyExists(PathBuf),
    #[error("i/o error on {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Core(#[from] wraith_core::CoreError),
}

fn io(path: &Path) -> impl FnOnce(std::io::Error) -> VpnError + '_ {
    move |source| VpnError::Io {
        path: path.to_path_buf(),
        source,
    }
}

/// Result of a successful import.
#[derive(Debug, Clone, Serialize)]
pub struct ImportedProfile {
    pub interface: InterfaceName,
    pub config_path: PathBuf,
    pub summary: WgConfigSummary,
}

/// Read at most [`MAX_CONFIG_BYTES`] (+1 to detect oversize) from a file.
fn read_limited(file: &mut fs::File, path: &Path) -> Result<String, VpnError> {
    let mut buf = Vec::new();
    file.take(MAX_CONFIG_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(io(path))?;
    if buf.len() > MAX_CONFIG_BYTES {
        return Err(VpnError::Invalid(format!(
            "configuration is larger than {MAX_CONFIG_BYTES} bytes"
        )));
    }
    String::from_utf8(buf).map_err(|_| VpnError::Invalid("configuration is not valid UTF-8".into()))
}

/// Copy a WireGuard configuration into `profile_dir/<interface>.conf` with
/// mode 0600. Never overwrites an existing file. The source is left untouched.
pub fn import_profile(
    source: &Path,
    profile_dir: &Path,
    interface: &InterfaceName,
) -> Result<ImportedProfile, VpnError> {
    let meta = fs::metadata(source).map_err(io(source))?;
    if !meta.is_file() {
        return Err(VpnError::Invalid(
            "the selected path is not a regular file".into(),
        ));
    }
    let mut file = fs::File::open(source).map_err(io(source))?;
    let text = read_limited(&mut file, source)?;
    let summary = parse_wg_config(&text);
    let errors = summary.privileged_use_errors();
    if !errors.is_empty() {
        return Err(VpnError::Invalid(errors.join("; ")));
    }

    fs::create_dir_all(profile_dir).map_err(io(profile_dir))?;
    fs::set_permissions(profile_dir, fs::Permissions::from_mode(0o700)).map_err(io(profile_dir))?;
    let dest = profile_dir.join(format!("{}.conf", interface.as_str()));
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true) // O_EXCL: never overwrite, never follow a planted symlink
        .mode(0o600)
        .open(&dest)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                VpnError::AlreadyExists(dest.clone())
            } else {
                VpnError::Io {
                    path: dest.clone(),
                    source: e,
                }
            }
        })?;
    out.write_all(text.as_bytes()).map_err(io(&dest))?;
    out.sync_all().map_err(io(&dest))?;
    Ok(ImportedProfile {
        interface: interface.clone(),
        config_path: dest,
        summary,
    })
}

/// Checks performed by the privileged helper before handing a profile to
/// `wg-quick`. Returns the validated file contents.
///
/// * absolute path whose file name is exactly `<interface>.conf`
/// * regular file, not a symlink, and the opened inode equals the checked one
/// * owned by `caller_uid` (or root) with no group/other permissions
/// * parent directory owned by `caller_uid` (or root) and not group/other writable
/// * parses, has no PreUp/PostUp/PreDown/PostDown hooks
pub fn read_validated_for_privileged_use(
    path: &Path,
    interface: &InterfaceName,
    caller_uid: u32,
) -> Result<(String, WgConfigSummary), VpnError> {
    let invalid = |m: &str| Err(VpnError::Invalid(m.to_owned()));
    if !path.is_absolute() {
        return invalid("configuration path must be absolute");
    }
    let expected = format!("{}.conf", interface.as_str());
    if path.file_name().and_then(|n| n.to_str()) != Some(expected.as_str()) {
        return invalid("configuration file name must match the interface name");
    }
    let owner_ok = |uid: u32| uid == caller_uid || uid == 0;

    let parent = path
        .parent()
        .ok_or_else(|| VpnError::Invalid("no parent directory".into()))?;
    let pmeta = fs::symlink_metadata(parent).map_err(io(parent))?;
    if !pmeta.is_dir() || !owner_ok(pmeta.uid()) || pmeta.mode() & 0o022 != 0 {
        return invalid("profile directory must be owned by you and not writable by others");
    }

    let lmeta = fs::symlink_metadata(path).map_err(io(path))?;
    if !lmeta.file_type().is_file() {
        return invalid("configuration must be a regular file (symlinks are refused)");
    }
    let mut file = fs::File::open(path).map_err(io(path))?;
    let fmeta = file.metadata().map_err(io(path))?;
    if fmeta.ino() != lmeta.ino() || fmeta.dev() != lmeta.dev() {
        return invalid("configuration file changed while being checked");
    }
    if !owner_ok(fmeta.uid()) {
        return invalid("configuration file must be owned by you");
    }
    if fmeta.mode() & 0o077 != 0 {
        return invalid("configuration file must not be accessible by group or others (chmod 600)");
    }
    let text = read_limited(&mut file, path)?;
    let summary = parse_wg_config(&text);
    let errors = summary.privileged_use_errors();
    if !errors.is_empty() {
        return Err(VpnError::Invalid(errors.join("; ")));
    }
    Ok((text, summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    const PRIV: &str = "yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=";
    const PUB: &str = "xTIBA5rboUvnH4htodjb6e697QjLERt1NAB4mZqp8Dg=";

    fn conf() -> String {
        format!(
            "[Interface]\nPrivateKey = {PRIV}\nAddress = 10.66.0.2/32\n[Peer]\nPublicKey = {PUB}\nEndpoint = 203.0.113.10:51820\nAllowedIPs = 0.0.0.0/0\n"
        )
    }

    fn uid_of(p: &Path) -> u32 {
        fs::metadata(p).map(|m| m.uid()).unwrap_or(u32::MAX)
    }

    fn iface(s: &str) -> InterfaceName {
        InterfaceName::parse(s)
            .unwrap_or_else(|_| InterfaceName::parse("wgx").unwrap_or_else(|_| unreachable!()))
    }

    #[test]
    fn import_creates_private_copy_and_never_overwrites() {
        let tmp = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        let src = tmp.path().join("provider.conf");
        fs::write(&src, conf()).ok();
        let dir = tmp.path().join("profiles");
        let imported = import_profile(&src, &dir, &iface("wraith-ru"));
        assert!(imported.is_ok(), "{imported:?}");
        let imported = imported.unwrap_or_else(|_| unreachable!());
        let mode = fs::metadata(&imported.config_path)
            .map(|m| m.mode() & 0o777)
            .unwrap_or(0);
        assert_eq!(mode, 0o600);
        assert!(matches!(
            import_profile(&src, &dir, &iface("wraith-ru")),
            Err(VpnError::AlreadyExists(_))
        ));
        // source untouched
        assert_eq!(fs::read_to_string(&src).unwrap_or_default(), conf());
    }

    #[test]
    fn import_refuses_hooks_and_garbage() {
        let tmp = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        let src = tmp.path().join("bad.conf");
        fs::write(&src, conf().replace("[Peer]", "PostUp = rm -rf /\n[Peer]")).ok();
        assert!(matches!(
            import_profile(&src, tmp.path(), &iface("wgbad")),
            Err(VpnError::Invalid(_))
        ));
        fs::write(&src, "{\"json\": true}").ok();
        assert!(import_profile(&src, tmp.path(), &iface("wgbad2")).is_err());
    }

    #[test]
    fn privileged_validation() {
        let tmp = tempfile::tempdir().unwrap_or_else(|_| unreachable!());
        let dir = tmp.path().join("profiles");
        let src = tmp.path().join("p.conf");
        fs::write(&src, conf()).ok();
        let imported =
            import_profile(&src, &dir, &iface("wraith-ru")).unwrap_or_else(|_| unreachable!());
        let uid = uid_of(&imported.config_path);

        assert!(
            read_validated_for_privileged_use(&imported.config_path, &iface("wraith-ru"), uid)
                .is_ok()
        );
        // wrong interface name
        assert!(
            read_validated_for_privileged_use(&imported.config_path, &iface("other"), uid).is_err()
        );
        // wrong owner
        assert!(
            read_validated_for_privileged_use(
                &imported.config_path,
                &iface("wraith-ru"),
                uid.wrapping_add(1)
            )
            .is_err()
                || uid == 0
        );
        // relative path
        assert!(
            read_validated_for_privileged_use(
                Path::new("wraith-ru.conf"),
                &iface("wraith-ru"),
                uid
            )
            .is_err()
        );
        // permissive mode
        fs::set_permissions(&imported.config_path, fs::Permissions::from_mode(0o644)).ok();
        assert!(
            read_validated_for_privileged_use(&imported.config_path, &iface("wraith-ru"), uid)
                .is_err()
        );
        fs::set_permissions(&imported.config_path, fs::Permissions::from_mode(0o600)).ok();
        // symlink is refused
        let link = dir.join("linked.conf");
        symlink(&imported.config_path, &link).ok();
        assert!(read_validated_for_privileged_use(&link, &iface("linked"), uid).is_err());
        // group-writable directory is refused
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o770)).ok();
        assert!(
            read_validated_for_privileged_use(&imported.config_path, &iface("wraith-ru"), uid)
                .is_err()
        );
    }
}
