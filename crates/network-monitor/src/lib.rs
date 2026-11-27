//! Linux network inspection and diagnostics.
//!
//! Everything here is read-only and works without root:
//! * [`ping`], [`traceroute`], [`mtr`] wrap the system tools (argument vectors,
//!   validated IP targets only) and parse their output,
//! * [`interfaces`] and [`routes`] parse `ip -j` output,
//! * [`dns`] reads resolver configuration and performs lookups,
//! * [`publicip`] queries a user-selected HTTPS geolocation service,
//! * [`processes`] detects running Steam / CS2 processes via `/proc`,
//! * [`dnsleak`] evaluates whether DNS traffic would bypass a VPN,
//! * [`deps`] reports which optional tools are installed.
//!
//! Functions that run processes take a [`wraith_core::exec::CommandRunner`]
//! so tests can substitute [`wraith_core::exec::MockRunner`].

pub mod deps;
pub mod dns;
pub mod dnsleak;
pub mod interfaces;
pub mod mtr;
pub mod ping;
pub mod processes;
pub mod publicip;
pub mod routes;
pub mod traceroute;

/// Errors from network inspection.
#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error(transparent)]
    Core(#[from] wraith_core::CoreError),
    #[error("{tool} failed: {message}")]
    ToolFailed { tool: &'static str, message: String },
    #[error("could not parse {what}: {reason}")]
    Parse { what: &'static str, reason: String },
    #[error("HTTP request failed: {0}")]
    Http(String),
}

/// Convenience alias.
pub type NetResult<T> = Result<T, NetError>;

pub(crate) fn tool_failed(tool: &'static str, out: &wraith_core::exec::CommandOutput) -> NetError {
    let msg = out.stderr.trim();
    NetError::ToolFailed {
        tool,
        message: if msg.is_empty() {
            format!("exit status {:?}", out.status)
        } else {
            msg.chars().take(500).collect()
        },
    }
}
