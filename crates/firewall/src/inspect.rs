//! Parsing of `nft -j` output. Only *reads* state.

use std::net::IpAddr;

use serde::Serialize;
use serde_json::Value;
use wraith_core::privileged::FirewallPlan;

use crate::{FirewallError, FirewallResult, TABLE_FAMILY, TABLE_NAME};

/// Per-address packet/byte counter from a set with the `counter` flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ElementCounter {
    pub address: IpAddr,
    pub packets: Option<u64>,
    pub bytes: Option<u64>,
}

/// A rule in the application table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleSummary {
    pub chain: String,
    pub handle: Option<u64>,
    pub comment: Option<String>,
    pub verdict: Option<String>,
    pub packets: Option<u64>,
    pub bytes: Option<u64>,
}

/// Decoded content of `table inet wraithcs2`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AppTableState {
    pub present: bool,
    pub observe: Vec<ElementCounter>,
    pub block: Vec<ElementCounter>,
    pub rules: Vec<RuleSummary>,
    /// Sets or objects in the table that this version does not recognise.
    pub unrecognized: Vec<String>,
}

impl AppTableState {
    /// The plan that would recreate this table.
    pub fn to_plan(&self) -> FirewallPlan {
        FirewallPlan {
            observe: self.observe.iter().map(|e| e.address).collect(),
            block: self.block.iter().map(|e| e.address).collect(),
        }
    }
}

/// Parse `nft -j list tables`.
pub fn parse_table_list(json: &str) -> FirewallResult<Vec<(String, String)>> {
    let v: Value = serde_json::from_str(json).map_err(|e| FirewallError::Parse(e.to_string()))?;
    let items = v
        .get("nftables")
        .and_then(Value::as_array)
        .ok_or_else(|| FirewallError::Parse("missing nftables array".into()))?;
    Ok(items
        .iter()
        .filter_map(|i| i.get("table"))
        .filter_map(|t| {
            Some((
                t.get("family")?.as_str()?.to_owned(),
                t.get("name")?.as_str()?.to_owned(),
            ))
        })
        .collect())
}

/// Parse `nft -j list table inet wraithcs2`. Objects belonging to any other
/// table are ignored.
pub fn parse_app_table(json: &str) -> FirewallResult<AppTableState> {
    let v: Value = serde_json::from_str(json).map_err(|e| FirewallError::Parse(e.to_string()))?;
    let items = v
        .get("nftables")
        .and_then(Value::as_array)
        .ok_or_else(|| FirewallError::Parse("missing nftables array".into()))?;
    let mut state = AppTableState::default();
    let ours = |o: &Value| {
        o.get("family").and_then(Value::as_str) == Some(TABLE_FAMILY)
            && (o.get("name").and_then(Value::as_str) == Some(TABLE_NAME)
                || o.get("table").and_then(Value::as_str) == Some(TABLE_NAME))
    };
    for item in items {
        if let Some(t) = item.get("table") {
            if ours(t) {
                state.present = true;
            }
        } else if let Some(set) = item.get("set") {
            if set.get("table").and_then(Value::as_str) != Some(TABLE_NAME) {
                continue;
            }
            let name = set.get("name").and_then(Value::as_str).unwrap_or_default();
            let elems = parse_elements(set.get("elem"));
            match name {
                "relay_observe_v4" | "relay_observe_v6" => state.observe.extend(elems),
                "relay_block_v4" | "relay_block_v6" => state.block.extend(elems),
                other => state.unrecognized.push(format!("set {other}")),
            }
        } else if let Some(rule) = item.get("rule") {
            if rule.get("table").and_then(Value::as_str) != Some(TABLE_NAME) {
                continue;
            }
            state.rules.push(parse_rule(rule));
        }
    }
    Ok(state)
}

fn parse_elements(v: Option<&Value>) -> Vec<ElementCounter> {
    let Some(arr) = v.and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|e| {
            // Either a plain string, or {"elem": {"val": "...", "counter": {...}}}
            if let Some(s) = e.as_str() {
                return Some(ElementCounter {
                    address: s.parse().ok()?,
                    packets: None,
                    bytes: None,
                });
            }
            let inner = e.get("elem")?;
            let addr = inner.get("val")?.as_str()?.parse().ok()?;
            let counter = inner.get("counter");
            Some(ElementCounter {
                address: addr,
                packets: counter
                    .and_then(|c| c.get("packets"))
                    .and_then(Value::as_u64),
                bytes: counter.and_then(|c| c.get("bytes")).and_then(Value::as_u64),
            })
        })
        .collect()
}

fn parse_rule(rule: &Value) -> RuleSummary {
    let mut summary = RuleSummary {
        chain: rule
            .get("chain")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        handle: rule.get("handle").and_then(Value::as_u64),
        comment: rule
            .get("comment")
            .and_then(Value::as_str)
            .map(str::to_owned),
        verdict: None,
        packets: None,
        bytes: None,
    };
    for expr in rule
        .get("expr")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if let Some(c) = expr.get("counter") {
            summary.packets = c.get("packets").and_then(Value::as_u64);
            summary.bytes = c.get("bytes").and_then(Value::as_u64);
        }
        for verdict in ["accept", "drop", "reject"] {
            if expr.get(verdict).is_some() {
                summary.verdict = Some(verdict.to_owned());
            }
        }
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"nftables":[{"metainfo":{"version":"1.1.7"}},{"table":{"family":"inet","name":"filter","handle":1}},{"table":{"family":"ip","name":"nat","handle":2}},{"table":{"family":"inet","name":"wraithcs2","handle":3}}]}"#;

    // Shape captured from nftables 1.1.7 in an isolated network namespace.
    const APP: &str = r#"{"nftables":[{"metainfo":{"version":"1.1.7","json_schema_version":1}},
      {"table":{"family":"inet","name":"wraithcs2","handle":7}},
      {"chain":{"family":"inet","table":"wraithcs2","name":"output","handle":1,"type":"filter","hook":"output","prio":0,"policy":"accept"}},
      {"set":{"family":"inet","name":"relay_block_v4","table":"wraithcs2","type":"ipv4_addr","handle":2,"elem":["162.254.199.170","162.254.199.173"]}},
      {"set":{"family":"inet","name":"relay_observe_v4","table":"wraithcs2","type":"ipv4_addr","handle":3,"elem":[{"elem":{"val":"155.133.248.36","counter":{"packets":12,"bytes":3400}}}],"stmt":[{"counter":null}]}},
      {"set":{"family":"inet","name":"mystery","table":"wraithcs2","type":"ipv4_addr","handle":9}},
      {"rule":{"family":"inet","table":"wraithcs2","chain":"output","handle":4,"comment":"wraithcs2 region filter","expr":[{"match":{"op":"==","left":{"payload":{"protocol":"ip","field":"daddr"}},"right":"@relay_block_v4"}},{"counter":{"packets":5,"bytes":500}},{"drop":null}]}},
      {"rule":{"family":"inet","table":"other","chain":"x","handle":1,"expr":[]}}]}"#;

    #[test]
    fn lists_tables() {
        let t = parse_table_list(LIST).unwrap_or_default();
        assert_eq!(t.len(), 3);
        assert!(t.contains(&("inet".into(), "wraithcs2".into())));
    }

    #[test]
    fn parses_app_table() {
        let s = parse_app_table(APP).unwrap_or_default();
        assert!(s.present);
        assert_eq!(s.block.len(), 2);
        assert_eq!(s.observe[0].packets, Some(12));
        assert_eq!(s.rules.len(), 1);
        assert_eq!(s.rules[0].verdict.as_deref(), Some("drop"));
        assert_eq!(s.rules[0].packets, Some(5));
        assert_eq!(s.unrecognized, vec!["set mystery".to_string()]);
        assert_eq!(s.to_plan().block.len(), 2);
    }

    #[test]
    fn rejects_untrusted_garbage() {
        assert!(parse_app_table("not json").is_err());
        assert!(parse_app_table(r#"{"foo":1}"#).is_err());
        let s = parse_app_table(r#"{"nftables":[{"set":{"table":"wraithcs2","name":"relay_block_v4","elem":["not-an-ip", 5, {"elem":{}}]}}]}"#)
            .unwrap_or_default();
        assert!(s.block.is_empty());
    }
}
