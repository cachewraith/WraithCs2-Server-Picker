use thiserror::Error;

/// Errors produced by the core crate.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid IP address: {0:?}")]
    InvalidIp(String),
    #[error("invalid CIDR: {0:?}")]
    InvalidCidr(String),
    #[error("invalid hostname: {0:?}")]
    InvalidHostname(String),
    #[error("invalid network interface name: {0:?}")]
    InvalidInterface(String),
    #[error("invalid country code: {0:?}")]
    InvalidCountryCode(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("required system tool `{0}` is not installed")]
    ToolMissing(&'static str),
    #[error("`{tool}` timed out after {secs}s")]
    Timeout { tool: &'static str, secs: u64 },
    #[error("failed to run `{tool}`: {source}")]
    Spawn {
        tool: &'static str,
        #[source]
        source: std::io::Error,
    },
    #[error("`{tool}` output exceeded {limit} bytes")]
    OutputTooLarge { tool: &'static str, limit: usize },
    #[error("could not parse `{tool}` output: {reason}")]
    Parse { tool: &'static str, reason: String },
}

/// Convenience alias.
pub type CoreResult<T> = Result<T, CoreError>;
