use qp_core::{CommandError, SchemaInfo, TableMetadata, TableSummary};
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

#[tauri::command]
pub async fn list_schemas(
    state: State<'_, AppState>,
    connection_id: Uuid,
) -> Result<Vec<SchemaInfo>, CommandError> {
    state
        .metadata_engine
        .list_schemas(connection_id)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn list_tables(
    state: State<'_, AppState>,
    connection_id: Uuid,
    schema: String,
) -> Result<Vec<TableSummary>, CommandError> {
    state
        .metadata_engine
        .list_tables(connection_id, &schema)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn get_table_metadata(
    state: State<'_, AppState>,
    connection_id: Uuid,
    schema: String,
    table: String,
) -> Result<TableMetadata, CommandError> {
    state
        .metadata_engine
        .get_table_metadata(connection_id, &schema, &table)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn refresh_metadata(
    state: State<'_, AppState>,
    connection_id: Uuid,
) -> Result<(), CommandError> {
    state
        .metadata_engine
        .invalidate_connection(connection_id)
        .await;
    Ok(())
}
