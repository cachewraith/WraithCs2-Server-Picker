//! `wraithcs2-helper` — the only part of WraithCs2-Server-Picker that runs as root.
//!
//! It is started by the desktop app through `pkexec`, reads one JSON request
//! from stdin, performs exactly that action and prints one JSON response.
//!
//! Design rules:
//! * A closed set of actions ([`PrivilegedAction`]); no command strings and no
//!   nftables scripts are accepted from the caller.
//! * Every field is validated again here; the caller is not trusted.
//! * The firewall is only touched through `FirewallManager`, which can only
//!   ever modify `table inet wraithcs2`.
//! * WireGuard: only profiles that pass `read_validated_for_privileged_use`
//!   are started, and only interfaces this helper started can be stopped.
//! * All output is passed through WireGuard secret redaction.

use std::io::{Read, Write};
use std::net::IpAddr;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use serde_json::{Value, json};
use wraith_core::exec::{CommandRunner, CommandSpec, SystemRunner, Tool};
use wraith_core::privileged::{
    FirewallInspection, PROTOCOL_VERSION, PrivilegedAction, PrivilegedRequest, PrivilegedResponse,
};
use wraith_core::redact::redact_wireguard_secrets;
use wraith_core::validate::{InterfaceName, parse_ip};
use wraith_firewall::{FirewallBackend, FirewallManager, NftBackend};
use wraith_vpn::{WgShowOutputs, parse_wg_show, read_validated_for_privileged_use};

/// Root-owned runtime directory holding copies of active profiles.
const RUNTIME_DIR: &str = "/run/wraithcs2";
const MAX_REQUEST_BYTES: u64 = 1024 * 1024;

fn main() -> ExitCode {
    // Unprivileged version query used by the app to detect outdated helpers.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!(
            "wraithcs2-helper {} protocol {PROTOCOL_VERSION}",
            env!("CARGO_PKG_VERSION")
        );
        return ExitCode::SUCCESS;
    }
    let response = match run() {
        Ok((message, data)) => PrivilegedResponse {
            ok: true,
            message,
            data,
        },
        Err(message) => PrivilegedResponse {
            ok: false,
            message: redact_wireguard_secrets(&message),
            data: Value::Null,
        },
    };
    let ok = response.ok;
    let text = serde_json::to_string(&response)
        .unwrap_or_else(|_| r#"{"ok":false,"message":"serialization failed","data":null}"#.into());
    let mut stdout = std::io::stdout();
    let _ = writeln!(stdout, "{text}");
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run() -> Result<(String, Value), String> {
    if std::env::args().nth(1).as_deref() != Some("--stdin-json") {
        return Err("usage: wraithcs2-helper --stdin-json  (one JSON request on stdin)".into());
    }
    if effective_uid() != Some(0) {
        return Err("the helper must run as root (it is started through pkexec)".into());
    }
    let caller_uid =
        caller_uid().ok_or("could not determine the invoking user (PKEXEC_UID / SUDO_UID)")?;

    let mut raw = String::new();
    std::io::stdin()
        .take(MAX_REQUEST_BYTES)
        .read_to_string(&mut raw)
        .map_err(|e| format!("reading request: {e}"))?;
    let request: PrivilegedRequest =
        serde_json::from_str(&raw).map_err(|e| format!("invalid request: {e}"))?;
    if request.version != PROTOCOL_VERSION {
        return Err(format!(
            "protocol version mismatch: helper {PROTOCOL_VERSION}, request {}",
            request.version
        ));
    }

    let runner = SystemRunner;
    match request.action {
        PrivilegedAction::FirewallInspect => firewall_inspect(runner),
        PrivilegedAction::FirewallApply { plan } => {
            let mgr = FirewallManager::new(NftBackend::new(runner));
            let outcome = mgr
                .apply(&plan, &protected_addresses())
                .map_err(|e| e.to_string())?;
            Ok(("application table updated".into(), json!(outcome)))
        }
        PrivilegedAction::FirewallRemove => {
            let mgr = FirewallManager::new(NftBackend::new(runner));
            let outcome = mgr.remove().map_err(|e| e.to_string())?;
            Ok(("application table removed".into(), json!(outcome)))
        }
        PrivilegedAction::WgUp {
            config_path,
            interface,
        } => wg_up(runner, &config_path, &interface, caller_uid),
        PrivilegedAction::WgDown { interface } => wg_down(runner, &interface),
        PrivilegedAction::WgStatus { interface } => wg_status(runner, &interface),
    }
}

fn firewall_inspect(runner: SystemRunner) -> Result<(String, Value), String> {
    let backend = NftBackend::new(runner);
    let tables = backend.list_tables().map_err(|e| e.to_string())?;
    let app_table_json = backend.dump_app_table().map_err(|e| e.to_string())?;
    Ok((
        "ruleset inspected (read-only)".into(),
        json!(FirewallInspection {
            tables,
            app_table_json
        }),
    ))
}

fn runtime_copy(interface: &InterfaceName) -> PathBuf {
    Path::new(RUNTIME_DIR).join(format!("{}.conf", interface.as_str()))
}

fn wg_up(
    runner: SystemRunner,
    path: &Path,
    interface: &InterfaceName,
    caller_uid: u32,
) -> Result<(String, Value), String> {
    if Path::new("/sys/class/net")
        .join(interface.as_str())
        .exists()
    {
        return Err(format!(
            "interface {interface} already exists; refusing to modify an interface the app did not create"
        ));
    }
    let (text, summary) = read_validated_for_privileged_use(path, interface, caller_uid)
        .map_err(|e| e.to_string())?;

    // Work on a root-owned private copy so the user file cannot change underneath us.
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(RUNTIME_DIR)
        .map_err(|e| format!("creating {RUNTIME_DIR}: {e}"))?;
    let copy = runtime_copy(interface);
    let _ = std::fs::remove_file(&copy);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&copy)
        .map_err(|e| format!("writing runtime copy: {e}"))?;
    f.write_all(text.as_bytes())
        .map_err(|e| format!("writing runtime copy: {e}"))?;
    drop(f);

    let spec = CommandSpec::new(Tool::WgQuick)
        .arg("up")
        .arg(copy.as_os_str())
        .timeout(Duration::from_secs(60));
    let out = runner.run(&spec).map_err(|e| e.to_string())?;
    let log = redact_wireguard_secrets(&format!("{}{}", out.stdout, out.stderr));
    if !out.success() {
        let _ = std::fs::remove_file(&copy);
        return Err(format!("wg-quick up failed:\n{log}"));
    }
    Ok((
        format!("{interface} is up"),
        json!({ "log": log, "summary": summary }),
    ))
}

fn wg_down(runner: SystemRunner, interface: &InterfaceName) -> Result<(String, Value), String> {
    let copy = runtime_copy(interface);
    if !copy.is_file() {
        return Err(format!(
            "{interface} was not started by WraithCs2-Server-Picker; refusing to stop it"
        ));
    }
    let spec = CommandSpec::new(Tool::WgQuick)
        .arg("down")
        .arg(copy.as_os_str())
        .timeout(Duration::from_secs(60));
    let out = runner.run(&spec).map_err(|e| e.to_string())?;
    let log = redact_wireguard_secrets(&format!("{}{}", out.stdout, out.stderr));
    if !out.success() {
        return Err(format!("wg-quick down failed:\n{log}"));
    }
    let _ = std::fs::remove_file(&copy);
    Ok((format!("{interface} is down"), json!({ "log": log })))
}

fn wg_status(runner: SystemRunner, interface: &InterfaceName) -> Result<(String, Value), String> {
    if !Path::new("/sys/class/net")
        .join(interface.as_str())
        .exists()
    {
        return Err(format!("interface {interface} does not exist"));
    }
    let field = |name: &str| -> Result<String, String> {
        let spec = CommandSpec::new(Tool::Wg)
            .args(["show", interface.as_str(), name])
            .timeout(Duration::from_secs(10));
        let out = runner.run(&spec).map_err(|e| e.to_string())?;
        if out.success() {
            Ok(out.stdout)
        } else {
            Err(redact_wireguard_secrets(out.stderr.trim()))
        }
    };
    let (pk, lp, ep, hs, tr) = (
        field("public-key")?,
        field("listen-port")?,
        field("endpoints")?,
        field("latest-handshakes")?,
        field("transfer")?,
    );
    let status = parse_wg_show(
        interface.as_str(),
        &WgShowOutputs {
            public_key: &pk,
            listen_port: &lp,
            endpoints: &ep,
            latest_handshakes: &hs,
            transfer: &tr,
        },
    );
    Ok(("status read".into(), json!(status)))
}

/// DNS servers from /etc/resolv.conf must never be blocked.
fn protected_addresses() -> Vec<IpAddr> {
    std::fs::read_to_string("/etc/resolv.conf")
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().strip_prefix("nameserver"))
        .filter_map(|v| parse_ip(v.trim()).ok())
        .collect()
}

fn effective_uid() -> Option<u32> {
    // "Uid:\treal\teffective\tsaved\tfs"
    std::fs::read_to_string("/proc/self/status")
        .ok()?
        .lines()
        .find_map(|l| l.strip_prefix("Uid:"))
        .and_then(|v| v.split_whitespace().nth(1)?.parse().ok())
}

fn caller_uid() -> Option<u32> {
    ["PKEXEC_UID", "SUDO_UID"]
        .iter()
        .find_map(|k| std::env::var(k).ok()?.parse().ok())
}
