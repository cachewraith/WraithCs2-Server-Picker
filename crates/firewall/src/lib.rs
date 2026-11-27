//! Management of the single application-owned nftables table.
//!
//! Safety invariants (enforced in code and covered by tests):
//! * The only table ever created, modified or deleted is `inet wraithcs2`.
//! * The full ruleset is never flushed; other tables are only *listed*.
//! * Every change is one atomic `nft -f` transaction: it applies completely or
//!   not at all.
//! * Set elements must be public unicast addresses, so local network, SSH,
//!   DNS servers on the LAN and loopback can never be blocked.
//! * Only outbound UDP to listed relay addresses is dropped; ICMP and TCP are
//!   untouched so diagnostics keep working.

pub mod backend;
pub mod inspect;
pub mod manager;
pub mod render;
pub mod validate;

pub use backend::{FirewallBackend, MockFirewallBackend, NamespacedNftChecker, NftBackend};
pub use inspect::{AppTableState, ElementCounter, parse_app_table, parse_table_list};
pub use manager::{ApplyOutcome, FirewallManager};
pub use render::{render_plan, render_removal};
pub use validate::{ValidatedPlan, validate_plan};
pub use wraith_core::privileged::FirewallPlan;

/// nftables family of the application table.
pub const TABLE_FAMILY: &str = "inet";
/// Name of the application table. Never change this without a migration path:
/// it is how the application recognises the rules it owns.
pub const TABLE_NAME: &str = "wraithcs2";

/// Errors from the firewall layer.
#[derive(Debug, thiserror::Error)]
pub enum FirewallError {
    #[error("invalid firewall plan: {0}")]
    InvalidPlan(String),
    #[error("nft rejected the ruleset: {0}")]
    Rejected(String),
    #[error("nft failed: {0}")]
    Nft(String),
    #[error("could not parse nft output: {0}")]
    Parse(String),
    #[error(transparent)]
    Core(#[from] wraith_core::CoreError),
}

/// Convenience alias.
pub type FirewallResult<T> = Result<T, FirewallError>;
