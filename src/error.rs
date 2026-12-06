// Mine — Typed application errors for finance operations

use std::fmt;

/// Result alias used across validation and persistence helpers.
pub type AppResult<T> = Result<T, AppError>;

/// Domain-focused error type. UI maps these to status-bar messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    Validation(String),
    NotFound { entity: &'static str, id: i64 },
    Conflict(String),
    Database(String),
    Io(String),
    Export(String),
    Parse { field: &'static str, detail: String },
    Invariant(String),
}

impl AppError {
    pub fn validation(msg: impl Into<String>) -> Self {
        Self::Validation(msg.into())
    }

    pub fn not_found(entity: &'static str, id: i64) -> Self {
        Self::NotFound { entity, id }
    }

    pub fn conflict(msg: impl Into<String>) -> Self {
        Self::Conflict(msg.into())
    }

    pub fn database(msg: impl Into<String>) -> Self {
        Self::Database(msg.into())
    }

    pub fn io(msg: impl Into<String>) -> Self {
        Self::Io(msg.into())
    }

    pub fn export(msg: impl Into<String>) -> Self {
        Self::Export(msg.into())
    }

    pub fn parse(field: &'static str, detail: impl Into<String>) -> Self {
        Self::Parse {
            field,
            detail: detail.into(),
        }
    }

    pub fn invariant(msg: impl Into<String>) -> Self {
        Self::Invariant(msg.into())
    }

    /// Short English message suitable for the XP status bar.
    pub fn user_message(&self) -> String {
        match self {
            Self::Validation(m) => m.clone(),
            Self::NotFound { entity, id } => format!("{entity} #{id} was not found."),
            Self::Conflict(m) => m.clone(),
            Self::Database(m) => format!("Database error: {m}"),
            Self::Io(m) => format!("File error: {m}"),
            Self::Export(m) => format!("Export failed: {m}"),
            Self::Parse { field, detail } => format!("Invalid {field}: {detail}"),
            Self::Invariant(m) => format!("Internal error: {m}"),
        }
    }

    pub fn is_validation(&self) -> bool {
        matches!(self, Self::Validation(_) | Self::Parse { .. })
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.user_message())
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(value: rusqlite::Error) -> Self {
        match value {
            rusqlite::Error::QueryReturnedNoRows => {
                Self::NotFound {
                    entity: "record",
                    id: 0,
                }
            }
            rusqlite::Error::SqliteFailure(code, Some(msg))
                if code.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Self::Conflict(msg)
            }
            other => Self::Database(other.to_string()),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.to_string())
    }
}

impl From<anyhow::Error> for AppError {
    fn from(value: anyhow::Error) -> Self {
        Self::Database(value.to_string())
    }
}

impl From<csv::Error> for AppError {
    fn from(value: csv::Error) -> Self {
        Self::Export(value.to_string())
    }
}

/// Convert an `anyhow::Result` while preserving context text.
pub fn from_anyhow<T>(result: anyhow::Result<T>) -> AppResult<T> {
    result.map_err(AppError::from)
}

/// Map optional row into NotFound.
pub fn require_some<T>(value: Option<T>, entity: &'static str, id: i64) -> AppResult<T> {
    value.ok_or_else(|| AppError::not_found(entity, id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_message_validation() {
        let err = AppError::validation("Amount must be positive.");
        assert!(err.user_message().contains("positive"));
        assert!(err.is_validation());
    }

    #[test]
    fn user_message_not_found() {
        let err = AppError::not_found("transaction", 42);
        assert_eq!(err.user_message(), "transaction #42 was not found.");
    }

    #[test]
    fn parse_message_includes_field() {
        let err = AppError::parse("date", "expected YYYY-MM-DD");
        assert!(err.user_message().contains("date"));
        assert!(err.is_validation());
    }

    #[test]
    fn display_matches_user_message() {
        let err = AppError::conflict("Name already exists");
        assert_eq!(err.to_string(), err.user_message());
    }

    #[test]
    fn require_some_ok() {
        let v = require_some(Some(7i64), "account", 1).unwrap();
        assert_eq!(v, 7);
    }

    #[test]
    fn require_some_err() {
        let err = require_some::<i64>(None, "account", 9).unwrap_err();
        assert!(matches!(err, AppError::NotFound { id: 9, .. }));
    }
}
