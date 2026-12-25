use std::collections::HashMap;
use std::sync::RwLock;

use async_trait::async_trait;
use qp_core::{AppError, AppResult};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

const KEYRING_SERVICE: &str = "com.querypilot.desktop";

/// Abstraction for storing sensitive credentials (database passwords, API keys)
/// in the operating system's secure vault.
#[async_trait]
pub trait SecretStore: Send + Sync {
    async fn set_secret(&self, key: &str, secret: &str) -> AppResult<()>;
    async fn get_secret(&self, key: &str) -> AppResult<Option<String>>;
    async fn delete_secret(&self, key: &str) -> AppResult<()>;
    async fn has_secret(&self, key: &str) -> AppResult<bool> {
        Ok(self.get_secret(key).await?.is_some())
    }
}

/// Builds a namespaced secret key for a database connection password.
pub fn connection_secret_key(connection_id: &str) -> String {
    format!("db-connection:{connection_id}")
}

/// Builds a namespaced secret key for an AI provider API key.
pub fn ai_provider_secret_key(provider_id: &str) -> String {
    format!("ai-provider:{provider_id}")
}

/// OS Credential Manager backed secret store using `keyring`.
#[derive(Debug, Default)]
pub struct KeyringSecretStore;

impl KeyringSecretStore {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl SecretStore for KeyringSecretStore {
    async fn set_secret(&self, key: &str, secret: &str) -> AppResult<()> {
        let key = key.to_string();
        let secret = secret.to_string();
        tokio::task::spawn_blocking(move || {
            let entry = keyring::Entry::new(KEYRING_SERVICE, &key)
                .map_err(|e| AppError::SecretStore(format!("failed to open keyring entry: {e}")))?;
            entry
                .set_password(&secret)
                .map_err(|e| AppError::SecretStore(format!("failed to store secret: {e}")))
        })
        .await
        .map_err(|e| AppError::Internal(format!("keyring task panicked: {e}")))?
    }

    async fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        let key = key.to_string();
        tokio::task::spawn_blocking(move || {
            let entry = keyring::Entry::new(KEYRING_SERVICE, &key)
                .map_err(|e| AppError::SecretStore(format!("failed to open keyring entry: {e}")))?;
            match entry.get_password() {
                Ok(password) => Ok(Some(password)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(AppError::SecretStore(format!(
                    "failed to read secret: {e}"
                ))),
            }
        })
        .await
        .map_err(|e| AppError::Internal(format!("keyring task panicked: {e}")))?
    }

    async fn delete_secret(&self, key: &str) -> AppResult<()> {
        let key = key.to_string();
        tokio::task::spawn_blocking(move || {
            let entry = keyring::Entry::new(KEYRING_SERVICE, &key)
                .map_err(|e| AppError::SecretStore(format!("failed to open keyring entry: {e}")))?;
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(AppError::SecretStore(format!(
                    "failed to delete secret: {e}"
                ))),
            }
        })
        .await
        .map_err(|e| AppError::Internal(format!("keyring task panicked: {e}")))?
    }
}

/// Thread-safe in-memory secret store intended for unit and integration tests.
#[derive(Debug, Default)]
pub struct InMemorySecretStore {
    secrets: RwLock<HashMap<String, String>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl SecretStore for InMemorySecretStore {
    async fn set_secret(&self, key: &str, secret: &str) -> AppResult<()> {
        let mut guard = self
            .secrets
            .write()
            .map_err(|_| AppError::Internal("secret store lock poisoned".into()))?;
        guard.insert(key.to_string(), secret.to_string());
        Ok(())
    }

    async fn get_secret(&self, key: &str) -> AppResult<Option<String>> {
        let guard = self
            .secrets
            .read()
            .map_err(|_| AppError::Internal("secret store lock poisoned".into()))?;
        Ok(guard.get(key).cloned())
    }

    async fn delete_secret(&self, key: &str) -> AppResult<()> {
        let mut guard = self
            .secrets
            .write()
            .map_err(|_| AppError::Internal("secret store lock poisoned".into()))?;
        guard.remove(key);
        Ok(())
    }
}

/// Redacts credential patterns from strings before logging or returning to UI.
pub fn redact_sensitive_text(input: &str, secret: Option<&str>) -> String {
    let mut sanitized = input.to_string();
    if let Some(sec) = secret {
        if !sec.is_empty() {
            sanitized = sanitized.replace(sec, "[REDACTED]");
        }
    }
    sanitized
}

/// Validates SQL statements against connection read-only and destructive-command policies.
pub fn validate_sql_safety(
    sql: &str,
    read_only: bool,
    allow_destructive: bool,
) -> AppResult<()> {
    let trimmed = sql.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("SQL query cannot be empty".into()));
    }

    let statements = Parser::parse_sql(&PostgreSqlDialect {}, trimmed)
        .map_err(|e| AppError::Validation(format!("SQL syntax error: {e}")))?;

    if statements.is_empty() {
        return Err(AppError::Validation("No SQL statement found".into()));
    }

    for stmt in &statements {
        let is_safe_read = matches!(
            stmt,
            Statement::Query(_)
                | Statement::Explain { .. }
                | Statement::ShowVariable { .. }
                | Statement::ShowTables { .. }
                | Statement::ShowColumns { .. }
        );

        if read_only && !is_safe_read {
            return Err(AppError::SecurityViolation(
                "Connection is read-only: only SELECT, EXPLAIN, and SHOW queries are permitted."
                    .into(),
            ));
        }

        if !allow_destructive && !is_safe_read {
            return Err(AppError::SecurityViolation(
                "Destructive or write SQL statements are blocked by default. Enable explicit permission to run them."
                    .into(),
            ));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn in_memory_secret_store_crud() {
        let store = InMemorySecretStore::new();
        let key = connection_secret_key("conn-1");

        assert!(!store.has_secret(&key).await.unwrap());
        assert_eq!(store.get_secret(&key).await.unwrap(), None);

        store.set_secret(&key, "s3cr3t").await.unwrap();
        assert!(store.has_secret(&key).await.unwrap());
        assert_eq!(store.get_secret(&key).await.unwrap().as_deref(), Some("s3cr3t"));

        store.delete_secret(&key).await.unwrap();
        assert!(!store.has_secret(&key).await.unwrap());
    }

    #[test]
    fn redact_sensitive_text_hides_secret() {
        let msg = "connection error for password my_secret_123 on localhost";
        let redacted = redact_sensitive_text(msg, Some("my_secret_123"));
        assert!(!redacted.contains("my_secret_123"));
        assert!(redacted.contains("[REDACTED]"));
    }

    #[test]
    fn sql_safety_blocks_destructive_and_allows_select() {
        assert!(validate_sql_safety("SELECT * FROM users", true, false).is_ok());
        assert!(validate_sql_safety("EXPLAIN SELECT * FROM users", true, false).is_ok());

        let drop_err = validate_sql_safety("DROP TABLE users", true, false).unwrap_err();
        assert!(matches!(drop_err, AppError::SecurityViolation(_)));

        let del_err = validate_sql_safety("DELETE FROM users", false, false).unwrap_err();
        assert!(matches!(del_err, AppError::SecurityViolation(_)));

        // Allowed only when connection is not read-only AND destructive permission is explicit.
        assert!(validate_sql_safety("DELETE FROM users WHERE id = 1", false, true).is_ok());
    }
}
