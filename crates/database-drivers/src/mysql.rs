use std::time::{Duration, Instant};

use async_trait::async_trait;
use qp_core::{
    AppError, AppResult, ConnectionTestResult, DbDialect, ResolvedCredentials, SslMode,
};
use sqlx::mysql::{MySqlConnectOptions, MySqlPoolOptions, MySqlSslMode};
use sqlx::{Connection, MySqlConnection, MySqlPool, Row};
use tracing::debug;

use crate::{DatabaseDriver, DriverConnection};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// MySQL driver backed by `sqlx`.
#[derive(Debug, Default, Clone)]
pub struct MysqlDriver;

impl MysqlDriver {
    pub fn new() -> Self {
        Self
    }

    fn build_options(creds: &ResolvedCredentials) -> MySqlConnectOptions {
        let ssl_mode = match creds.config.ssl_mode {
            SslMode::Disable => MySqlSslMode::Disabled,
            SslMode::Prefer => MySqlSslMode::Preferred,
            SslMode::Require => MySqlSslMode::Required,
        };

        MySqlConnectOptions::new()
            .host(&creds.config.host)
            .port(creds.config.port)
            .database(&creds.config.database_name)
            .username(&creds.config.username)
            .password(&creds.password)
            .ssl_mode(ssl_mode)
    }
}

#[async_trait]
impl DatabaseDriver for MysqlDriver {
    fn dialect(&self) -> DbDialect {
        DbDialect::Mysql
    }

    async fn test_connection(&self, creds: &ResolvedCredentials) -> AppResult<ConnectionTestResult> {
        let start = Instant::now();
        let options = Self::build_options(creds);

        debug!(
            host = %creds.config.host,
            port = creds.config.port,
            database = %creds.config.database_name,
            "testing MySQL connection"
        );

        let mut conn =
            tokio::time::timeout(CONNECT_TIMEOUT, MySqlConnection::connect_with(&options))
                .await
                .map_err(|_| {
                    AppError::Timeout(format!(
                        "MySQL connection timed out after {}s",
                        CONNECT_TIMEOUT.as_secs()
                    ))
                })?
                .map_err(|e| map_mysql_error(e, &creds.password))?;

        let row = sqlx::query("SELECT VERSION() AS version")
            .fetch_one(&mut conn)
            .await
            .map_err(|e| map_mysql_error(e, &creds.password))?;

        let version: String = row.try_get("version").unwrap_or_default();
        let _ = conn.close().await;

        Ok(ConnectionTestResult {
            success: true,
            latency_ms: start.elapsed().as_millis() as u64,
            server_version: Some(version),
            message: "MySQL connection succeeded".to_string(),
        })
    }

    async fn connect(
        &self,
        creds: &ResolvedCredentials,
    ) -> AppResult<(DriverConnection, Option<String>)> {
        let options = Self::build_options(creds);
        let read_only = creds.config.read_only;

        let pool: MySqlPool = MySqlPoolOptions::new()
            .max_connections(5)
            .acquire_timeout(CONNECT_TIMEOUT)
            .after_connect(move |conn, _meta| {
                Box::pin(async move {
                    if read_only {
                        sqlx::query("SET SESSION TRANSACTION READ ONLY")
                            .execute(conn)
                            .await?;
                    }
                    Ok(())
                })
            })
            .connect_with(options)
            .await
            .map_err(|e| map_mysql_error(e, &creds.password))?;

        let version_row = sqlx::query("SELECT VERSION() AS version")
            .fetch_optional(&pool)
            .await
            .map_err(|e| map_mysql_error(e, &creds.password))?;

        let server_version = version_row.and_then(|r| r.try_get::<String, _>("version").ok());
        Ok((DriverConnection::Mysql(pool), server_version))
    }
}

fn map_mysql_error(err: sqlx::Error, secret: &str) -> AppError {
    let raw = err.to_string();
    let sanitized = if secret.is_empty() {
        raw
    } else {
        raw.replace(secret, "[REDACTED]")
    };
    match err {
        sqlx::Error::PoolTimedOut => AppError::Timeout(sanitized),
        _ => AppError::ConnectionFailed(sanitized),
    }
}
