use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use futures_util::StreamExt;
use qp_connection_manager::ConnectionManager;
use qp_core::{
    AppError, AppResult, ExecuteQueryRequest, QueryExecutionSummary, QueryHistoryEntry,
    QueryStatus, ResultColumn,
};
use qp_database_drivers::{DriverConnection, SqlServerEndpoint};
use qp_local_storage::SqliteStorage;
use qp_result_processor::{
    extract_mysql_columns, extract_pg_columns, extract_tiberius_columns, mysql_row_to_values,
    pg_row_to_values, tiberius_row_to_values, ResultStore,
};
use qp_security_engine::validate_sql_safety;
use serde_json::Value;
use sqlx::Row;
use tokio::sync::{oneshot, RwLock};
use tracing::{info, warn};
use uuid::Uuid;

const DEFAULT_MAX_ROWS: usize = 1000;
const DEFAULT_TIMEOUT_SECS: u64 = 30;
const FIRST_PAGE_SIZE: u32 = 100;

/// Executes validated SQL queries asynchronously with timeout, row limits,
/// cancellation support, and automatic history recording.
pub struct QueryExecutor {
    connections: Arc<ConnectionManager>,
    storage: SqliteStorage,
    results: Arc<ResultStore>,
    in_flight: RwLock<HashMap<Uuid, oneshot::Sender<()>>>,
}

impl QueryExecutor {
    pub fn new(
        connections: Arc<ConnectionManager>,
        storage: SqliteStorage,
        results: Arc<ResultStore>,
    ) -> Self {
        Self {
            connections,
            storage,
            results,
            in_flight: RwLock::new(HashMap::new()),
        }
    }

    pub async fn execute_query(
        &self,
        execution_id: Uuid,
        req: ExecuteQueryRequest,
    ) -> AppResult<QueryExecutionSummary> {
        let session = self.connections.get_session_info(req.connection_id).await?;
        let driver = self
            .connections
            .get_driver_connection(req.connection_id)
            .await?;

        let allow_destructive = req.allow_destructive.unwrap_or(false);
        if let Err(err) = validate_sql_safety(&req.sql, session.read_only, allow_destructive) {
            self.record_history(
                req.connection_id,
                &session.name,
                &req.sql,
                0,
                QueryStatus::Error,
                None,
                Some(err.to_string()),
            )
            .await;
            return Err(err);
        }

        let max_rows = req
            .max_rows
            .map(|m| m.clamp(1, 10_000) as usize)
            .unwrap_or(DEFAULT_MAX_ROWS);
        let timeout_dur = Duration::from_secs(req.timeout_secs.unwrap_or(DEFAULT_TIMEOUT_SECS));

        let (cancel_tx, cancel_rx) = oneshot::channel::<()>();
        self.in_flight.write().await.insert(execution_id, cancel_tx);

        let start = Instant::now();
        let outcome = tokio::select! {
            _ = cancel_rx => Err(AppError::Validation("Query execution was cancelled.".into())),
            res = tokio::time::timeout(timeout_dur, async {
                match driver {
                    DriverConnection::Postgres(pool) => {
                        execute_postgres(&pool, &req.sql, max_rows).await
                    }
                    DriverConnection::Mysql(pool) => {
                        execute_mysql(&pool, &req.sql, max_rows).await
                    }
                    DriverConnection::SqlServer(ep) => {
                        execute_sqlserver(&ep, &req.sql, max_rows).await
                    }
                }
            }) => match res {
                Ok(inner) => inner,
                Err(_) => Err(AppError::Timeout(format!(
                    "Query timed out after {}s",
                    timeout_dur.as_secs()
                ))),
            }
        };

        self.in_flight.write().await.remove(&execution_id);
        let duration_ms = start.elapsed().as_millis() as u64;

        match outcome {
            Ok((columns, rows, truncated)) => {
                let total_rows = rows.len();
                self.results
                    .store_result(execution_id, columns.clone(), rows)
                    .await;
                let first_page = self
                    .results
                    .fetch_page(execution_id, 0, FIRST_PAGE_SIZE)
                    .await?;

                self.record_history(
                    req.connection_id,
                    &session.name,
                    &req.sql,
                    duration_ms,
                    QueryStatus::Success,
                    Some(total_rows as u64),
                    None,
                )
                .await;

                info!(
                    execution_id = %execution_id,
                    duration_ms,
                    total_rows,
                    truncated,
                    "SQL query executed"
                );

                Ok(QueryExecutionSummary {
                    execution_id,
                    columns,
                    total_rows,
                    truncated,
                    duration_ms,
                    first_page,
                })
            }
            Err(err) => {
                let status = if err.to_string().contains("cancelled") {
                    QueryStatus::Cancelled
                } else {
                    QueryStatus::Error
                };
                self.record_history(
                    req.connection_id,
                    &session.name,
                    &req.sql,
                    duration_ms,
                    status,
                    None,
                    Some(err.to_string()),
                )
                .await;
                warn!(execution_id = %execution_id, error = %err, "SQL query failed");
                Err(err)
            }
        }
    }

    pub async fn cancel_query(&self, execution_id: Uuid) -> AppResult<()> {
        if let Some(tx) = self.in_flight.write().await.remove(&execution_id) {
            let _ = tx.send(());
        }
        Ok(())
    }

    /// Generates a safe `EXPLAIN` plan (without executing destructive DML/DDL).
    pub async fn explain_plan(&self, connection_id: Uuid, sql: &str) -> AppResult<String> {
        let session = self.connections.get_session_info(connection_id).await?;
        validate_sql_safety(sql, true, false)?;
        let driver = self.connections.get_driver_connection(connection_id).await?;

        match driver {
            DriverConnection::Postgres(pool) => {
                let explain_sql = format!("EXPLAIN (FORMAT TEXT) {}", sql.trim().trim_end_matches(';'));
                let rows = sqlx::query(&explain_sql)
                    .fetch_all(&pool)
                    .await
                    .map_err(|e| AppError::ConnectionFailed(format!("EXPLAIN failed: {e}")))?;
                let lines: Vec<String> = rows
                    .into_iter()
                    .filter_map(|r| r.try_get::<String, _>(0).ok())
                    .collect();
                Ok(lines.join("\n"))
            }
            DriverConnection::Mysql(pool) => {
                let explain_sql = format!("EXPLAIN {}", sql.trim().trim_end_matches(';'));
                let rows = sqlx::query(&explain_sql)
                    .fetch_all(&pool)
                    .await
                    .map_err(|e| AppError::ConnectionFailed(format!("EXPLAIN failed: {e}")))?;
                let lines: Vec<String> = rows
                    .into_iter()
                    .map(|r| format!("{:?}", mysql_row_to_values(&r)))
                    .collect();
                Ok(lines.join("\n"))
            }
            DriverConnection::SqlServer(_) => Err(AppError::UnsupportedDialect(format!(
                "EXPLAIN text plan for '{}' is not enabled in this build ({})",
                session.dialect.as_str(),
                session.name
            ))),
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_history(
        &self,
        connection_id: Uuid,
        connection_name: &str,
        sql: &str,
        duration_ms: u64,
        status: QueryStatus,
        row_count: Option<u64>,
        error_message: Option<String>,
    ) {
        let entry = QueryHistoryEntry {
            id: Uuid::new_v4(),
            connection_id,
            connection_name: connection_name.to_string(),
            sql: sql.to_string(),
            executed_at: Utc::now(),
            duration_ms,
            status,
            row_count,
            error_message,
        };
        if let Err(err) = self.storage.record_query_history(&entry).await {
            warn!(error = %err, "failed to persist query history entry");
        }
    }
}

async fn execute_postgres(
    pool: &sqlx::PgPool,
    sql: &str,
    max_rows: usize,
) -> AppResult<(Vec<ResultColumn>, Vec<Vec<Value>>, bool)> {
    let mut stream = sqlx::query(sql).fetch(pool);
    let mut columns: Option<Vec<ResultColumn>> = None;
    let mut rows: Vec<Vec<Value>> = Vec::new();
    let mut truncated = false;

    while let Some(item) = stream.next().await {
        let row = item.map_err(|e| AppError::ConnectionFailed(format!("query failed: {e}")))?;
        if columns.is_none() {
            columns = Some(extract_pg_columns(&row));
        }
        if rows.len() >= max_rows {
            truncated = true;
            break;
        }
        rows.push(pg_row_to_values(&row));
    }

    Ok((columns.unwrap_or_default(), rows, truncated))
}

async fn execute_mysql(
    pool: &sqlx::MySqlPool,
    sql: &str,
    max_rows: usize,
) -> AppResult<(Vec<ResultColumn>, Vec<Vec<Value>>, bool)> {
    let mut stream = sqlx::query(sql).fetch(pool);
    let mut columns: Option<Vec<ResultColumn>> = None;
    let mut rows: Vec<Vec<Value>> = Vec::new();
    let mut truncated = false;

    while let Some(item) = stream.next().await {
        let row = item.map_err(|e| AppError::ConnectionFailed(format!("MySQL query failed: {e}")))?;
        if columns.is_none() {
            columns = Some(extract_mysql_columns(&row));
        }
        if rows.len() >= max_rows {
            truncated = true;
            break;
        }
        rows.push(mysql_row_to_values(&row));
    }

    Ok((columns.unwrap_or_default(), rows, truncated))
}

async fn execute_sqlserver(
    endpoint: &SqlServerEndpoint,
    sql: &str,
    max_rows: usize,
) -> AppResult<(Vec<ResultColumn>, Vec<Vec<Value>>, bool)> {
    let mut client = endpoint.open_client().await?;
    let result_rows = client
        .query(sql, &[])
        .await
        .map_err(|e| AppError::ConnectionFailed(format!("SQL Server query failed: {e}")))?
        .into_first_result()
        .await
        .map_err(|e| AppError::ConnectionFailed(format!("SQL Server result error: {e}")))?;

    let columns = result_rows
        .first()
        .map(extract_tiberius_columns)
        .unwrap_or_default();

    let truncated = result_rows.len() > max_rows;
    let rows = result_rows
        .iter()
        .take(max_rows)
        .map(tiberius_row_to_values)
        .collect();

    Ok((columns, rows, truncated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use qp_core::{DbDialect, ExportFormat, HistoryFilter, SaveConnectionInput, SslMode};
    use qp_metadata_engine::MetadataEngine;
    use qp_security_engine::InMemorySecretStore;

    /// End-to-end live integration test against PostgreSQL when `QUERY_PILOT_TEST_PG_HOST` is set.
    #[tokio::test]
    async fn live_postgres_metadata_execution_and_security_if_configured() {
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

        let storage = SqliteStorage::in_memory().await.unwrap();
        let secrets = Arc::new(InMemorySecretStore::new());
        let manager = Arc::new(ConnectionManager::new(storage.clone(), secrets));
        let metadata = MetadataEngine::new(Arc::clone(&manager));
        let results = Arc::new(ResultStore::new());
        let executor = QueryExecutor::new(Arc::clone(&manager), storage.clone(), Arc::clone(&results));

        let saved = manager
            .save_connection(SaveConnectionInput {
                id: None,
                name: "Live Integration".into(),
                dialect: DbDialect::Postgres,
                host,
                port,
                database_name,
                username,
                password: Some(password),
                ssl_mode: SslMode::Prefer,
                read_only: true,
            })
            .await
            .unwrap();

        let session = manager.connect(saved.id).await.unwrap();
        println!("Connected: {:?} ({:?})", session.database_name, session.server_version);

        let schemas = metadata.list_schemas(saved.id).await.unwrap();
        let user_schemas: Vec<_> = schemas.iter().filter(|s| !s.is_system).map(|s| s.name.as_str()).collect();
        println!("User schemas: {:?}", user_schemas);
        assert!(!schemas.is_empty());

        let target_schema = user_schemas.first().copied().unwrap_or("public");
        let tables = metadata.list_tables(saved.id, target_schema).await.unwrap();
        println!("Tables in '{}': {} found", target_schema, tables.len());

        if let Some(first_table) = tables.first() {
            let tbl_meta = metadata
                .get_table_metadata(saved.id, &first_table.schema, &first_table.name)
                .await
                .unwrap();
            println!(
                "Inspected {}.{}: {} columns, {} FKs, {} indexes",
                tbl_meta.schema,
                tbl_meta.name,
                tbl_meta.columns.len(),
                tbl_meta.foreign_keys.len(),
                tbl_meta.indexes.len()
            );

            let sql = format!(
                "SELECT * FROM \"{}\".\"{}\" LIMIT 5",
                tbl_meta.schema, tbl_meta.name
            );
            let exec_id = Uuid::new_v4();
            let summary = executor
                .execute_query(
                    exec_id,
                    ExecuteQueryRequest {
                        connection_id: saved.id,
                        sql: sql.clone(),
                        max_rows: Some(5),
                        timeout_secs: Some(15),
                        allow_destructive: Some(false),
                    },
                )
                .await
                .unwrap();
            println!(
                "Executed query on {}.{}: {} row(s) in {} ms",
                tbl_meta.schema, tbl_meta.name, summary.total_rows, summary.duration_ms
            );

            let md = results.export_string(exec_id, ExportFormat::Markdown).await.unwrap();
            if summary.total_rows > 0 {
                assert!(!md.is_empty());
            }

            let plan = executor.explain_plan(saved.id, &sql).await.unwrap();
            println!("EXPLAIN plan:\n{}", plan);
            assert!(!plan.is_empty());
        }

        // Verify read-only security blocks destructive SQL
        let drop_err = executor
            .execute_query(
                Uuid::new_v4(),
                ExecuteQueryRequest {
                    connection_id: saved.id,
                    sql: "DROP TABLE non_existent_table".into(),
                    max_rows: None,
                    timeout_secs: None,
                    allow_destructive: Some(true),
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(drop_err, AppError::SecurityViolation(_)));

        let history = storage.list_query_history(&HistoryFilter::default()).await.unwrap();
        assert!(!history.is_empty());

        manager.disconnect(saved.id).await.unwrap();
    }
}
