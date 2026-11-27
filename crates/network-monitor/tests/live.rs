//! Live tests that contact real services. Ignored by default; run with
//! `cargo test -p wraith-network --test live -- --ignored`.
//! They send one HTTPS request to ipinfo.io (revealing your IP to it, exactly
//! like the app does) and ICMP pings to five Valve relays from the fixture.

use std::net::IpAddr;

use wraith_core::exec::SystemRunner;
use wraith_network::{ping, publicip, routes};

#[tokio::test]
#[ignore = "contacts ipinfo.io"]
async fn live_public_ip_lookup() {
    let client = publicip::http_client().unwrap_or_else(|e| panic!("{e}"));
    let info = publicip::fetch_public_ip(
        &client,
        "https://ipinfo.io/json",
        publicip::ProviderSchema::Ipinfo,
        "ipinfo.io",
    )
    .await
    .unwrap_or_else(|e| panic!("{e}"));
    println!(
        "public IP country (estimate): {:?}, ISP: {:?}",
        info.country_code, info.isp
    );
    assert!(info.country_code.is_some());
}

#[test]
#[ignore = "pings real Valve relays"]
fn live_relay_ping() {
    // First relay of each POP as published in the 2026-11-27 SDR fixture.
    for (pop, ip) in [
        ("ams", "155.133.248.36"),
        ("sgp", "103.10.124.116"),
        ("hkg", "103.28.54.163"),
        ("sto", "162.254.198.41"),
        ("waw", "155.133.230.100"),
    ] {
        let ip: IpAddr = ip.parse().unwrap_or_else(|_| unreachable!());
        let dev = routes::route_get(&SystemRunner, ip)
            .ok()
            .and_then(|r| r.device);
        match ping::run_ping(&SystemRunner, ip, 4, 200) {
            Ok(r) => println!(
                "{pop} {ip} via {dev:?}: avg {:?} ms, jitter {:?}, loss {}%",
                r.stats.avg_ms, r.stats.jitter_ms, r.stats.packet_loss_pct
            ),
            Err(e) => println!("{pop} {ip}: {e}"),
        }
    }
}
