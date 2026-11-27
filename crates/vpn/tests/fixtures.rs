//! VPN adapter integration tests against fixture configurations.

use std::path::Path;

use wraith_core::validate::InterfaceName;
use wraith_vpn::{VpnError, import_profile, parse_wg_config, read_validated_for_privileged_use};

const PRIV: &str = "yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=";
const PSK: &str = "HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=";

fn fixture(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/wireguard")
        .join(name)
}

fn iface(s: &str) -> InterfaceName {
    InterfaceName::parse(s).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn full_tunnel_fixture() {
    let text = std::fs::read_to_string(fixture("full-tunnel-ru.conf")).unwrap_or_default();
    let s = parse_wg_config(&text);
    assert!(s.is_valid(), "{:?}", s.errors);
    assert!(s.full_tunnel_v4 && s.full_tunnel_v6 && s.changes_dns());
    assert_eq!(s.primary_endpoint(), Some("203.0.113.77:51820"));
    let json = serde_json::to_string(&s).unwrap_or_default();
    assert!(
        !json.contains(PRIV) && !json.contains(PSK),
        "secrets leaked into summary"
    );
}

#[test]
fn split_tunnel_fixture() {
    let text = std::fs::read_to_string(fixture("split-tunnel.conf")).unwrap_or_default();
    let s = parse_wg_config(&text);
    assert!(s.is_valid());
    assert!(!s.changes_default_route());
    assert_eq!(s.peers[0].endpoint_host.as_deref(), Some("vpn.example.net"));
}

#[test]
fn hooks_and_malformed_are_refused_on_import() {
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let r = import_profile(&fixture("with-hooks.conf"), dir.path(), &iface("wghook"));
    assert!(
        matches!(r, Err(VpnError::Invalid(ref m)) if m.contains("PostUp")),
        "{r:?}"
    );
    let r = import_profile(&fixture("malformed.conf"), dir.path(), &iface("wgbad"));
    assert!(matches!(r, Err(VpnError::Invalid(_))));
    assert_eq!(
        std::fs::read_dir(dir.path())
            .map(|d| d.count())
            .unwrap_or(99),
        0,
        "nothing written on refusal"
    );
}

#[test]
fn imported_fixture_passes_helper_validation() {
    use std::os::unix::fs::MetadataExt;
    let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
    let profiles = dir.path().join("wireguard");
    let imported = import_profile(
        &fixture("full-tunnel-ru.conf"),
        &profiles,
        &iface("wraith-ru"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let uid = std::fs::metadata(&imported.config_path)
        .map(|m| m.uid())
        .unwrap_or(0);
    let (text, summary) =
        read_validated_for_privileged_use(&imported.config_path, &iface("wraith-ru"), uid)
            .unwrap_or_else(|e| panic!("{e}"));
    assert!(text.contains("[Peer]"));
    assert!(summary.full_tunnel_v4);
}
