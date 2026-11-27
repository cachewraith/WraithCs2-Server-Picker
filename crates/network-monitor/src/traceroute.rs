//! Path discovery with `traceroute` (UDP probes, unprivileged).

use std::net::IpAddr;
use std::time::Duration;

use serde::Serialize;
use wraith_core::exec::{CommandRunner, CommandSpec, Tool};

use crate::{NetResult, tool_failed};

/// One hop.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hop {
    pub ttl: u32,
    /// `None` when the hop did not answer (`*`).
    pub address: Option<IpAddr>,
    pub rtts_ms: Vec<f64>,
}

/// Build the argument vector.
pub fn traceroute_spec(target: IpAddr, max_hops: u32) -> CommandSpec {
    let max_hops = max_hops.clamp(1, 40);
    CommandSpec::new(Tool::Traceroute)
        .arg(if target.is_ipv4() { "-4" } else { "-6" })
        .args(["-n", "-q", "2", "-w", "2", "-m", &max_hops.to_string()])
        .arg(target.to_string())
        .timeout(Duration::from_secs(u64::from(max_hops) * 5 + 10))
}

/// Parse `traceroute -n` output.
pub fn parse_traceroute(output: &str) -> Vec<Hop> {
    let mut hops = Vec::new();
    for line in output.lines().skip_while(|l| l.starts_with("traceroute")) {
        let mut tokens = line.split_whitespace().peekable();
        let Some(ttl) = tokens.next().and_then(|t| t.parse::<u32>().ok()) else {
            continue;
        };
        let mut hop = Hop {
            ttl,
            address: None,
            rtts_ms: Vec::new(),
        };
        while let Some(tok) = tokens.next() {
            if let Ok(ip) = tok.parse::<IpAddr>() {
                hop.address.get_or_insert(ip);
            } else if let Ok(v) = tok.parse::<f64>()
                && tokens.peek() == Some(&"ms")
            {
                hop.rtts_ms.push(v);
            }
        }
        hops.push(hop);
    }
    hops
}

/// Run traceroute.
pub fn run_traceroute(
    runner: &dyn CommandRunner,
    target: IpAddr,
    max_hops: u32,
) -> NetResult<Vec<Hop>> {
    let out = runner.run(&traceroute_spec(target, max_hops))?;
    if !out.success() && out.stdout.trim().is_empty() {
        return Err(tool_failed("traceroute", &out));
    }
    Ok(parse_traceroute(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hops() {
        let out = "traceroute to 1.1.1.1 (1.1.1.1), 4 hops max, 60 byte packets\n 1  192.168.1.1  1.959 ms  2.001 ms\n 2  * *\n 3  36.37.254.81  3.320 ms 100.127.3.6  4.1 ms\n";
        let hops = parse_traceroute(out);
        assert_eq!(hops.len(), 3);
        assert_eq!(hops[0].rtts_ms, vec![1.959, 2.001]);
        assert_eq!(hops[1].address, None);
        assert_eq!(
            hops[2].address.map(|a| a.to_string()).as_deref(),
            Some("36.37.254.81")
        );
        assert_eq!(hops[2].rtts_ms.len(), 2);
    }
}
