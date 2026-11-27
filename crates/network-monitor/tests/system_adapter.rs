//! Network adapter integration tests against the real system. All of them are
//! read-only (no route, DNS or firewall changes) and use loopback or the
//! kernel's routing decision only. Skipped when a tool is missing.

use std::net::IpAddr;

use wraith_core::exec::{CommandRunner, SystemRunner, Tool};
use wraith_network::{interfaces, ping, processes, routes};

#[test]
fn lists_interfaces_including_loopback() {
    if !SystemRunner.has_tool(Tool::Ip) {
        return;
    }
    let ifs = interfaces::list_interfaces(&SystemRunner).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        ifs.iter()
            .any(|i| i.kind == interfaces::InterfaceKind::Loopback)
    );
}

#[test]
fn route_lookup_for_loopback() {
    if !SystemRunner.has_tool(Tool::Ip) {
        return;
    }
    let r = routes::route_get(&SystemRunner, IpAddr::from([127, 0, 0, 1]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(r.device.as_deref(), Some("lo"));
    assert!(
        routes::rules(&SystemRunner)
            .map(|r| !r.is_empty())
            .unwrap_or(true)
    );
}

#[test]
fn ping_loopback_measures_latency() {
    if !SystemRunner.has_tool(Tool::Ping) {
        return;
    }
    let r = ping::run_ping(&SystemRunner, IpAddr::from([127, 0, 0, 1]), 3, 200)
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(r.stats.sent, 3);
    assert_eq!(r.stats.received, 3);
    assert!(r.stats.avg_ms.is_some_and(|v| v < 10.0));
    assert!(r.stats.jitter_ms.is_some());
}

#[test]
fn proc_scan_does_not_fail() {
    let p = processes::scan(std::path::Path::new("/proc"));
    // Our own test process is never `steam` or `cs2`.
    assert!(!p.cs2_pids.contains(&std::process::id()));
}
