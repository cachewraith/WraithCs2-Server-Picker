//! End-to-end test of the real helper binary inside a throw-away unprivileged
//! user + network namespace. Inside the namespace the helper runs as (mapped)
//! root with CAP_NET_ADMIN over an empty, private nftables ruleset, so this
//! exercises the true privileged code path without touching the host.

use std::io::Write;
use std::process::{Command, Stdio};

fn userns_ok() -> bool {
    Command::new("/usr/bin/unshare")
        .args(["--user", "--map-root-user", "--net", "--", "/usr/bin/true"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
        && std::path::Path::new("/usr/bin/nft").exists()
}

/// Run a sequence of requests in ONE namespace; returns one JSON response per line.
fn run_in_namespace(requests: &[&str]) -> Vec<serde_json::Value> {
    let helper = env!("CARGO_BIN_EXE_wraithcs2-helper");
    // A foreign table that must survive every operation.
    let mut script = String::from(
        "printf 'table inet userfw {\\n\\tchain c {\\n\\t\\ttype filter hook input priority 0; policy accept;\\n\\t}\\n}\\n' | /usr/bin/nft -f - || exit 99\n",
    );
    for (i, _) in requests.iter().enumerate() {
        script.push_str(&format!(
            "printf '%s' \"$REQ{i}\" | SUDO_UID=1000 \"$HELPER\" --stdin-json\n"
        ));
    }
    script.push_str("/usr/bin/nft list tables\n");
    let mut cmd = Command::new("/usr/bin/unshare");
    cmd.args([
        "--user",
        "--map-root-user",
        "--net",
        "--",
        "/bin/sh",
        "-c",
        &script,
    ])
    .env_clear()
    .env("PATH", "/usr/bin:/usr/sbin")
    .env("HELPER", helper)
    .stdout(Stdio::piped())
    .stdin(Stdio::null());
    for (i, r) in requests.iter().enumerate() {
        cmd.env(format!("REQ{i}"), r);
    }
    let out = cmd.output().unwrap_or_else(|e| panic!("{e}"));
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        text.contains("table inet userfw"),
        "foreign table was removed!\n{text}"
    );
    text.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

#[test]
fn firewall_lifecycle_through_real_helper() {
    if !userns_ok() {
        eprintln!("skipping: user namespaces or nft unavailable");
        return;
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_wraithcs2-helper"))
        .arg("--stdin-json")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    if let Some(mut s) = child.stdin.take() {
        let _ = s.write_all(br#"{"version":1,"action":"firewall_inspect"}"#);
    }
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("must run as root"),
        "helper must refuse to run unprivileged"
    );

    let responses = run_in_namespace(&[
        r#"{"version":1,"action":"firewall_inspect"}"#,
        r#"{"version":1,"action":"firewall_apply","plan":{"observe":["155.133.248.36"],"block":["162.254.199.170"]}}"#,
        r#"{"version":1,"action":"firewall_inspect"}"#,
        r#"{"version":1,"action":"firewall_apply","plan":{"observe":[],"block":["192.168.1.1"]}}"#,
        r#"{"version":1,"action":"firewall_apply","plan":{"observe":["155.133.248.36"],"block":[]}}"#,
        r#"{"version":1,"action":"firewall_remove"}"#,
        r#"{"version":1,"action":"firewall_inspect"}"#,
        r#"{"version":2,"action":"firewall_remove"}"#,
        r#"{"version":1,"action":"wg_down","interface":"wg0"}"#,
    ]);
    assert_eq!(responses.len(), 9, "{responses:#?}");
    let ok = |i: usize| responses[i]["ok"].as_bool().unwrap_or(false);

    assert!(
        ok(0) && responses[0]["data"]["app_table_json"].is_null(),
        "initially no app table"
    );
    assert!(ok(1), "{}", responses[1]);
    assert!(responses[1]["data"]["previous"].is_null());
    assert!(
        ok(2)
            && responses[2]["data"]["app_table_json"]
                .as_str()
                .is_some_and(|s| s.contains("162.254.199.170"))
    );
    assert!(!ok(3), "private address must be refused");
    assert!(ok(4), "{}", responses[4]);
    assert!(
        responses[4]["data"]["previous"]["block"][0] == "162.254.199.170",
        "previous state returned for rollback"
    );
    assert!(ok(5));
    assert!(
        ok(6) && responses[6]["data"]["app_table_json"].is_null(),
        "table removed"
    );
    assert!(!ok(7), "protocol version mismatch refused");
    assert!(
        !ok(8)
            && responses[8]["message"]
                .as_str()
                .is_some_and(|m| m.contains("not started by WraithCs2")),
        "foreign interfaces are never stopped"
    );
}
