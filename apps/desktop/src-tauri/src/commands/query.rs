use qp_core::{
    CommandError, DbDialect, ExecuteQueryRequest, ExportFormat, HistoryFilter,
    QueryExecutionSummary, QueryHistoryEntry, ResultPage, TableMetadata,
};
use qp_query_model::{validate_query_model, QueryModel, QueryValidationResult};
use qp_sql_generator::{generate_sql, GeneratedSql};
use qp_sql_parser::{extract_diagram_from_sql, parse_sql_to_model, DiagramFromSql, ParseSqlResult};
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

#[tauri::command]
pub async fn build_sql_from_model(
    dialect: DbDialect,
    model: QueryModel,
) -> Result<GeneratedSql, CommandError> {
    generate_sql(dialect, &model).map_err(CommandError::from)
}

#[tauri::command]
pub async fn parse_sql_to_model_cmd(
    dialect: DbDialect,
    sql: String,
) -> Result<ParseSqlResult, CommandError> {
    parse_sql_to_model(dialect, &sql).map_err(CommandError::from)
}

#[tauri::command]
pub async fn extract_diagram_from_sql_cmd(
    dialect: DbDialect,
    sql: String,
) -> Result<DiagramFromSql, CommandError> {
    extract_diagram_from_sql(dialect, &sql).map_err(CommandError::from)
}

#[tauri::command]
pub async fn validate_query_model_cmd(
    state: State<'_, AppState>,
    connection_id: Option<Uuid>,
    model: QueryModel,
) -> Result<QueryValidationResult, CommandError> {
    let mut known_tables: Vec<TableMetadata> = Vec::new();

    if let Some(conn_id) = connection_id {
        if let Some(from) = &model.from {
            let schema = from.schema.as_deref().unwrap_or("public");
            if let Ok(meta) = state
                .metadata_engine
                .get_table_metadata(conn_id, schema, &from.table)
                .await
            {
                known_tables.push(meta);
            }
        }
        for join in &model.joins {
            let schema = join.table.schema.as_deref().unwrap_or("public");
            if let Ok(meta) = state
                .metadata_engine
                .get_table_metadata(conn_id, schema, &join.table.table)
                .await
            {
                known_tables.push(meta);
            }
        }
    }

    Ok(validate_query_model(&model, &known_tables))
}

#[tauri::command]
pub async fn execute_query(
    state: State<'_, AppState>,
    execution_id: Option<Uuid>,
    request: ExecuteQueryRequest,
) -> Result<QueryExecutionSummary, CommandError> {
    let exec_id = execution_id.unwrap_or_else(Uuid::new_v4);
    state
        .query_executor
        .execute_query(exec_id, request)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn fetch_result_page(
    state: State<'_, AppState>,
    execution_id: Uuid,
    page: u32,
    page_size: u32,
) -> Result<ResultPage, CommandError> {
    state
        .result_store
        .fetch_page(execution_id, page, page_size)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn cancel_query(
    state: State<'_, AppState>,
    execution_id: Uuid,
) -> Result<(), CommandError> {
    state
        .query_executor
        .cancel_query(execution_id)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn export_results(
    state: State<'_, AppState>,
    execution_id: Uuid,
    format: ExportFormat,
) -> Result<String, CommandError> {
    state
        .result_store
        .export_string(execution_id, format)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_history(
    state: State<'_, AppState>,
    filter: HistoryFilter,
) -> Result<Vec<QueryHistoryEntry>, CommandError> {
    state
        .storage
        .list_query_history(&filter)
        .await
        .map_err(CommandError::from)
}
