//! Pure verdict logic for matchmaking diagnostics. Kept free of I/O so the
//! rules — especially what we refuse to claim — are unit-tested.

use crate::models::{PopLatency, Verdict, VerdictLevel};

/// POPs within this distance of the target country's reference city count as
/// "near the target" (e.g. Helsinki, Stockholm, Warsaw for Moscow).
pub const NEAR_TARGET_KM: f64 = 2500.0;
/// Above this measured RTT we warn about playability.
pub const HIGH_PING_MS: f64 = 150.0;

pub const DISCLAIMER: &str = "This report describes your network path. It cannot force or guarantee matchmaking in any region: Valve's matchmaker decides which data center hosts a match, SDR hides the real game-server address, and CS2's in-game ping list is not readable by external tools. Latencies here are ICMP measurements to Valve relay addresses made by this app, not CS2's own SDR pings.";

/// Inputs gathered by the workflow.
#[derive(Debug, Clone, Default)]
pub struct VerdictInputs<'a> {
    pub profile_type: &'a str,
    pub target_country: Option<&'a str>,
    pub vpn_profile_present: bool,
    pub vpn_config_valid: bool,
    pub interface_up: bool,
    pub routed_via_vpn: bool,
    /// Provider estimate of the exit country.
    pub exit_country: Option<&'a str>,
    pub dns_leak_likely: bool,
    pub target_has_pops: bool,
    /// Sorted by average latency ascending.
    pub pops: &'a [PopLatency],
}

fn best(pops: &[PopLatency]) -> Option<&PopLatency> {
    pops.iter()
        .find(|p| p.stats.avg_ms.is_some() && p.stats.packet_loss_pct < 50.0)
}

fn describe(p: &PopLatency) -> String {
    format!(
        "{} ({}) at {:.0} ms",
        p.code,
        p.description.as_deref().unwrap_or("unknown location"),
        p.stats.avg_ms.unwrap_or_default()
    )
}

/// Compute the verdict.
pub fn evaluate(i: &VerdictInputs<'_>) -> Verdict {
    let mut reasons = Vec::new();
    let top: Vec<String> = i
        .pops
        .iter()
        .filter(|p| p.stats.avg_ms.is_some())
        .take(3)
        .map(describe)
        .collect();

    match i.profile_type {
        "diagnostic" => {
            return Verdict {
                level: VerdictLevel::Informational,
                summary: if top.is_empty() {
                    "No Valve relay answered the measurement.".into()
                } else {
                    format!("Lowest measured latency: {}.", top.join(", "))
                },
                reasons: vec![
                    "Diagnostic mode measures and reports only; it does not judge suitability."
                        .into(),
                ],
            };
        }
        "direct" => {
            if i.routed_via_vpn {
                reasons.push(
                    "A VPN is carrying your traffic, so this is not a direct-connection baseline."
                        .into(),
                );
            }
            return Verdict {
                level: VerdictLevel::Informational,
                summary: if top.is_empty() {
                    "No Valve relay answered; check connectivity.".into()
                } else {
                    format!(
                        "Without a VPN the lowest-latency Valve POPs from your connection are: {}.",
                        top.join(", ")
                    )
                },
                reasons,
            };
        }
        _ => {}
    }

    // VPN profiles from here on.
    let target = i.target_country.unwrap_or("??");
    let mut blocking = Vec::new();
    if !i.vpn_profile_present {
        blocking.push("No VPN profile is assigned to this matchmaking profile.".to_owned());
    } else if !i.vpn_config_valid {
        blocking.push("The VPN profile's configuration file is missing or invalid.".to_owned());
    }
    if i.vpn_profile_present && !i.interface_up {
        blocking.push("The WireGuard interface is not up. Connect the profile first.".to_owned());
    }
    if i.interface_up && !i.routed_via_vpn {
        blocking.push("Internet traffic is not routed through the VPN interface (not a full tunnel), so Steam would use your real connection.".to_owned());
    }
    match i.exit_country {
        Some(c) if !c.eq_ignore_ascii_case(target) => blocking.push(format!(
            "The VPN exit appears to be in {c}, not {target} (IP geolocation estimate)."
        )),
        _ => {}
    }
    if !blocking.is_empty() {
        return Verdict {
            level: VerdictLevel::NotSuitable,
            summary: blocking[0].clone(),
            reasons: blocking,
        };
    }
    if i.exit_country.is_none() {
        return Verdict {
            level: VerdictLevel::Inconclusive,
            summary: "The exit country could not be determined; try another geolocation provider in Settings.".into(),
            reasons,
        };
    }
    if i.dns_leak_likely {
        reasons.push("DNS queries appear to bypass the VPN. This does not change CS2 relay routing, but it reveals your real location to your ISP's resolver.".into());
    }
    if !i.target_has_pops {
        reasons.push(format!("Valve's SDR configuration lists no POP in {target}; matches can only be relayed through POPs outside {target}."));
    }
    let Some(b) = best(i.pops) else {
        return Verdict {
            level: VerdictLevel::Inconclusive,
            summary: "No Valve relay answered through the VPN.".into(),
            reasons,
        };
    };
    if let Some(avg) = b.stats.avg_ms
        && avg > HIGH_PING_MS
    {
        reasons.push(format!(
                "The best measured relay latency is {avg:.0} ms. If CS2's 'Max Acceptable Matchmaking Ping' is lower, those data centers may be skipped, and gameplay at this latency is noticeably delayed."
            ));
    }
    if b.stats.packet_loss_pct > 2.0 {
        reasons.push(format!(
            "Packet loss to {} is {:.0} %.",
            b.code, b.stats.packet_loss_pct
        ));
    }
    let near = b.distance_to_target_km.is_some_and(|d| d <= NEAR_TARGET_KM);
    if near {
        Verdict {
            level: VerdictLevel::AppearsSuitable,
            summary: format!(
                "Traffic exits in {target} and the lowest-latency Valve POPs from this exit are near {target}: {}. This is the network condition under which players in {target} are matched; it is not a guarantee.",
                top.join(", ")
            ),
            reasons,
        }
    } else {
        reasons.push(format!(
            "The lowest-latency POP, {}, is far from {target}.",
            describe(b)
        ));
        Verdict {
            level: VerdictLevel::NotSuitable,
            summary: format!(
                "Even through the VPN, the lowest-latency Valve POP is {} — CS2 would most likely prefer it.",
                describe(b)
            ),
            reasons,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraith_core::stats::summarize;

    fn pop(code: &str, ms: f64, km: f64) -> PopLatency {
        PopLatency {
            code: code.into(),
            description: Some(format!("{code} city")),
            country_code: None,
            relay: std::net::IpAddr::from([155, 133, 248, 36]),
            egress_interface: Some("wraith-ru".into()),
            stats: summarize(4, &[ms, ms, ms, ms]),
            distance_to_target_km: Some(km),
        }
    }

    fn ok_inputs(pops: &[PopLatency]) -> VerdictInputs<'_> {
        VerdictInputs {
            profile_type: "russia_vpn",
            target_country: Some("RU"),
            vpn_profile_present: true,
            vpn_config_valid: true,
            interface_up: true,
            routed_via_vpn: true,
            exit_country: Some("RU"),
            dns_leak_likely: false,
            target_has_pops: false,
            pops,
        }
    }

    #[test]
    fn suitable_when_nearest_pops_are_near_russia() {
        let pops = [pop("hel", 40.0, 890.0), pop("sto", 45.0, 1230.0)];
        let v = evaluate(&ok_inputs(&pops));
        assert_eq!(v.level, VerdictLevel::AppearsSuitable);
        assert!(v.summary.contains("not a guarantee"));
        assert!(v.reasons.iter().any(|r| r.contains("lists no POP in RU")));
    }

    #[test]
    fn never_suitable_without_full_tunnel_or_wrong_exit() {
        let pops = [pop("hel", 40.0, 890.0)];
        let mut i = ok_inputs(&pops);
        i.routed_via_vpn = false;
        assert_eq!(evaluate(&i).level, VerdictLevel::NotSuitable);
        let mut i = ok_inputs(&pops);
        i.exit_country = Some("DE");
        assert_eq!(evaluate(&i).level, VerdictLevel::NotSuitable);
        let mut i = ok_inputs(&pops);
        i.interface_up = false;
        assert_eq!(evaluate(&i).level, VerdictLevel::NotSuitable);
        let mut i = ok_inputs(&pops);
        i.vpn_profile_present = false;
        assert_eq!(evaluate(&i).level, VerdictLevel::NotSuitable);
    }

    #[test]
    fn unknown_exit_is_inconclusive_not_suitable() {
        let pops = [pop("hel", 40.0, 890.0)];
        let mut i = ok_inputs(&pops);
        i.exit_country = None;
        assert_eq!(evaluate(&i).level, VerdictLevel::Inconclusive);
    }

    #[test]
    fn far_best_pop_is_not_suitable() {
        let pops = [pop("sgp", 30.0, 8400.0), pop("hel", 200.0, 890.0)];
        assert_eq!(evaluate(&ok_inputs(&pops)).level, VerdictLevel::NotSuitable);
    }

    #[test]
    fn warns_about_high_ping_and_dns() {
        let pops = [pop("sto", 230.0, 1230.0)];
        let mut i = ok_inputs(&pops);
        i.dns_leak_likely = true;
        let v = evaluate(&i);
        assert!(
            v.reasons
                .iter()
                .any(|r| r.contains("Max Acceptable Matchmaking Ping"))
        );
        assert!(v.reasons.iter().any(|r| r.contains("DNS")));
    }

    #[test]
    fn direct_and_diagnostic_are_informational() {
        let pops = [pop("sgp", 30.0, 8400.0)];
        let mut i = ok_inputs(&pops);
        i.profile_type = "direct";
        assert_eq!(evaluate(&i).level, VerdictLevel::Informational);
        i.profile_type = "diagnostic";
        assert_eq!(evaluate(&i).level, VerdictLevel::Informational);
    }
}
