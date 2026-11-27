//! Real nftables validation inside an unprivileged user + network namespace.
//!
//! These tests never touch the host firewall: `unshare --net` creates an empty,
//! private network namespace. They are skipped automatically when `unshare`
//! or `nft` are missing or user namespaces are disabled.

use std::net::IpAddr;

use wraith_core::exec::{CommandRunner, CommandSpec, SystemRunner, Tool};
use wraith_firewall::{
    FirewallPlan, NamespacedNftChecker, parse_app_table, render_plan, render_removal, validate_plan,
};

fn userns_available() -> bool {
    let spec = CommandSpec::new(Tool::Unshare).args([
        "--user",
        "--map-root-user",
        "--net",
        "--",
        "/usr/bin/true",
    ]);
    Tool::Nft.resolve().is_some()
        && SystemRunner
            .run(&spec)
            .map(|o| o.success())
            .unwrap_or(false)
}

fn ip(s: &str) -> IpAddr {
    s.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
}

#[test]
fn rendered_scripts_pass_nft_check() {
    if !userns_available() {
        eprintln!("skipping: user namespaces or nft unavailable");
        return;
    }
    let checker = NamespacedNftChecker::new(SystemRunner);
    let plan = FirewallPlan {
        observe: vec![ip("155.133.248.36"), ip("2a01:4f9::1")],
        block: vec![ip("162.254.199.170"), ip("2a01:4f9::2")],
    };
    let script = render_plan(&validate_plan(&plan, &[]).unwrap_or_default());
    assert!(
        checker.check(&script).is_ok(),
        "{:?}\n{script}",
        checker.check(&script)
    );
    assert!(checker.check(&render_removal()).is_ok());
    assert!(
        checker
            .check("table inet wraithcs2 { chain c { this is not valid } }")
            .is_err()
    );
}

#[test]
fn apply_and_reparse_in_namespace() {
    if !userns_available() {
        eprintln!("skipping: user namespaces or nft unavailable");
        return;
    }
    let plan = FirewallPlan {
        observe: vec![ip("155.133.248.36")],
        block: vec![ip("162.254.199.170")],
    };
    let script = render_plan(&validate_plan(&plan, &[]).unwrap_or_default());
    // Load the script and list it back inside the same throw-away namespace,
    // also proving that a pre-existing foreign table survives untouched.
    let nft = Tool::Nft
        .resolve()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let full = format!(
        "table inet userfilter {{\n\tchain c {{\n\t\ttype filter hook input priority 0; policy accept;\n\t}}\n}}\n{script}"
    );
    let sh = format!(
        "{nft} -f /dev/stdin && {nft} -j list table inet wraithcs2 && {nft} -j list tables"
    );
    // `unshare` executes /bin/sh -c with a fixed script; only our own test data flows in.
    let spec = CommandSpec::new(Tool::Unshare)
        .args(["--user", "--map-root-user", "--net", "--", "/bin/sh", "-c"])
        .arg(sh)
        .stdin(full.into_bytes());
    let out = SystemRunner.run(&spec).unwrap_or_default();
    assert!(out.success(), "{}", out.stderr);
    let mut parts = out.stdout.lines();
    let table_json = parts.next().unwrap_or_default();
    let tables_json = parts.next().unwrap_or_default();
    let state = parse_app_table(table_json).unwrap_or_default();
    assert!(state.present);
    assert_eq!(state.to_plan(), plan);
    assert_eq!(state.observe[0].packets, Some(0));
    assert_eq!(state.rules.len(), 2);
    let tables = wraith_firewall::parse_table_list(tables_json).unwrap_or_default();
    assert!(tables.contains(&("inet".into(), "userfilter".into())));
}
