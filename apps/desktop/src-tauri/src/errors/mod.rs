//! Error type returned to the frontend by every command.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use wraith_core::redact::redact_wireguard_secrets;

/// Command error. Serialized as `{ "kind": "...", "message": "..." }` with
/// WireGuard secrets redacted from the message.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Unavailable(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Privileged(String),
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    fn kind(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid",
            Self::NotFound(_) => "not_found",
            Self::Unavailable(_) => "unavailable",
            Self::Conflict(_) => "conflict",
            Self::Privileged(_) => "privileged",
            Self::Internal(_) => "internal",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("AppError", 2)?;
        s.serialize_field("kind", self.kind())?;
        s.serialize_field("message", &redact_wireguard_secrets(&self.to_string()))?;
        s.end()
    }
}

/// Convenience alias.
pub type AppResult<T> = Result<T, AppError>;

impl From<wraith_core::CoreError> for AppError {
    fn from(e: wraith_core::CoreError) -> Self {
        use wraith_core::CoreError as C;
        match e {
            C::ToolMissing(_) | C::Timeout { .. } => Self::Unavailable(e.to_string()),
            C::Spawn { .. } | C::OutputTooLarge { .. } | C::Parse { .. } => {
                Self::Internal(e.to_string())
            }
            _ => Self::Invalid(e.to_string()),
        }
    }
}

impl From<wraith_database::DbError> for AppError {
    fn from(e: wraith_database::DbError) -> Self {
        use wraith_database::DbError as D;
        match e {
            D::NotFound(m) => Self::NotFound(m),
            D::Invalid(m) => Self::Invalid(m),
            D::Sqlx(sqlx_err) if sqlx_err.to_string().contains("UNIQUE") => {
                Self::Conflict(format!("already exists: {sqlx_err}"))
            }
            D::Sqlx(sqlx_err) if sqlx_err.to_string().contains("FOREIGN KEY") => {
                Self::Invalid("referenced record does not exist".into())
            }
            other => Self::Internal(other.to_string()),
        }
    }
}

impl From<wraith_network::NetError> for AppError {
    fn from(e: wraith_network::NetError) -> Self {
        match e {
            wraith_network::NetError::Core(c) => c.into(),
            other => Self::Unavailable(other.to_string()),
        }
    }
}

impl From<wraith_sdr::SdrError> for AppError {
    fn from(e: wraith_sdr::SdrError) -> Self {
        Self::Unavailable(e.to_string())
    }
}

impl From<wraith_vpn::VpnError> for AppError {
    fn from(e: wraith_vpn::VpnError) -> Self {
        match e {
            wraith_vpn::VpnError::AlreadyExists(_) => Self::Conflict(e.to_string()),
            wraith_vpn::VpnError::Io { .. } => Self::Internal(e.to_string()),
            _ => Self::Invalid(e.to_string()),
        }
    }
}

impl From<wraith_firewall::FirewallError> for AppError {
    fn from(e: wraith_firewall::FirewallError) -> Self {
        match e {
            wraith_firewall::FirewallError::InvalidPlan(m) => Self::Invalid(m),
            other => Self::Unavailable(other.to_string()),
        }
    }
}

impl From<wraith_config::ConfigError> for AppError {
    fn from(e: wraith_config::ConfigError) -> Self {
        match e {
            wraith_config::ConfigError::Invalid(m) => Self::Invalid(m),
            other => Self::Internal(other.to_string()),
        }
    }
}

impl From<tokio::task::JoinError> for AppError {
    fn from(e: tokio::task::JoinError) -> Self {
        Self::Internal(format!("background task failed: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_redacted() {
        let e = AppError::Privileged(
            "wg-quick failed: PrivateKey = yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=".into(),
        );
        let json = serde_json::to_string(&e).unwrap_or_default();
        assert!(json.contains("\"kind\":\"privileged\""));
        assert!(!json.contains("yAnz5TF"), "{json}");
    }
}
