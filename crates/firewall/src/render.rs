//! Deterministic rendering of a validated plan into an nftables script.
//!
//! The script always has the shape
//!
//! ```text
//! table inet wraithcs2          # create if missing (no-op otherwise)
//! delete table inet wraithcs2   # drop *only our* table
//! table inet wraithcs2 { ... }  # recreate with the desired content
//! ```
//!
//! and is loaded with a single `nft -f`, which nftables applies as one atomic
//! transaction. Nothing outside `inet wraithcs2` is referenced.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::net::IpAddr;

use crate::validate::ValidatedPlan;
use crate::{TABLE_FAMILY, TABLE_NAME};

/// Script that replaces the application table with the plan's content. An
/// empty plan renders to [`render_removal`].
pub fn render_plan(plan: &ValidatedPlan) -> String {
    if plan.is_empty() {
        return render_removal();
    }
    let mut s = header();
    let _ = writeln!(s, "table {TABLE_FAMILY} {TABLE_NAME}");
    let _ = writeln!(s, "delete table {TABLE_FAMILY} {TABLE_NAME}");
    let _ = writeln!(s, "table {TABLE_FAMILY} {TABLE_NAME} {{");
    let _ = writeln!(
        s,
        "\tcomment \"Managed by WraithCs2-Server-Picker. Safe to delete: nft delete table inet wraithcs2\""
    );
    set(&mut s, "relay_block_v4", "ipv4_addr", &plan.block_v4, false);
    set(&mut s, "relay_block_v6", "ipv6_addr", &plan.block_v6, false);
    set(
        &mut s,
        "relay_observe_v4",
        "ipv4_addr",
        &plan.observe_v4,
        true,
    );
    set(
        &mut s,
        "relay_observe_v6",
        "ipv6_addr",
        &plan.observe_v6,
        true,
    );
    let _ = writeln!(s, "\tchain output {{");
    let _ = writeln!(
        s,
        "\t\ttype filter hook output priority filter; policy accept;"
    );
    if !plan.block_v4.is_empty() {
        let _ = writeln!(
            s,
            "\t\tip daddr @relay_block_v4 meta l4proto udp counter drop comment \"wraithcs2 region filter\""
        );
    }
    if !plan.block_v6.is_empty() {
        let _ = writeln!(
            s,
            "\t\tip6 daddr @relay_block_v6 meta l4proto udp counter drop comment \"wraithcs2 region filter\""
        );
    }
    if !plan.observe_v4.is_empty() {
        let _ = writeln!(
            s,
            "\t\tip daddr @relay_observe_v4 counter comment \"wraithcs2 relay observation\""
        );
    }
    if !plan.observe_v6.is_empty() {
        let _ = writeln!(
            s,
            "\t\tip6 daddr @relay_observe_v6 counter comment \"wraithcs2 relay observation\""
        );
    }
    let _ = writeln!(s, "\t}}");
    let _ = writeln!(s, "}}");
    s
}

/// Script that removes the application table (and nothing else). Creating it
/// first makes the deletion succeed even when it does not exist.
pub fn render_removal() -> String {
    let mut s = header();
    let _ = writeln!(s, "table {TABLE_FAMILY} {TABLE_NAME}");
    let _ = writeln!(s, "delete table {TABLE_FAMILY} {TABLE_NAME}");
    s
}

fn header() -> String {
    String::from("# WraithCs2-Server-Picker: application-owned table only. Applied atomically.\n")
}

fn set(s: &mut String, name: &str, ty: &str, elems: &BTreeSet<IpAddr>, counters: bool) {
    if elems.is_empty() {
        return;
    }
    let _ = writeln!(s, "\tset {name} {{");
    let _ = writeln!(s, "\t\ttype {ty}");
    if counters {
        let _ = writeln!(s, "\t\tcounter");
    }
    let joined = elems
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let _ = writeln!(s, "\t\telements = {{ {joined} }}");
    let _ = writeln!(s, "\t}}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::validate_plan;
    use wraith_core::privileged::FirewallPlan;

    fn plan(observe: &[&str], block: &[&str]) -> ValidatedPlan {
        let p = FirewallPlan {
            observe: observe.iter().filter_map(|s| s.parse().ok()).collect(),
            block: block.iter().filter_map(|s| s.parse().ok()).collect(),
        };
        validate_plan(&p, &[]).ok().unwrap_or_default()
    }

    #[test]
    fn only_references_own_table() {
        let script = render_plan(&plan(
            &["155.133.248.36"],
            &["162.254.199.170", "2a01:4f9::1"],
        ));
        for line in script
            .lines()
            .filter(|l| l.starts_with("table") || l.starts_with("delete"))
        {
            assert!(
                line.contains("inet wraithcs2"),
                "foreign table reference: {line}"
            );
        }
        assert!(!script.contains("flush ruleset"));
        assert!(!script.to_lowercase().contains("flush"));
        assert!(script.contains("elements = { 162.254.199.170 }"));
        assert!(script.contains("ip6 daddr @relay_block_v6 meta l4proto udp counter drop"));
        assert!(script.contains("policy accept"));
    }

    #[test]
    fn empty_plan_is_removal() {
        assert_eq!(render_plan(&ValidatedPlan::default()), render_removal());
        assert!(render_removal().contains("delete table inet wraithcs2"));
    }

    #[test]
    fn deterministic() {
        let a = render_plan(&plan(&["155.133.248.37", "155.133.248.36"], &[]));
        let b = render_plan(&plan(&["155.133.248.36", "155.133.248.37"], &[]));
        assert_eq!(a, b);
    }
}
