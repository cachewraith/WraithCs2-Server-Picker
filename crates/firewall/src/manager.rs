//! Apply / verify / roll back logic on top of a [`FirewallBackend`].

use std::net::IpAddr;

use serde::Serialize;
use wraith_core::privileged::FirewallPlan;

use crate::backend::FirewallBackend;
use crate::inspect::{AppTableState, parse_app_table};
use crate::render::render_plan;
use crate::validate::validate_plan;
use crate::{FirewallError, FirewallResult};

/// Result of a successful apply.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ApplyOutcome {
    /// The exact script that was loaded.
    pub script: String,
    /// State before the change (`None` = table did not exist). Store this to
    /// offer a manual rollback later.
    pub previous: Option<FirewallPlan>,
    /// State after the change (normalized).
    pub applied: FirewallPlan,
}

/// Orchestrates safe changes to the application table.
pub struct FirewallManager<B: FirewallBackend> {
    backend: B,
}

impl<B: FirewallBackend> FirewallManager<B> {
    /// Wrap a backend.
    pub fn new(backend: B) -> Self {
        Self { backend }
    }

    /// Access the backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Decoded state of the application table.
    pub fn state(&self) -> FirewallResult<AppTableState> {
        match self.backend.dump_app_table()? {
            Some(json) => parse_app_table(&json),
            None => Ok(AppTableState::default()),
        }
    }

    /// Plan that recreates the current table, `None` if absent.
    pub fn current_plan(&self) -> FirewallResult<Option<FirewallPlan>> {
        let state = self.state()?;
        Ok(state.present.then(|| state.to_plan()))
    }

    /// Validate, check, atomically apply and verify `plan`. If verification
    /// shows unexpected state, the previous state is restored automatically.
    pub fn apply(&self, plan: &FirewallPlan, protected: &[IpAddr]) -> FirewallResult<ApplyOutcome> {
        let validated = validate_plan(plan, protected)?;
        let previous = self.current_plan()?;
        let script = render_plan(&validated);
        self.backend.check(&script)?;
        // nft -f is transactional: on error nothing has changed.
        self.backend.apply(&script)?;

        let expected = (!validated.is_empty()).then(|| validated.to_plan());
        let actual = self
            .current_plan()?
            .map(|p| validate_plan(&p, &[]).map(|v| v.to_plan()))
            .transpose()?;
        if actual != expected {
            tracing::error!("firewall verification failed; restoring previous state");
            let restore = validate_plan(&previous.clone().unwrap_or_default(), &[])?;
            self.backend.apply(&render_plan(&restore))?;
            return Err(FirewallError::Nft(
                "the table did not match the requested plan after applying; previous state restored".into(),
            ));
        }
        Ok(ApplyOutcome {
            script,
            previous,
            applied: validated.to_plan(),
        })
    }

    /// Restore an earlier plan (`None` removes the table).
    pub fn rollback_to(&self, previous: Option<&FirewallPlan>) -> FirewallResult<ApplyOutcome> {
        self.apply(&previous.cloned().unwrap_or_default(), &[])
    }

    /// Remove the application table (no-op if absent).
    pub fn remove(&self) -> FirewallResult<ApplyOutcome> {
        self.apply(&FirewallPlan::default(), &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::MockFirewallBackend;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap_or(IpAddr::from([0, 0, 0, 0]))
    }

    fn plan() -> FirewallPlan {
        FirewallPlan {
            observe: vec![ip("155.133.248.36")],
            block: vec![ip("162.254.199.170")],
        }
    }

    #[test]
    fn apply_and_inspect() {
        let mgr = FirewallManager::new(MockFirewallBackend::new());
        let out = mgr.apply(&plan(), &[]);
        assert!(out.is_ok(), "{out:?}");
        let out = out.ok();
        assert_eq!(out.as_ref().and_then(|o| o.previous.clone()), None);
        assert_eq!(mgr.current_plan().ok().flatten(), Some(plan()));
        assert_eq!(
            mgr.backend().foreign_tables(),
            vec![("inet".to_string(), "filter".to_string())]
        );
    }

    #[test]
    fn rollback_restores_previous_plan() {
        let mgr = FirewallManager::new(MockFirewallBackend::new());
        let first = mgr.apply(&plan(), &[]).ok();
        assert!(first.is_some());
        let second = FirewallPlan {
            observe: vec![],
            block: vec![ip("185.25.183.163")],
        };
        let out = mgr.apply(&second, &[]).ok();
        assert_eq!(out.as_ref().and_then(|o| o.previous.clone()), Some(plan()));
        assert!(
            mgr.rollback_to(out.and_then(|o| o.previous).as_ref())
                .is_ok()
        );
        assert_eq!(mgr.current_plan().ok().flatten(), Some(plan()));
        assert!(mgr.rollback_to(None).is_ok());
        assert_eq!(mgr.current_plan().ok().flatten(), None);
    }

    #[test]
    fn failed_apply_leaves_state_untouched() {
        let backend = MockFirewallBackend::new();
        let mgr = FirewallManager::new(backend.clone());
        assert!(mgr.apply(&plan(), &[]).is_ok());
        backend.fail_apply();
        assert!(mgr.apply(&FirewallPlan::default(), &[]).is_err());
        assert_eq!(backend.current(), Some(plan()));
    }

    #[test]
    fn rejected_check_never_applies() {
        let backend = MockFirewallBackend::new();
        backend.fail_check();
        let mgr = FirewallManager::new(backend.clone());
        assert!(matches!(
            mgr.apply(&plan(), &[]),
            Err(FirewallError::Rejected(_))
        ));
        assert!(backend.applied().is_empty());
    }

    #[test]
    fn verification_failure_triggers_automatic_rollback() {
        let backend = MockFirewallBackend::new();
        let mgr = FirewallManager::new(backend.clone());
        assert!(mgr.apply(&plan(), &[]).is_ok());
        backend.corrupt_next_apply();
        let second = FirewallPlan {
            observe: vec![],
            block: vec![ip("185.25.183.163")],
        };
        assert!(mgr.apply(&second, &[]).is_err());
        assert_eq!(backend.current(), Some(plan()));
    }

    #[test]
    fn invalid_plans_never_reach_backend() {
        let backend = MockFirewallBackend::new();
        let mgr = FirewallManager::new(backend.clone());
        let bad = FirewallPlan {
            observe: vec![],
            block: vec![ip("192.168.1.1")],
        };
        assert!(matches!(
            mgr.apply(&bad, &[]),
            Err(FirewallError::InvalidPlan(_))
        ));
        assert!(backend.applied().is_empty());
    }
}
