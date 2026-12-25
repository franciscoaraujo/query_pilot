use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use qp_core::{
    AppError, AppResult, ConnectionTestResult, DbDialect, ResolvedCredentials, SslMode,
};
use tiberius::{AuthMethod, Client, Config, EncryptionLevel};
use tokio::net::TcpStream;
use tokio_util::compat::{Compat, TokioAsyncWriteCompatExt};
use tracing::debug;

use crate::{DatabaseDriver, DriverConnection};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub type TdsClient = Client<Compat<TcpStream>>;

/// Reusable SQL Server connection specification for opening TDS sessions.
#[derive(Debug, Clone)]
pub struct SqlServerEndpoint {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub password: String,
    pub ssl_mode: SslMode,
    pub read_only: bool,
}

impl SqlServerEndpoint {
    pub fn from_creds(creds: &ResolvedCredentials) -> Self {
        Self {
            host: creds.config.host.clone(),
            port: creds.config.port,
            database: creds.config.database_name.clone(),
            username: creds.config.username.clone(),
            password: creds.password.clone(),
            ssl_mode: creds.config.ssl_mode,
            read_only: creds.config.read_only,
        }
    }

    pub async fn open_client(&self) -> AppResult<TdsClient> {
        let mut config = Config::new();
        config.host(&self.host);
        config.port(self.port);
        config.database(&self.database);
        config.authentication(AuthMethod::sql_server(&self.username, &self.password));

        match self.ssl_mode {
            SslMode::Disable => config.encryption(EncryptionLevel::NotSupported),
            SslMode::Prefer => {
                config.encryption(EncryptionLevel::On);
                config.trust_cert();
            }
            SslMode::Require => config.encryption(EncryptionLevel::Required),
        }

        let addr = format!("{}:{}", self.host, self.port);
        let tcp = tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(&addr))
            .await
            .map_err(|_| {
                AppError::Timeout(format!(
                    "SQL Server TCP connection timed out after {}s",
                    CONNECT_TIMEOUT.as_secs()
                ))
            })?
            .map_err(|e| AppError::ConnectionFailed(format!("TCP connect failed: {e}")))?;
        tcp.set_nodelay(true).ok();

        let client = tokio::time::timeout(CONNECT_TIMEOUT, Client::connect(config, tcp.compat_write()))
            .await
            .map_err(|_| {
                AppError::Timeout(format!(
                    "SQL Server TDS handshake timed out after {}s",
                    CONNECT_TIMEOUT.as_secs()
                ))
            })?
            .map_err(|e| map_tiberius_error(e, &self.password))?;

        Ok(client)
    }
}

/// SQL Server driver backed by `tiberius`.
#[derive(Debug, Default, Clone)]
pub struct SqlServerDriver;

impl SqlServerDriver {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl DatabaseDriver for SqlServerDriver {
    fn dialect(&self) -> DbDialect {
        DbDialect::SqlServer
    }

    async fn test_connection(&self, creds: &ResolvedCredentials) -> AppResult<ConnectionTestResult> {
        let start = Instant::now();
        let endpoint = SqlServerEndpoint::from_creds(creds);
        debug!(
            host = %endpoint.host,
            port = endpoint.port,
            database = %endpoint.database,
            "testing SQL Server connection"
        );

        let mut client = endpoint.open_client().await?;
        let row = client
            .query("SELECT @@VERSION AS version", &[])
            .await
            .map_err(|e| map_tiberius_error(e, &creds.password))?
            .into_row()
            .await
            .map_err(|e| map_tiberius_error(e, &creds.password))?;

        let version = row
            .and_then(|r| r.get::<&str, _>("version").map(String::from));

        Ok(ConnectionTestResult {
            success: true,
            latency_ms: start.elapsed().as_millis() as u64,
            server_version: version,
            message: "SQL Server connection succeeded".to_string(),
        })
    }

    async fn connect(
        &self,
        creds: &ResolvedCredentials,
    ) -> AppResult<(DriverConnection, Option<String>)> {
        let endpoint = Arc::new(SqlServerEndpoint::from_creds(creds));
        let mut client = endpoint.open_client().await?;

        let row = client
            .query("SELECT @@VERSION AS version", &[])
            .await
            .map_err(|e| map_tiberius_error(e, &creds.password))?
            .into_row()
            .await
            .map_err(|e| map_tiberius_error(e, &creds.password))?;

        let version = row
            .and_then(|r| r.get::<&str, _>("version").map(String::from));

        Ok((DriverConnection::SqlServer(endpoint), version))
    }
}

fn map_tiberius_error(err: tiberius::error::Error, secret: &str) -> AppError {
    let raw = err.to_string();
    let sanitized = if secret.is_empty() {
        raw
    } else {
        raw.replace(secret, "[REDACTED]")
    };
    AppError::ConnectionFailed(sanitized)
}
