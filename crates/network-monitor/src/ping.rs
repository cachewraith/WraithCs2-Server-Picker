//! ICMP echo via the system `ping` (iputils). Works unprivileged on Arch
//! (`net.ipv4.ping_group_range`). Targets must be literal IPs: hostnames are
//! resolved by the caller first so that only validated values reach argv.

use std::net::IpAddr;
use std::time::Duration;

use serde::Serialize;
use wraith_core::exec::{CommandRunner, CommandSpec, Tool};
use wraith_core::stats::{LatencyStats, summarize};

use crate::{NetError, NetResult};

/// Minimum interval between echo requests (iputils' unprivileged minimum).
pub const MIN_INTERVAL_MS: u32 = 200;

/// Result of one ping run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PingResult {
    pub target: IpAddr,
    /// Round-trip times of the replies, in arrival order.
    pub samples_ms: Vec<f64>,
    pub stats: LatencyStats,
}

/// Build the argument vector.
pub fn ping_spec(target: IpAddr, count: u32, interval_ms: u32) -> CommandSpec {
    let count = count.clamp(1, 100);
    let interval_ms = interval_ms.max(MIN_INTERVAL_MS);
    let interval = format!("{}.{:03}", interval_ms / 1000, interval_ms % 1000);
    let timeout = Duration::from_millis(u64::from(count) * u64::from(interval_ms) + 5_000);
    CommandSpec::new(Tool::Ping)
        .arg(if target.is_ipv4() { "-4" } else { "-6" })
        .args(["-n", "-c", &count.to_string(), "-i", &interval, "-W", "2"])
        .arg(target.to_string())
        .timeout(timeout)
}

/// Parse iputils output. `requested` is used if the summary line is missing.
pub fn parse_ping(target: IpAddr, output: &str, requested: u32) -> PingResult {
    let mut samples = Vec::new();
    let mut transmitted = None;
    for line in output.lines() {
        if let Some(idx) = line.find("time=") {
            let rest = &line[idx + 5..];
            let num: String = rest
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if let Ok(v) = num.parse::<f64>() {
                samples.push(v);
            }
        } else if line.contains("packets transmitted") {
            transmitted = line
                .split_whitespace()
                .next()
                .and_then(|n| n.parse::<u32>().ok());
        }
    }
    let sent = transmitted.unwrap_or(requested);
    PingResult {
        target,
        stats: summarize(sent, &samples),
        samples_ms: samples,
    }
}

/// Run a ping test. 100 % loss is a valid result, not an error.
pub fn run_ping(
    runner: &dyn CommandRunner,
    target: IpAddr,
    count: u32,
    interval_ms: u32,
) -> NetResult<PingResult> {
    let spec = ping_spec(target, count, interval_ms);
    let out = runner.run(&spec)?;
    // iputils exits 1 when no reply was received, 2 on other errors.
    match out.status {
        Some(0) | Some(1) => Ok(parse_ping(target, &out.stdout, count)),
        _ => Err(NetError::ToolFailed {
            tool: "ping",
            message: out.stderr.trim().chars().take(300).collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraith_core::exec::MockRunner;

    const OK: &str = "PING 1.1.1.1 (1.1.1.1) 56(84) bytes of data.\n64 bytes from 1.1.1.1: icmp_seq=1 ttl=58 time=3.67 ms\n64 bytes from 1.1.1.1: icmp_seq=2 ttl=58 time=3.67 ms\n64 bytes from 1.1.1.1: icmp_seq=3 ttl=58 time=3.63 ms\n\n--- 1.1.1.1 ping statistics ---\n3 packets transmitted, 3 received, 0% packet loss, time 401ms\nrtt min/avg/max/mdev = 3.627/3.656/3.672/0.021 ms\n";
    const LOSS: &str = "PING 192.0.2.1 (192.0.2.1) 56(84) bytes of data.\n\n--- 192.0.2.1 ping statistics ---\n2 packets transmitted, 0 received, 100% packet loss, time 207ms\n";

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
    }

    #[test]
    fn parses_success() {
        let r = parse_ping(ip("1.1.1.1"), OK, 3);
        assert_eq!(r.samples_ms, vec![3.67, 3.67, 3.63]);
        assert_eq!(r.stats.sent, 3);
        assert_eq!(r.stats.packet_loss_pct, 0.0);
        assert_eq!(r.stats.min_ms, Some(3.63));
    }

    #[test]
    fn parses_total_loss() {
        let r = parse_ping(ip("192.0.2.1"), LOSS, 2);
        assert_eq!(r.stats.packet_loss_pct, 100.0);
        assert_eq!(r.stats.avg_ms, None);
    }

    #[test]
    fn spec_is_safe() {
        let spec = ping_spec(ip("155.133.248.36"), 1000, 1);
        let args: Vec<String> = spec
            .args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "-4",
                "-n",
                "-c",
                "100",
                "-i",
                "0.200",
                "-W",
                "2",
                "155.133.248.36"
            ]
        );
        assert_eq!(ping_spec(ip("2606:4700::1111"), 3, 1000).args[0], "-6");
    }

    #[test]
    fn mock_run_and_missing_tool() {
        let m = MockRunner::new().respond(Tool::Ping, OK);
        assert!(run_ping(&m, ip("1.1.1.1"), 3, 200).is_ok());
        let m = MockRunner::new().without(Tool::Ping);
        assert!(matches!(
            run_ping(&m, ip("1.1.1.1"), 3, 200),
            Err(NetError::Core(wraith_core::CoreError::ToolMissing("ping")))
        ));
        let m = MockRunner::new().fail(Tool::Ping, 2, "ping: connect: Network is unreachable");
        assert!(run_ping(&m, ip("1.1.1.1"), 3, 200).is_err());
    }
}
