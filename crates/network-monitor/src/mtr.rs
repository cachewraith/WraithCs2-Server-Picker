//! `mtr --json` report mode (mtr-packet carries CAP_NET_RAW on Arch).

use std::net::IpAddr;
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use wraith_core::exec::{CommandRunner, CommandSpec, Tool};

use crate::{NetError, NetResult, tool_failed};

/// One mtr hop.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MtrHop {
    pub hop: u32,
    /// `None` for `???` (no reply).
    pub host: Option<String>,
    pub loss_pct: f64,
    pub sent: u32,
    pub last_ms: f64,
    pub avg_ms: f64,
    pub best_ms: f64,
    pub worst_ms: f64,
    pub stdev_ms: f64,
}

/// Build the argument vector.
pub fn mtr_spec(target: IpAddr, cycles: u32) -> CommandSpec {
    let cycles = cycles.clamp(1, 30);
    CommandSpec::new(Tool::Mtr)
        .arg(if target.is_ipv4() { "-4" } else { "-6" })
        .args(["--json", "-n", "-c", &cycles.to_string()])
        .arg(target.to_string())
        .timeout(Duration::from_secs(u64::from(cycles) * 3 + 30))
}

/// Parse the JSON report.
pub fn parse_mtr(json: &str) -> NetResult<Vec<MtrHop>> {
    let v: Value = serde_json::from_str(json).map_err(|e| NetError::Parse {
        what: "mtr json",
        reason: e.to_string(),
    })?;
    let hubs = v
        .pointer("/report/hubs")
        .and_then(Value::as_array)
        .ok_or_else(|| NetError::Parse {
            what: "mtr json",
            reason: "missing report.hubs".into(),
        })?;
    let f = |h: &Value, k: &str| h.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    Ok(hubs
        .iter()
        .map(|h| MtrHop {
            hop: h
                .get("count")
                .and_then(Value::as_u64)
                .and_then(|c| u32::try_from(c).ok())
                .unwrap_or(0),
            host: h
                .get("host")
                .and_then(Value::as_str)
                .filter(|s| *s != "???")
                .map(|s| s.chars().take(255).collect()),
            loss_pct: f(h, "Loss%"),
            sent: h
                .get("Snt")
                .and_then(Value::as_u64)
                .and_then(|c| u32::try_from(c).ok())
                .unwrap_or(0),
            last_ms: f(h, "Last"),
            avg_ms: f(h, "Avg"),
            best_ms: f(h, "Best"),
            worst_ms: f(h, "Wrst"),
            stdev_ms: f(h, "StDev"),
        })
        .collect())
}

/// Run mtr.
pub fn run_mtr(runner: &dyn CommandRunner, target: IpAddr, cycles: u32) -> NetResult<Vec<MtrHop>> {
    let out = runner.run(&mtr_spec(target, cycles))?;
    if !out.success() {
        return Err(tool_failed("mtr", &out));
    }
    parse_mtr(&out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_report() {
        let json = r#"{"report":{"mtr":{"dst":"1.1.1.1","tests":2},"hubs":[{"count":1,"host":"192.168.1.1","Loss%":0.0,"Snt":2,"Last":1.202,"Avg":1.147,"Best":1.092,"Wrst":1.202,"StDev":0.077},{"count":2,"host":"???","Loss%":100.0,"Snt":2,"Last":0.0,"Avg":0.0,"Best":0.0,"Wrst":0.0,"StDev":0.0}]}}"#;
        let hops = parse_mtr(json).unwrap_or_default();
        assert_eq!(hops.len(), 2);
        assert_eq!(hops[0].avg_ms, 1.147);
        assert_eq!(hops[1].host, None);
        assert_eq!(hops[1].loss_pct, 100.0);
        assert!(parse_mtr("{}").is_err());
        assert!(parse_mtr("garbage").is_err());
    }
}
