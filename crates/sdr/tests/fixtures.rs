//! SDR parsing against a real response captured from Valve's endpoint on
//! 2026-11-27, plus synthetic schema-change and malformed variants.

use std::io::{Read, Write};
use std::net::TcpListener;

use serde_json::{Value, json};
use wraith_sdr::{
    SdrError, diff_configs, fetch_sdr_config, load_cache, parse_sdr_config, save_cache,
};

const REAL: &str = include_str!("../../../tests/fixtures/sdr/getsdrconfig_730_2026-11-27.json");

fn real_value() -> Value {
    serde_json::from_str(REAL).unwrap_or(Value::Null)
}

#[test]
fn parses_real_response() {
    let cfg = parse_sdr_config(REAL).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(cfg.revision, Some(1794268433));
    assert_eq!(cfg.success, Some(true));
    assert_eq!(cfg.pops.len(), 53);
    assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
    assert!(cfg.unknown_top_level.is_empty());
    let sto = cfg.pop("sto").unwrap_or_else(|| panic!("sto missing"));
    assert_eq!(sto.location.country_code.as_deref(), Some("SE"));
    assert_eq!(sto.relays.len(), 11);
    assert_eq!(
        cfg.pop("bom").map(|p| p.code.as_str()),
        Some("bom2"),
        "alias lookup"
    );
    assert!(cfg.relay_count() > 200);
    assert!(cfg.typical_pings.len() > 100);
    // Every POP description in the real data maps to a country.
    for p in &cfg.pops {
        assert!(
            p.location.country_code.is_some(),
            "unmapped POP {} {:?}",
            p.code,
            p.description
        );
    }
    // Honest fact about this snapshot: Valve lists no POP in Russia.
    assert_eq!(cfg.pops_in_country("RU").count(), 0);
    // Nearest POP to Moscow is in the Nordics/Baltics region.
    let nearest = cfg.nearest_pops(55.7558, 37.6173);
    assert!(
        ["hel", "sto", "sto2", "dsto", "waw"].contains(&nearest[0].0.code.as_str()),
        "{}",
        nearest[0].0.code
    );
    // Relay index maps addresses back to POPs.
    let idx = cfg.relay_index();
    assert_eq!(
        idx.get(&"155.133.248.36".parse().unwrap_or_else(|_| unreachable!()))
            .copied(),
        Some("ams")
    );
}

#[test]
fn missing_optional_fields() {
    let doc = json!({"pops": {"xyz": {}, "abc": {"desc": "Singapore"}}});
    let cfg = parse_sdr_config(&doc.to_string()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(cfg.revision, None);
    assert_eq!(cfg.pops.len(), 2);
    assert!(cfg.pops.iter().all(|p| p.relays.is_empty()));
    assert_eq!(
        cfg.pop("abc")
            .and_then(|p| p.location.country_code.clone())
            .as_deref(),
        Some("SG")
    );
}

#[test]
fn malformed_documents() {
    for bad in [
        "",
        "not json",
        "[]",
        "null",
        r#"{"revision": 1}"#,
        r#"{"pops": []}"#,
        r#"{"pops": "x"}"#,
    ] {
        assert!(
            matches!(parse_sdr_config(bad), Err(SdrError::Malformed(_))),
            "{bad:?}"
        );
    }
}

#[test]
fn schema_changes_are_tolerated_and_reported() {
    let mut v = real_value();
    v["new_top_level_field"] = json!({"anything": true});
    v["revision"] = json!("1794268434");
    v["pops"]["ams"]["new_pop_field"] = json!(1);
    v["pops"]["ams"]["relays"][0] = json!({"ipv4": "10.0.0.1", "port_range": [1, 2]}); // private -> skipped
    v["pops"]["ams"]["relays"][1] = json!({"ipv4": "1.2.3.4; rm -rf /"}); // injection -> skipped
    v["pops"]["ams"]["relays"][2] = json!({"ipv6": "2a01:4f8::1", "port_range": [27015, 27060]});
    v["pops"]["atl"]["relays"] = json!("not-an-array");
    v["pops"]["BAD CODE"] = json!({});
    v["pops"]["dfw"] = json!(42);
    let cfg = parse_sdr_config(&v.to_string()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(cfg.revision, Some(1794268434));
    assert_eq!(
        cfg.unknown_top_level,
        vec!["new_top_level_field".to_string()]
    );
    let ams = cfg.pop("ams").unwrap_or_else(|| unreachable!());
    assert_eq!(ams.unknown_fields, vec!["new_pop_field".to_string()]);
    assert_eq!(
        ams.relays.len(),
        2,
        "private and malformed relays dropped, ipv6 accepted"
    );
    assert!(ams.relays.iter().any(|r| r.address.is_ipv6()));
    assert!(cfg.pop("dfw").is_none());
    assert!(cfg.warnings.len() >= 4, "{:?}", cfg.warnings);
}

#[test]
fn diff_detects_changes() {
    let old = parse_sdr_config(REAL).unwrap_or_else(|e| panic!("{e}"));
    let mut v = real_value();
    v["revision"] = json!(1794268999u64);
    v["pops"].as_object_mut().map(|p| p.remove("gum"));
    v["pops"]["zzz"] = json!({"desc": "Somewhere (Finland)"});
    v["pops"]["sgp"]["relays"] = json!([{"ipv4": "103.28.54.1", "port_range": [27015, 27060]}]);
    let new = parse_sdr_config(&v.to_string()).unwrap_or_else(|e| panic!("{e}"));
    let d = diff_configs(&old, &new);
    assert!(d.has_changes());
    assert_eq!(d.added_pops, vec!["zzz".to_string()]);
    assert_eq!(d.removed_pops, vec!["gum".to_string()]);
    assert_eq!(d.changed_pops, vec!["sgp".to_string()]);
    assert!(!diff_configs(&old, &old).has_changes());
}

/// Serve exactly one canned HTTP response on a random local port.
fn serve_once(status: &str, body: String) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
    let addr = listener.local_addr().unwrap_or_else(|e| panic!("{e}"));
    let status = status.to_owned();
    std::thread::spawn(move || {
        if let Ok((mut s, _)) = listener.accept() {
            let mut buf = [0u8; 2048];
            let _ = s.read(&mut buf);
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes());
        }
    });
    format!("http://{addr}/ISteamApps/GetSDRConfig/v1/?appid=730")
}

#[tokio::test]
async fn retrieval_from_fixture_server_and_cache() {
    let client = reqwest::Client::new();
    let url = serve_once("200 OK", REAL.to_owned());
    let (snap, cfg) = fetch_sdr_config(&client, &url)
        .await
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(cfg.pops.len(), 53);
    assert_eq!(snap.sha256.len(), 64);

    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let path = dir.path().join("sdr.json");
    assert!(load_cache(&path).map(|c| c.is_none()).unwrap_or(false));
    assert!(save_cache(&path, &snap).is_ok());
    let (cached, cached_cfg) = load_cache(&path)
        .ok()
        .flatten()
        .unwrap_or_else(|| panic!("cache missing"));
    assert_eq!(cached.sha256, snap.sha256);
    assert_eq!(cached_cfg.pops.len(), 53);

    std::fs::write(&path, "{corrupt").ok();
    assert!(load_cache(&path).is_err());
}

#[tokio::test]
async fn unavailable_and_malformed_endpoints_fail_gracefully() {
    let client = reqwest::Client::new();
    let url = serve_once("503 Service Unavailable", "{}".into());
    assert!(matches!(
        fetch_sdr_config(&client, &url).await,
        Err(SdrError::Unavailable(_))
    ));
    let url = serve_once("200 OK", "<html>maintenance</html>".into());
    assert!(matches!(
        fetch_sdr_config(&client, &url).await,
        Err(SdrError::Malformed(_))
    ));
    let url = serve_once("200 OK", r#"{"success": false, "pops": {}}"#.into());
    assert!(matches!(
        fetch_sdr_config(&client, &url).await,
        Err(SdrError::Unavailable(_))
    ));
    // Nothing listening.
    assert!(matches!(
        fetch_sdr_config(&client, "http://127.0.0.1:9/").await,
        Err(SdrError::Unavailable(_))
    ));
}
