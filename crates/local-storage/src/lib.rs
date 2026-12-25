use std::path::Path;
use std::str::FromStr;

use chrono::{DateTime, Utc};
use qp_core::{
    AiProviderConfig, AiProviderKind, AppError, AppResult, CanvasLayout, ConnectionConfig,
    DbDialect, HistoryFilter, QueryHistoryEntry, QueryStatus, SslMode,
};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

/// Local SQLite persistence for connections metadata, preferences, and future history/layouts.
#[derive(Debug, Clone)]
pub struct SqliteStorage {
    pool: SqlitePool,
}

impl SqliteStorage {
    /// Opens or creates a SQLite database at the specified file path and runs schema initialization.
    pub async fn open(db_path: &Path) -> AppResult<Self> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                AppError::Storage(format!("failed to create storage directory: {e}"))
            })?;
        }

        let options = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display()))
            .map_err(|e| AppError::Storage(format!("invalid sqlite path: {e}")))?
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await
            .map_err(|e| AppError::Storage(format!("failed to open local sqlite db: {e}")))?;

        let storage = Self { pool };
        storage.init_schema().await?;
        Ok(storage)
    }

    /// Creates an in-memory SQLite instance for automated tests.
    pub async fn in_memory() -> AppResult<Self> {
        let options = SqliteConnectOptions::from_str("sqlite::memory:")
            .map_err(|e| AppError::Storage(format!("invalid memory sqlite options: {e}")))?;

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(|e| AppError::Storage(format!("failed to open in-memory sqlite: {e}")))?;

        let storage = Self { pool };
        storage.init_schema().await?;
        Ok(storage)
    }

    async fn init_schema(&self) -> AppResult<()> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS connections (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                dialect TEXT NOT NULL,
                host TEXT NOT NULL,
                port INTEGER NOT NULL,
                database_name TEXT NOT NULL,
                username TEXT NOT NULL,
                ssl_mode TEXT NOT NULL,
                read_only INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to initialize connections table: {e}")))?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS app_preferences (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to initialize preferences table: {e}")))?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS canvas_layouts (
                connection_id TEXT PRIMARY KEY NOT NULL,
                layout_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| {
            AppError::Storage(format!("failed to initialize canvas_layouts table: {e}"))
        })?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS query_history (
                id TEXT PRIMARY KEY NOT NULL,
                connection_id TEXT NOT NULL,
                connection_name TEXT NOT NULL,
                sql TEXT NOT NULL,
                executed_at TEXT NOT NULL,
                duration_ms INTEGER NOT NULL,
                status TEXT NOT NULL,
                row_count INTEGER,
                error_message TEXT
            );
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| {
            AppError::Storage(format!("failed to initialize query_history table: {e}"))
        })?;

        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS ai_providers (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                kind TEXT NOT NULL,
                endpoint TEXT NOT NULL,
                model TEXT NOT NULL,
                is_active INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| {
            AppError::Storage(format!("failed to initialize ai_providers table: {e}"))
        })?;

        Ok(())
    }

    pub async fn list_connections(&self) -> AppResult<Vec<ConnectionConfig>> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, dialect, host, port, database_name, username, ssl_mode, read_only, created_at, updated_at
            FROM connections
            ORDER BY name COLLATE NOCASE ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to list connections: {e}")))?;

        rows.into_iter().map(row_to_connection).collect()
    }

    pub async fn get_connection(&self, id: Uuid) -> AppResult<Option<ConnectionConfig>> {
        let row = sqlx::query(
            r#"
            SELECT id, name, dialect, host, port, database_name, username, ssl_mode, read_only, created_at, updated_at
            FROM connections
            WHERE id = ?1
            "#,
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to get connection: {e}")))?;

        row.map(row_to_connection).transpose()
    }

    pub async fn upsert_connection(&self, config: &ConnectionConfig) -> AppResult<()> {
        sqlx::query(
            r#"
            INSERT INTO connections (id, name, dialect, host, port, database_name, username, ssl_mode, read_only, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                dialect = excluded.dialect,
                host = excluded.host,
                port = excluded.port,
                database_name = excluded.database_name,
                username = excluded.username,
                ssl_mode = excluded.ssl_mode,
                read_only = excluded.read_only,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(config.id.to_string())
        .bind(&config.name)
        .bind(config.dialect.as_str())
        .bind(&config.host)
        .bind(i64::from(config.port))
        .bind(&config.database_name)
        .bind(&config.username)
        .bind(config.ssl_mode.as_str())
        .bind(if config.read_only { 1i64 } else { 0i64 })
        .bind(config.created_at.to_rfc3339())
        .bind(config.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to save connection: {e}")))?;

        Ok(())
    }

    pub async fn delete_connection(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM connections WHERE id = ?1")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| AppError::Storage(format!("failed to delete connection: {e}")))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn save_canvas_layout(&self, layout: &CanvasLayout) -> AppResult<()> {
        let json = serde_json::to_string(layout)
            .map_err(|e| AppError::Storage(format!("failed to serialize canvas layout: {e}")))?;
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO canvas_layouts (connection_id, layout_json, updated_at)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(connection_id) DO UPDATE SET
                layout_json = excluded.layout_json,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(layout.connection_id.to_string())
        .bind(json)
        .bind(now)
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to save canvas layout: {e}")))?;

        Ok(())
    }

    pub async fn load_canvas_layout(&self, connection_id: Uuid) -> AppResult<Option<CanvasLayout>> {
        let row = sqlx::query(
            r#"
            SELECT layout_json
            FROM canvas_layouts
            WHERE connection_id = ?1
            "#,
        )
        .bind(connection_id.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to load canvas layout: {e}")))?;

        match row {
            Some(r) => {
                let json: String = r.try_get("layout_json").map_err(map_row_err)?;
                let layout: CanvasLayout = serde_json::from_str(&json).map_err(|e| {
                    AppError::Storage(format!("failed to deserialize canvas layout: {e}"))
                })?;
                Ok(Some(layout))
            }
            None => Ok(None),
        }
    }

    pub async fn record_query_history(&self, entry: &QueryHistoryEntry) -> AppResult<()> {
        sqlx::query(
            r#"
            INSERT INTO query_history (id, connection_id, connection_name, sql, executed_at, duration_ms, status, row_count, error_message)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            "#,
        )
        .bind(entry.id.to_string())
        .bind(entry.connection_id.to_string())
        .bind(&entry.connection_name)
        .bind(&entry.sql)
        .bind(entry.executed_at.to_rfc3339())
        .bind(entry.duration_ms as i64)
        .bind(entry.status.as_str())
        .bind(entry.row_count.map(|c| c as i64))
        .bind(&entry.error_message)
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to record query history: {e}")))?;

        Ok(())
    }

    pub async fn list_query_history(
        &self,
        filter: &HistoryFilter,
    ) -> AppResult<Vec<QueryHistoryEntry>> {
        let limit = i64::from(filter.limit.unwrap_or(100).min(500));
        let search_pattern = filter
            .search
            .as_ref()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"));

        let rows = sqlx::query(
            r#"
            SELECT id, connection_id, connection_name, sql, executed_at, duration_ms, status, row_count, error_message
            FROM query_history
            WHERE (?1 IS NULL OR connection_id = ?1)
              AND (?2 IS NULL OR sql LIKE ?2 OR connection_name LIKE ?2)
            ORDER BY executed_at DESC
            LIMIT ?3
            "#,
        )
        .bind(filter.connection_id.map(|id| id.to_string()))
        .bind(search_pattern)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to list query history: {e}")))?;

        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            let id_str: String = row.try_get("id").map_err(map_row_err)?;
            let conn_id_str: String = row.try_get("connection_id").map_err(map_row_err)?;
            let executed_str: String = row.try_get("executed_at").map_err(map_row_err)?;
            let duration_i64: i64 = row.try_get("duration_ms").map_err(map_row_err)?;
            let status_str: String = row.try_get("status").map_err(map_row_err)?;
            let row_count_opt: Option<i64> = row.try_get("row_count").ok().flatten();

            entries.push(QueryHistoryEntry {
                id: Uuid::parse_str(&id_str)
                    .map_err(|e| AppError::Storage(format!("invalid history id: {e}")))?,
                connection_id: Uuid::parse_str(&conn_id_str)
                    .map_err(|e| AppError::Storage(format!("invalid history conn_id: {e}")))?,
                connection_name: row.try_get("connection_name").map_err(map_row_err)?,
                sql: row.try_get("sql").map_err(map_row_err)?,
                executed_at: DateTime::parse_from_rfc3339(&executed_str)
                    .map_err(|e| AppError::Storage(format!("invalid executed_at: {e}")))?
                    .with_timezone(&Utc),
                duration_ms: duration_i64.max(0) as u64,
                status: QueryStatus::from_str(&status_str).unwrap_or(QueryStatus::Error),
                row_count: row_count_opt.map(|v| v.max(0) as u64),
                error_message: row.try_get("error_message").ok().flatten(),
            });
        }

        Ok(entries)
    }

    pub async fn list_ai_providers(&self) -> AppResult<Vec<AiProviderConfig>> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, kind, endpoint, model, is_active, created_at, updated_at
            FROM ai_providers
            ORDER BY is_active DESC, name COLLATE NOCASE ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to list ai providers: {e}")))?;

        rows.into_iter().map(row_to_ai_provider).collect()
    }

    pub async fn get_ai_provider(&self, id: Uuid) -> AppResult<Option<AiProviderConfig>> {
        let row = sqlx::query(
            r#"
            SELECT id, name, kind, endpoint, model, is_active, created_at, updated_at
            FROM ai_providers
            WHERE id = ?1
            "#,
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to get ai provider: {e}")))?;

        row.map(row_to_ai_provider).transpose()
    }

    pub async fn upsert_ai_provider(&self, config: &AiProviderConfig) -> AppResult<()> {
        if config.is_active {
            sqlx::query("UPDATE ai_providers SET is_active = 0")
                .execute(&self.pool)
                .await
                .map_err(|e| AppError::Storage(format!("failed to clear active ai provider: {e}")))?;
        }

        sqlx::query(
            r#"
            INSERT INTO ai_providers (id, name, kind, endpoint, model, is_active, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                kind = excluded.kind,
                endpoint = excluded.endpoint,
                model = excluded.model,
                is_active = excluded.is_active,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(config.id.to_string())
        .bind(&config.name)
        .bind(config.kind.as_str())
        .bind(&config.endpoint)
        .bind(&config.model)
        .bind(if config.is_active { 1i64 } else { 0i64 })
        .bind(config.created_at.to_rfc3339())
        .bind(config.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Storage(format!("failed to save ai provider: {e}")))?;

        Ok(())
    }

    pub async fn delete_ai_provider(&self, id: Uuid) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM ai_providers WHERE id = ?1")
            .bind(id.to_string())
            .execute(&self.pool)
            .await
            .map_err(|e| AppError::Storage(format!("failed to delete ai provider: {e}")))?;

        Ok(result.rows_affected() > 0)
    }
}

fn row_to_ai_provider(row: sqlx::sqlite::SqliteRow) -> AppResult<AiProviderConfig> {
    let id_str: String = row.try_get("id").map_err(map_row_err)?;
    let kind_str: String = row.try_get("kind").map_err(map_row_err)?;
    let is_active_i64: i64 = row.try_get("is_active").map_err(map_row_err)?;
    let created_str: String = row.try_get("created_at").map_err(map_row_err)?;
    let updated_str: String = row.try_get("updated_at").map_err(map_row_err)?;

    Ok(AiProviderConfig {
        id: Uuid::parse_str(&id_str)
            .map_err(|e| AppError::Storage(format!("invalid ai_provider uuid: {e}")))?,
        name: row.try_get("name").map_err(map_row_err)?,
        kind: AiProviderKind::from_str(&kind_str)
            .ok_or_else(|| AppError::Storage(format!("unknown ai provider kind: {kind_str}")))?,
        endpoint: row.try_get("endpoint").map_err(map_row_err)?,
        model: row.try_get("model").map_err(map_row_err)?,
        is_active: is_active_i64 != 0,
        has_api_key: false,
        created_at: DateTime::parse_from_rfc3339(&created_str)
            .map_err(|e| AppError::Storage(format!("invalid created_at: {e}")))?
            .with_timezone(&Utc),
        updated_at: DateTime::parse_from_rfc3339(&updated_str)
            .map_err(|e| AppError::Storage(format!("invalid updated_at: {e}")))?
            .with_timezone(&Utc),
    })
}

fn row_to_connection(row: sqlx::sqlite::SqliteRow) -> AppResult<ConnectionConfig> {
    let id_str: String = row.try_get("id").map_err(map_row_err)?;
    let dialect_str: String = row.try_get("dialect").map_err(map_row_err)?;
    let port_i64: i64 = row.try_get("port").map_err(map_row_err)?;
    let ssl_str: String = row.try_get("ssl_mode").map_err(map_row_err)?;
    let read_only_i64: i64 = row.try_get("read_only").map_err(map_row_err)?;
    let created_str: String = row.try_get("created_at").map_err(map_row_err)?;
    let updated_str: String = row.try_get("updated_at").map_err(map_row_err)?;

    let id = Uuid::parse_str(&id_str)
        .map_err(|e| AppError::Storage(format!("invalid connection uuid in db: {e}")))?;
    let dialect = DbDialect::from_str(&dialect_str)
        .ok_or_else(|| AppError::Storage(format!("unknown dialect in db: {dialect_str}")))?;
    let port = u16::try_from(port_i64)
        .map_err(|_| AppError::Storage(format!("invalid port in db: {port_i64}")))?;
    let ssl_mode = SslMode::from_str(&ssl_str)
        .ok_or_else(|| AppError::Storage(format!("unknown ssl_mode in db: {ssl_str}")))?;
    let created_at = DateTime::parse_from_rfc3339(&created_str)
        .map_err(|e| AppError::Storage(format!("invalid created_at in db: {e}")))?
        .with_timezone(&Utc);
    let updated_at = DateTime::parse_from_rfc3339(&updated_str)
        .map_err(|e| AppError::Storage(format!("invalid updated_at in db: {e}")))?
        .with_timezone(&Utc);

    Ok(ConnectionConfig {
        id,
        name: row.try_get("name").map_err(map_row_err)?,
        dialect,
        host: row.try_get("host").map_err(map_row_err)?,
        port,
        database_name: row.try_get("database_name").map_err(map_row_err)?,
        username: row.try_get("username").map_err(map_row_err)?,
        ssl_mode,
        read_only: read_only_i64 != 0,
        created_at,
        updated_at,
    })
}

fn map_row_err(err: sqlx::Error) -> AppError {
    AppError::Storage(format!("failed to decode sqlite row: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_connection(name: &str) -> ConnectionConfig {
        let now = Utc::now();
        ConnectionConfig {
            id: Uuid::new_v4(),
            name: name.to_string(),
            dialect: DbDialect::Postgres,
            host: "localhost".to_string(),
            port: 5432,
            database_name: "app_db".to_string(),
            username: "postgres".to_string(),
            ssl_mode: SslMode::Prefer,
            read_only: true,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn sqlite_connection_crud() {
        let storage = SqliteStorage::in_memory().await.unwrap();
        let mut conn = sample_connection("Local Dev");

        storage.upsert_connection(&conn).await.unwrap();
        let list = storage.list_connections().await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Local Dev");
        assert!(list[0].read_only);

        conn.name = "Local Dev Updated".to_string();
        conn.read_only = false;
        conn.updated_at = Utc::now();
        storage.upsert_connection(&conn).await.unwrap();

        let fetched = storage.get_connection(conn.id).await.unwrap().unwrap();
        assert_eq!(fetched.name, "Local Dev Updated");
        assert!(!fetched.read_only);

        assert!(storage.delete_connection(conn.id).await.unwrap());
        assert!(!storage.delete_connection(conn.id).await.unwrap());
        assert!(storage.list_connections().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn sqlite_canvas_layout_roundtrip() {
        use qp_core::{CanvasNodeLayout, ManualRelation};

        let storage = SqliteStorage::in_memory().await.unwrap();
        let conn_id = Uuid::new_v4();

        assert!(storage.load_canvas_layout(conn_id).await.unwrap().is_none());

        let layout = CanvasLayout {
            connection_id: conn_id,
            nodes: vec![CanvasNodeLayout {
                id: "public.orders".into(),
                schema: "public".into(),
                table: "orders".into(),
                x: 120.0,
                y: 80.0,
                collapsed: false,
                width: Some(260.0),
                height: None,
            }],
            manual_relations: vec![ManualRelation {
                id: "rel-1".into(),
                source_schema: "public".into(),
                source_table: "orders".into(),
                source_column: "customer_id".into(),
                target_schema: "public".into(),
                target_table: "customers".into(),
                target_column: "id".into(),
                join_type: "inner".into(),
            }],
        };

        storage.save_canvas_layout(&layout).await.unwrap();
        let loaded = storage.load_canvas_layout(conn_id).await.unwrap().unwrap();
        assert_eq!(loaded, layout);
    }

    #[tokio::test]
    async fn sqlite_query_history_record_and_search() {
        let storage = SqliteStorage::in_memory().await.unwrap();
        let conn_id = Uuid::new_v4();
        let entry = QueryHistoryEntry {
            id: Uuid::new_v4(),
            connection_id: conn_id,
            connection_name: "Local PG".into(),
            sql: "SELECT * FROM orders LIMIT 10".into(),
            executed_at: Utc::now(),
            duration_ms: 42,
            status: QueryStatus::Success,
            row_count: Some(10),
            error_message: None,
        };

        storage.record_query_history(&entry).await.unwrap();
        let all = storage
            .list_query_history(&HistoryFilter::default())
            .await
            .unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].sql, entry.sql);

        let filtered = storage
            .list_query_history(&HistoryFilter {
                connection_id: Some(conn_id),
                search: Some("orders".into()),
                limit: Some(10),
            })
            .await
            .unwrap();
        assert_eq!(filtered.len(), 1);

        let empty = storage
            .list_query_history(&HistoryFilter {
                connection_id: None,
                search: Some("nonexistent_table".into()),
                limit: None,
            })
            .await
            .unwrap();
        assert!(empty.is_empty());
    }
}
