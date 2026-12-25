use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Supported database dialects in architectural order of implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DbDialect {
    Postgres,
    Mysql,
    SqlServer,
    Oracle,
}

impl DbDialect {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::SqlServer => "sql_server",
            Self::Oracle => "oracle",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "postgres" => Some(Self::Postgres),
            "mysql" => Some(Self::Mysql),
            "sql_server" | "sqlServer" => Some(Self::SqlServer),
            "oracle" => Some(Self::Oracle),
            _ => None,
        }
    }

    pub fn default_port(&self) -> u16 {
        match self {
            Self::Postgres => 5432,
            Self::Mysql => 3306,
            Self::SqlServer => 1433,
            Self::Oracle => 1521,
        }
    }
}

/// TLS/SSL mode for database connections.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SslMode {
    Disable,
    #[default]
    Prefer,
    Require,
}

impl SslMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Disable => "disable",
            Self::Prefer => "prefer",
            Self::Require => "require",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "disable" => Some(Self::Disable),
            "prefer" => Some(Self::Prefer),
            "require" => Some(Self::Require),
            _ => None,
        }
    }
}

/// Persisted connection metadata (never contains passwords or secrets).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionConfig {
    pub id: Uuid,
    pub name: String,
    pub dialect: DbDialect,
    pub host: String,
    pub port: u16,
    pub database_name: String,
    pub username: String,
    pub ssl_mode: SslMode,
    pub read_only: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Connection summary exposed to the frontend Explorer.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSummary {
    pub id: Uuid,
    pub name: String,
    pub dialect: DbDialect,
    pub host: String,
    pub port: u16,
    pub database_name: String,
    pub username: String,
    pub ssl_mode: SslMode,
    pub read_only: bool,
    pub is_connected: bool,
    pub has_stored_password: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Input payload for creating or updating a connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveConnectionInput {
    pub id: Option<Uuid>,
    pub name: String,
    pub dialect: DbDialect,
    pub host: String,
    pub port: u16,
    pub database_name: String,
    pub username: String,
    /// Optional on update: if None, preserves the existing secret in the OS keyring.
    pub password: Option<String>,
    pub ssl_mode: SslMode,
    pub read_only: bool,
}

/// Input payload for testing a connection before or after saving.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestConnectionInput {
    pub connection_id: Option<Uuid>,
    pub dialect: DbDialect,
    pub host: String,
    pub port: u16,
    pub database_name: String,
    pub username: String,
    /// Optional when `connection_id` is provided and password is already in the OS keyring.
    pub password: Option<String>,
    pub ssl_mode: SslMode,
}

/// Result returned after testing a database connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionTestResult {
    pub success: bool,
    pub latency_ms: u64,
    pub server_version: Option<String>,
    pub message: String,
}

/// Active session details returned upon connecting.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSessionInfo {
    pub connection_id: Uuid,
    pub name: String,
    pub dialect: DbDialect,
    pub database_name: String,
    pub read_only: bool,
    pub server_version: Option<String>,
    pub connected_at: DateTime<Utc>,
}

/// Resolved connection credentials passed only inside backend memory to drivers.
#[derive(Clone)]
pub struct ResolvedCredentials {
    pub config: ConnectionConfig,
    pub password: String,
}

impl std::fmt::Debug for ResolvedCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolvedCredentials")
            .field("config", &self.config)
            .field("password", &"[REDACTED]")
            .finish()
    }
}
