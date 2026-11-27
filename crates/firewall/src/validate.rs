//! Validation of firewall plans. Runs in the desktop app *and* again in the
//! privileged helper.

use std::collections::BTreeSet;
use std::net::IpAddr;

use wraith_core::privileged::{FirewallPlan, MAX_FIREWALL_ELEMENTS};
use wraith_core::validate::is_public_unicast;

use crate::{FirewallError, FirewallResult};

/// A plan whose addresses have been checked, de-duplicated and sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidatedPlan {
    pub observe_v4: BTreeSet<IpAddr>,
    pub observe_v6: BTreeSet<IpAddr>,
    pub block_v4: BTreeSet<IpAddr>,
    pub block_v6: BTreeSet<IpAddr>,
}

impl ValidatedPlan {
    /// True if no table is required.
    pub fn is_empty(&self) -> bool {
        self.observe_v4.is_empty()
            && self.observe_v6.is_empty()
            && self.block_v4.is_empty()
            && self.block_v6.is_empty()
    }

    /// Total number of set elements.
    pub fn len(&self) -> usize {
        self.observe_v4.len() + self.observe_v6.len() + self.block_v4.len() + self.block_v6.len()
    }

    /// Convert back to the wire format (sorted, de-duplicated).
    pub fn to_plan(&self) -> FirewallPlan {
        FirewallPlan {
            observe: self
                .observe_v4
                .iter()
                .chain(&self.observe_v6)
                .copied()
                .collect(),
            block: self
                .block_v4
                .iter()
                .chain(&self.block_v6)
                .copied()
                .collect(),
        }
    }
}

/// Validate a plan. `protected` lists addresses that must never be blocked
/// (default gateway, configured DNS servers, VPN endpoint).
pub fn validate_plan(plan: &FirewallPlan, protected: &[IpAddr]) -> FirewallResult<ValidatedPlan> {
    if plan.observe.len() + plan.block.len() > MAX_FIREWALL_ELEMENTS {
        return Err(FirewallError::InvalidPlan(format!(
            "more than {MAX_FIREWALL_ELEMENTS} addresses"
        )));
    }
    let mut out = ValidatedPlan::default();
    for ip in &plan.observe {
        check_public(*ip)?;
        if ip.is_ipv4() {
            out.observe_v4.insert(*ip)
        } else {
            out.observe_v6.insert(*ip)
        };
    }
    for ip in &plan.block {
        check_public(*ip)?;
        if protected.contains(ip) {
            return Err(FirewallError::InvalidPlan(format!(
                "{ip} is a protected address (gateway, DNS server or VPN endpoint) and cannot be blocked"
            )));
        }
        if ip.is_ipv4() {
            out.block_v4.insert(*ip)
        } else {
            out.block_v6.insert(*ip)
        };
    }
    Ok(out)
}

fn check_public(ip: IpAddr) -> FirewallResult<()> {
    if is_public_unicast(ip) {
        Ok(())
    } else {
        Err(FirewallError::InvalidPlan(format!(
            "{ip} is not a public unicast address; local, private and reserved ranges are never filtered"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
    }

    #[test]
    fn accepts_public_relays_and_dedups() {
        let plan = FirewallPlan {
            observe: vec![ip("155.133.248.36"), ip("155.133.248.36")],
            block: vec![ip("162.254.199.170"), ip("2a01:4f9::1")],
        };
        let v = validate_plan(&plan, &[]).ok().unwrap_or_default();
        assert_eq!(v.observe_v4.len(), 1);
        assert_eq!(v.block_v4.len(), 1);
        assert_eq!(v.block_v6.len(), 1);
        assert_eq!(v.len(), 3);
    }

    #[test]
    fn rejects_private_loopback_and_lan() {
        for bad in [
            "192.168.1.1",
            "127.0.0.1",
            "10.0.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "::1",
            "fe80::1",
        ] {
            let plan = FirewallPlan {
                observe: vec![],
                block: vec![ip(bad)],
            };
            assert!(validate_plan(&plan, &[]).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_protected_addresses() {
        let plan = FirewallPlan {
            observe: vec![],
            block: vec![ip("1.1.1.1")],
        };
        assert!(validate_plan(&plan, &[ip("1.1.1.1")]).is_err());
    }

    #[test]
    fn rejects_oversized_plans() {
        let block = (0..=MAX_FIREWALL_ELEMENTS as u32)
            .map(|i| IpAddr::from((0x9b85_0000u32 + i).to_be_bytes()))
            .collect();
        assert!(
            validate_plan(
                &FirewallPlan {
                    observe: vec![],
                    block
                },
                &[]
            )
            .is_err()
        );
    }
}
