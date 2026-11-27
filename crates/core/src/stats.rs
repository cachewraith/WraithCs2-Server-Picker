//! Latency, jitter and packet-loss calculations.
//!
//! Jitter is reported as the mean absolute difference between consecutive
//! round-trip times (the "instantaneous packet delay variation" from RFC 3393,
//! averaged). It needs at least two replies; with fewer it is `None` rather
//! than a misleading zero.

use serde::{Deserialize, Serialize};

/// Summary of a series of probes against one target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatencyStats {
    pub sent: u32,
    pub received: u32,
    /// 0.0 ..= 100.0
    pub packet_loss_pct: f64,
    pub min_ms: Option<f64>,
    pub avg_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
}

/// Packet loss in percent. `received > sent` (duplicates) is clamped to 0 % loss;
/// `sent == 0` yields 100 % because nothing was confirmed reachable.
pub fn packet_loss_pct(sent: u32, received: u32) -> f64 {
    if sent == 0 {
        return 100.0;
    }
    let received = received.min(sent);
    f64::from(sent - received) * 100.0 / f64::from(sent)
}

/// Mean absolute difference of consecutive samples. `None` with < 2 samples.
pub fn jitter_ms(rtts: &[f64]) -> Option<f64> {
    if rtts.len() < 2 {
        return None;
    }
    let total: f64 = rtts.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
    Some(total / (rtts.len() - 1) as f64)
}

/// Build a [`LatencyStats`] from the number of probes sent and the RTTs of the
/// replies that arrived (in arrival order). Non-finite or negative samples are
/// discarded as invalid.
pub fn summarize(sent: u32, rtts: &[f64]) -> LatencyStats {
    let valid: Vec<f64> = rtts
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .collect();
    let received = u32::try_from(valid.len()).unwrap_or(u32::MAX);
    let (min, max, avg) = if valid.is_empty() {
        (None, None, None)
    } else {
        let min = valid.iter().copied().fold(f64::INFINITY, f64::min);
        let max = valid.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let avg = valid.iter().sum::<f64>() / valid.len() as f64;
        (Some(round3(min)), Some(round3(max)), Some(round3(avg)))
    };
    LatencyStats {
        sent,
        received: received.min(sent),
        packet_loss_pct: round3(packet_loss_pct(sent, received)),
        min_ms: min,
        avg_ms: avg,
        max_ms: max,
        jitter_ms: jitter_ms(&valid).map(round3),
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loss() {
        assert_eq!(packet_loss_pct(10, 10), 0.0);
        assert_eq!(packet_loss_pct(10, 7), 30.0);
        assert_eq!(packet_loss_pct(10, 0), 100.0);
        assert_eq!(packet_loss_pct(0, 0), 100.0);
        assert_eq!(packet_loss_pct(4, 6), 0.0);
    }

    #[test]
    fn jitter() {
        assert_eq!(jitter_ms(&[]), None);
        assert_eq!(jitter_ms(&[10.0]), None);
        assert_eq!(jitter_ms(&[10.0, 10.0, 10.0]), Some(0.0));
        // |12-10| + |9-12| + |15-9| = 2 + 3 + 6 = 11 / 3
        let j = jitter_ms(&[10.0, 12.0, 9.0, 15.0]).unwrap_or_default();
        assert!((j - 11.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn summary() {
        let s = summarize(5, &[200.0, 202.0, 201.0, f64::NAN]);
        assert_eq!(s.received, 3);
        assert_eq!(s.packet_loss_pct, 40.0);
        assert_eq!(s.min_ms, Some(200.0));
        assert_eq!(s.max_ms, Some(202.0));
        assert_eq!(s.avg_ms, Some(201.0));
        assert_eq!(s.jitter_ms, Some(1.5));

        let empty = summarize(3, &[]);
        assert_eq!(empty.avg_ms, None);
        assert_eq!(empty.jitter_ms, None);
        assert_eq!(empty.packet_loss_pct, 100.0);
    }
}
