pub mod mysql;
pub mod sqlserver;

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use qp_core::{
    AppError, AppResult, ConnectionTestResult, DbDialect, ResolvedCredentials, SslMode,
};
use sqlx::postgres::{PgConnectOptions, PgPoolOptions, PgSslMode};
use sqlx::{Connection, MySqlPool, PgConnection, PgPool, Row};
use tracing::{debug, warn};

pub use mysql::MysqlDriver;
pub use sqlserver::{SqlServerDriver, SqlServerEndpoint};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// Active database pool/endpoint handle abstracted by dialect.
#[derive(Debug, Clone)]
pub enum DriverConnection {
    Postgres(PgPool),
    Mysql(MySqlPool),
    SqlServer(Arc<SqlServerEndpoint>),
}

impl DriverConnection {
    pub fn dialect(&self) -> DbDialect {
        match self {
            Self::Postgres(_) => DbDialect::Postgres,
            Self::Mysql(_) => DbDialect::Mysql,
            Self::SqlServer(_) => DbDialect::SqlServer,
        }
    }

    pub async fn close(&self) {
        match self {
            Self::Postgres(pool) => pool.close().await,
            Self::Mysql(pool) => pool.close().await,
            Self::SqlServer(_) => {}
        }
    }
}

/// Common interface implemented by every database dialect driver.
#[async_trait]
pub trait DatabaseDriver: Send + Sync {
    fn dialect(&self) -> DbDialect;
    async fn test_connection(&self, creds: &ResolvedCredentials) -> AppResult<ConnectionTestResult>;
    async fn connect(
        &self,
        creds: &ResolvedCredentials,
    ) -> AppResult<(DriverConnection, Option<String>)>;
}

/// PostgreSQL driver backed by `sqlx`.
#[derive(Debug, Default, Clone)]
pub struct PostgresDriver;

impl PostgresDriver {
    pub fn new() -> Self {
        Self
    }

    fn build_connect_options(creds: &ResolvedCredentials) -> PgConnectOptions {
        let ssl_mode = match creds.config.ssl_mode {
            SslMode::Disable => PgSslMode::Disable,
            SslMode::Prefer => PgSslMode::Prefer,
            SslMode::Require => PgSslMode::Require,
        };

        PgConnectOptions::new()
            .host(&creds.config.host)
            .port(creds.config.port)
            .database(&creds.config.database_name)
            .username(&creds.config.username)
            .password(&creds.password)
            .ssl_mode(ssl_mode)
            .application_name("Query Pilot")
    }
}

#[async_trait]
impl DatabaseDriver for PostgresDriver {
    fn dialect(&self) -> DbDialect {
        DbDialect::Postgres
    }

    async fn test_connection(&self, creds: &ResolvedCredentials) -> AppResult<ConnectionTestResult> {
        let start = Instant::now();
        let options = Self::build_connect_options(creds);

        debug!(
            host = %creds.config.host,
            port = creds.config.port,
            database = %creds.config.database_name,
            "testing PostgreSQL connection"
        );

        let mut conn = tokio::time::timeout(CONNECT_TIMEOUT, PgConnection::connect_with(&options))
            .await
            .map_err(|_| {
                AppError::Timeout(format!(
                    "PostgreSQL connection timed out after {}s",
                    CONNECT_TIMEOUT.as_secs()
                ))
            })?
            .map_err(|err| map_sqlx_error(err, &creds.password))?;

        let row = sqlx::query("SELECT version() AS version")
            .fetch_one(&mut conn)
            .await
            .map_err(|err| map_sqlx_error(err, &creds.password))?;

        let version: String = row.try_get("version").unwrap_or_default();
        let _ = conn.close().await;

        let latency_ms = start.elapsed().as_millis() as u64;
        Ok(ConnectionTestResult {
            success: true,
            latency_ms,
            server_version: Some(version),
            message: "PostgreSQL connection succeeded".to_string(),
        })
    }

    async fn connect(
        &self,
        creds: &ResolvedCredentials,
    ) -> AppResult<(DriverConnection, Option<String>)> {
        let options = Self::build_connect_options(creds);
        let read_only = creds.config.read_only;

        debug!(
            connection_id = %creds.config.id,
            host = %creds.config.host,
            port = creds.config.port,
            database = %creds.config.database_name,
            read_only,
            "opening PostgreSQL connection pool"
        );

        let pool = PgPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(CONNECT_TIMEOUT)
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    if read_only {
                        sqlx::query("SET default_transaction_read_only = on")
                            .execute(conn)
                            .await?;
                    }
                    Ok(())
                })
            })
            .connect_with(options)
            .await
            .map_err(|err| map_sqlx_error(err, &creds.password))?;

        let version_row = sqlx::query("SELECT version() AS version")
            .fetch_optional(&pool)
            .await
            .map_err(|err| map_sqlx_error(err, &creds.password))?;

        let server_version = version_row.and_then(|row| row.try_get::<String, _>("version").ok());

        Ok((DriverConnection::Postgres(pool), server_version))
    }
}

fn map_sqlx_error(err: sqlx::Error, secret: &str) -> AppError {
    let raw = err.to_string();
    let sanitized = if secret.is_empty() {
        raw
    } else {
        raw.replace(secret, "[REDACTED]")
    };

    if let sqlx::Error::Database(db_err) = &err {
        if let Some(code) = db_err.code() {
            if code == "28P01" || code == "28000" {
                warn!(code = %code, "database authentication failed");
                return AppError::AuthenticationFailed(sanitized);
            }
        }
    }

    match err {
        sqlx::Error::PoolTimedOut => AppError::Timeout(sanitized),
        _ => AppError::ConnectionFailed(sanitized),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use qp_core::ConnectionConfig;
    use uuid::Uuid;

    #[test]
    fn postgres_options_redact_debug_credentials() {
        let now = Utc::now();
        let creds = ResolvedCredentials {
            config: ConnectionConfig {
                id: Uuid::new_v4(),
                name: "Test".into(),
                dialect: DbDialect::Postgres,
                host: "127.0.0.1".into(),
                port: 5432,
                database_name: "postgres".into(),
                username: "postgres".into(),
                ssl_mode: SslMode::Prefer,
                read_only: true,
                created_at: now,
                updated_at: now,
            },
            password: "ultra_secret_password".into(),
        };

        let dbg = format!("{creds:?}");
        assert!(!dbg.contains("ultra_secret_password"));
        assert!(dbg.contains("[REDACTED]"));
    }

    /// Integration test that runs when `QUERY_PILOT_TEST_PG_HOST` is set.
    #[tokio::test]
    async fn postgres_live_connection_test_if_configured() {
        let Ok(host) = std::env::var("QUERY_PILOT_TEST_PG_HOST") else {
            return;
        };
        let port = std::env::var("QUERY_PILOT_TEST_PG_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(5432);
        let database_name =
            std::env::var("QUERY_PILOT_TEST_PG_DB").unwrap_or_else(|_| "postgres".into());
        let username =
            std::env::var("QUERY_PILOT_TEST_PG_USER").unwrap_or_else(|_| "postgres".into());
        let password = std::env::var("QUERY_PILOT_TEST_PG_PASSWORD").unwrap_or_default();

        let now = Utc::now();
        let creds = ResolvedCredentials {
            config: ConnectionConfig {
                id: Uuid::new_v4(),
                name: "Live PG".into(),
                dialect: DbDialect::Postgres,
                host,
                port,
                database_name,
                username,
                ssl_mode: SslMode::Prefer,
                read_only: true,
                created_at: now,
                updated_at: now,
            },
            password,
        };

        let driver = PostgresDriver::new();
        let res = driver.test_connection(&creds).await.unwrap();
        assert!(res.success);
        assert!(res.server_version.is_some());
    }
}
