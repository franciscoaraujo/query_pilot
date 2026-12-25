use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use qp_core::{
    AppError, AppResult, ConnectionConfig, ConnectionSessionInfo, ConnectionSummary,
    ConnectionTestResult, DbDialect, ResolvedCredentials, SaveConnectionInput, TestConnectionInput,
};
use qp_database_drivers::{
    DatabaseDriver, DriverConnection, MysqlDriver, PostgresDriver, SqlServerDriver,
};
use qp_local_storage::SqliteStorage;
use qp_security_engine::{connection_secret_key, SecretStore};
use tokio::sync::RwLock;
use tracing::{info, warn};
use uuid::Uuid;

struct ActiveSession {
    info: ConnectionSessionInfo,
    pool: DriverConnection,
}

/// Coordinates persisted connections, OS keyring secrets, and live database pools.
pub struct ConnectionManager {
    storage: SqliteStorage,
    secrets: Arc<dyn SecretStore>,
    postgres: PostgresDriver,
    mysql: MysqlDriver,
    sql_server: SqlServerDriver,
    active: RwLock<HashMap<Uuid, ActiveSession>>,
}

impl ConnectionManager {
    pub fn new(storage: SqliteStorage, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            storage,
            secrets,
            postgres: PostgresDriver::new(),
            mysql: MysqlDriver::new(),
            sql_server: SqlServerDriver::new(),
            active: RwLock::new(HashMap::new()),
        }
    }

    pub async fn list_connections(&self) -> AppResult<Vec<ConnectionSummary>> {
        let configs = self.storage.list_connections().await?;
        let active_guard = self.active.read().await;

        let mut summaries = Vec::with_capacity(configs.len());
        for config in configs {
            let key = connection_secret_key(&config.id.to_string());
            let has_stored_password = self.secrets.has_secret(&key).await.unwrap_or(false);
            let is_connected = active_guard.contains_key(&config.id);
            summaries.push(to_summary(config, is_connected, has_stored_password));
        }

        Ok(summaries)
    }

    pub async fn save_connection(&self, input: SaveConnectionInput) -> AppResult<ConnectionSummary> {
        validate_connection_fields(
            &input.name,
            &input.host,
            input.port,
            &input.database_name,
            &input.username,
        )?;
        ensure_supported_dialect(input.dialect)?;

        let now = Utc::now();
        let (id, created_at) = match input.id {
            Some(existing_id) => {
                let existing = self.storage.get_connection(existing_id).await?;
                let created = existing.map(|c| c.created_at).unwrap_or(now);
                (existing_id, created)
            }
            None => (Uuid::new_v4(), now),
        };

        let config = ConnectionConfig {
            id,
            name: input.name.trim().to_string(),
            dialect: input.dialect,
            host: input.host.trim().to_string(),
            port: input.port,
            database_name: input.database_name.trim().to_string(),
            username: input.username.trim().to_string(),
            ssl_mode: input.ssl_mode,
            read_only: input.read_only,
            created_at,
            updated_at: now,
        };

        self.storage.upsert_connection(&config).await?;

        let secret_key = connection_secret_key(&config.id.to_string());
        if let Some(password) = input.password {
            if !password.is_empty() {
                self.secrets.set_secret(&secret_key, &password).await?;
            }
        }

        let has_stored_password = self.secrets.has_secret(&secret_key).await.unwrap_or(false);
        let is_connected = self.active.read().await.contains_key(&config.id);

        info!(connection_id = %config.id, name = %config.name, "saved database connection");
        Ok(to_summary(config, is_connected, has_stored_password))
    }

    pub async fn delete_connection(&self, connection_id: Uuid) -> AppResult<()> {
        if self.active.read().await.contains_key(&connection_id) {
            self.disconnect(connection_id).await?;
        }

        let deleted = self.storage.delete_connection(connection_id).await?;
        if !deleted {
            return Err(AppError::NotFound(format!(
                "connection {connection_id} not found"
            )));
        }

        let secret_key = connection_secret_key(&connection_id.to_string());
        if let Err(err) = self.secrets.delete_secret(&secret_key).await {
            warn!(connection_id = %connection_id, error = %err, "failed to remove stored secret");
        }

        info!(connection_id = %connection_id, "deleted database connection");
        Ok(())
    }

    pub async fn test_connection(
        &self,
        input: TestConnectionInput,
    ) -> AppResult<ConnectionTestResult> {
        validate_connection_fields(
            "test",
            &input.host,
            input.port,
            &input.database_name,
            &input.username,
        )?;
        ensure_supported_dialect(input.dialect)?;

        let password = match input.password {
            Some(pw) if !pw.is_empty() => pw,
            _ => {
                if let Some(conn_id) = input.connection_id {
                    let key = connection_secret_key(&conn_id.to_string());
                    self.secrets.get_secret(&key).await?.unwrap_or_default()
                } else {
                    String::new()
                }
            }
        };

        let now = Utc::now();
        let creds = ResolvedCredentials {
            config: ConnectionConfig {
                id: input.connection_id.unwrap_or_else(Uuid::new_v4),
                name: "Connection Test".to_string(),
                dialect: input.dialect,
                host: input.host.trim().to_string(),
                port: input.port,
                database_name: input.database_name.trim().to_string(),
                username: input.username.trim().to_string(),
                ssl_mode: input.ssl_mode,
                read_only: true,
                created_at: now,
                updated_at: now,
            },
            password,
        };

        self.driver_for(creds.config.dialect)?
            .test_connection(&creds)
            .await
    }

    pub async fn connect(&self, connection_id: Uuid) -> AppResult<ConnectionSessionInfo> {
        if let Some(existing) = self.active.read().await.get(&connection_id) {
            return Ok(existing.info.clone());
        }

        let config = self
            .storage
            .get_connection(connection_id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("connection {connection_id} not found")))?;

        ensure_supported_dialect(config.dialect)?;

        let secret_key = connection_secret_key(&connection_id.to_string());
        let password = self.secrets.get_secret(&secret_key).await?.unwrap_or_default();

        let creds = ResolvedCredentials {
            config: config.clone(),
            password,
        };

        let (pool, server_version) = self.driver_for(config.dialect)?.connect(&creds).await?;

        let info = ConnectionSessionInfo {
            connection_id: config.id,
            name: config.name,
            dialect: config.dialect,
            database_name: config.database_name,
            read_only: config.read_only,
            server_version,
            connected_at: Utc::now(),
        };

        self.active.write().await.insert(
            connection_id,
            ActiveSession {
                info: info.clone(),
                pool,
            },
        );

        info!(connection_id = %connection_id, "database connection established");
        Ok(info)
    }

    pub async fn disconnect(&self, connection_id: Uuid) -> AppResult<()> {
        let session = self.active.write().await.remove(&connection_id);
        if let Some(session) = session {
            session.pool.close().await;
            info!(connection_id = %connection_id, "database connection closed");
        }
        Ok(())
    }

    pub async fn active_sessions(&self) -> Vec<ConnectionSessionInfo> {
        self.active
            .read()
            .await
            .values()
            .map(|s| s.info.clone())
            .collect()
    }

    /// Returns a cloned driver pool handle for an active connection.
    pub async fn get_driver_connection(&self, connection_id: Uuid) -> AppResult<DriverConnection> {
        self.active
            .read()
            .await
            .get(&connection_id)
            .map(|s| s.pool.clone())
            .ok_or_else(|| {
                AppError::ConnectionFailed(format!(
                    "connection {connection_id} is not connected"
                ))
            })
    }

    /// Returns active session metadata for a connected database.
    pub async fn get_session_info(&self, connection_id: Uuid) -> AppResult<ConnectionSessionInfo> {
        self.active
            .read()
            .await
            .get(&connection_id)
            .map(|s| s.info.clone())
            .ok_or_else(|| {
                AppError::ConnectionFailed(format!(
                    "connection {connection_id} is not connected"
                ))
            })
    }

    fn driver_for(&self, dialect: DbDialect) -> AppResult<&dyn DatabaseDriver> {
        match dialect {
            DbDialect::Postgres => Ok(&self.postgres),
            DbDialect::Mysql => Ok(&self.mysql),
            DbDialect::SqlServer => Ok(&self.sql_server),
            DbDialect::Oracle => Err(AppError::UnsupportedDialect(
                "Oracle driver requires Oracle Instant Client (OCI) native libraries; see docs/adr/001-oracle-driver.md".into(),
            )),
        }
    }
}

fn ensure_supported_dialect(dialect: DbDialect) -> AppResult<()> {
    match dialect {
        DbDialect::Postgres | DbDialect::Mysql | DbDialect::SqlServer => Ok(()),
        DbDialect::Oracle => Err(AppError::UnsupportedDialect(
            "Oracle driver requires Oracle Instant Client (OCI) native libraries; see docs/adr/001-oracle-driver.md".into(),
        )),
    }
}

fn validate_connection_fields(
    name: &str,
    host: &str,
    port: u16,
    database_name: &str,
    username: &str,
) -> AppResult<()> {
    if name.trim().is_empty() {
        return Err(AppError::Validation("connection name is required".into()));
    }
    if host.trim().is_empty() {
        return Err(AppError::Validation("host is required".into()));
    }
    if port == 0 {
        return Err(AppError::Validation("port must be greater than 0".into()));
    }
    if database_name.trim().is_empty() {
        return Err(AppError::Validation("database name is required".into()));
    }
    if username.trim().is_empty() {
        return Err(AppError::Validation("username is required".into()));
    }
    Ok(())
}

fn to_summary(
    config: ConnectionConfig,
    is_connected: bool,
    has_stored_password: bool,
) -> ConnectionSummary {
    let created_at: DateTime<Utc> = config.created_at;
    let updated_at: DateTime<Utc> = config.updated_at;
    ConnectionSummary {
        id: config.id,
        name: config.name,
        dialect: config.dialect,
        host: config.host,
        port: config.port,
        database_name: config.database_name,
        username: config.username,
        ssl_mode: config.ssl_mode,
        read_only: config.read_only,
        is_connected,
        has_stored_password,
        created_at,
        updated_at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qp_core::SslMode;
    use qp_security_engine::InMemorySecretStore;

    async fn setup_manager() -> ConnectionManager {
        let storage = SqliteStorage::in_memory().await.unwrap();
        let secrets = Arc::new(InMemorySecretStore::new());
        ConnectionManager::new(storage, secrets)
    }

    #[tokio::test]
    async fn save_update_preserves_password_and_delete_cleans_up() {
        let manager = setup_manager().await;

        let saved = manager
            .save_connection(SaveConnectionInput {
                id: None,
                name: "Primary PG".into(),
                dialect: DbDialect::Postgres,
                host: "localhost".into(),
                port: 5432,
                database_name: "app".into(),
                username: "postgres".into(),
                password: Some("secret123".into()),
                ssl_mode: SslMode::Prefer,
                read_only: true,
            })
            .await
            .unwrap();

        assert!(saved.has_stored_password);
        assert!(!saved.is_connected);
        assert!(saved.read_only);

        // Update without re-sending password: stored secret must remain intact.
        let updated = manager
            .save_connection(SaveConnectionInput {
                id: Some(saved.id),
                name: "Primary PG Renamed".into(),
                dialect: DbDialect::Postgres,
                host: "127.0.0.1".into(),
                port: 5432,
                database_name: "app".into(),
                username: "postgres".into(),
                password: None,
                ssl_mode: SslMode::Prefer,
                read_only: true,
            })
            .await
            .unwrap();

        assert_eq!(updated.name, "Primary PG Renamed");
        assert!(updated.has_stored_password);

        manager.delete_connection(saved.id).await.unwrap();
        assert!(manager.list_connections().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn rejects_invalid_fields_and_unsupported_dialects() {
        let manager = setup_manager().await;

        let err = manager
            .save_connection(SaveConnectionInput {
                id: None,
                name: "   ".into(),
                dialect: DbDialect::Postgres,
                host: "localhost".into(),
                port: 5432,
                database_name: "app".into(),
                username: "postgres".into(),
                password: None,
                ssl_mode: SslMode::Prefer,
                read_only: true,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::Validation(_)));

        let err = manager
            .save_connection(SaveConnectionInput {
                id: None,
                name: "Oracle".into(),
                dialect: DbDialect::Oracle,
                host: "localhost".into(),
                port: 1521,
                database_name: "ORCL".into(),
                username: "system".into(),
                password: None,
                ssl_mode: SslMode::Prefer,
                read_only: true,
            })
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::UnsupportedDialect(_)));
    }
}
