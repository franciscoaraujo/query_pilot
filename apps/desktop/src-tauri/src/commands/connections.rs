use qp_core::{
    CommandError, ConnectionSessionInfo, ConnectionSummary, ConnectionTestResult,
    SaveConnectionInput, TestConnectionInput,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionStatusEvent {
    connection_id: Uuid,
    status: &'static str,
}

#[tauri::command]
pub async fn list_connections(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionSummary>, CommandError> {
    state
        .connection_manager
        .list_connections()
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn save_connection(
    state: State<'_, AppState>,
    input: SaveConnectionInput,
) -> Result<ConnectionSummary, CommandError> {
    state
        .connection_manager
        .save_connection(input)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn delete_connection(
    state: State<'_, AppState>,
    connection_id: Uuid,
) -> Result<(), CommandError> {
    state
        .connection_manager
        .delete_connection(connection_id)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn test_connection(
    state: State<'_, AppState>,
    input: TestConnectionInput,
) -> Result<ConnectionTestResult, CommandError> {
    state
        .connection_manager
        .test_connection(input)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn connect(
    app: AppHandle,
    state: State<'_, AppState>,
    connection_id: Uuid,
) -> Result<ConnectionSessionInfo, CommandError> {
    let info = state
        .connection_manager
        .connect(connection_id)
        .await
        .map_err(CommandError::from)?;

    let _ = app.emit(
        "connection:status-changed",
        ConnectionStatusEvent {
            connection_id,
            status: "connected",
        },
    );

    Ok(info)
}

#[tauri::command]
pub async fn disconnect(
    app: AppHandle,
    state: State<'_, AppState>,
    connection_id: Uuid,
) -> Result<(), CommandError> {
    state
        .connection_manager
        .disconnect(connection_id)
        .await
        .map_err(CommandError::from)?;

    state
        .metadata_engine
        .invalidate_connection(connection_id)
        .await;

    let _ = app.emit(
        "connection:status-changed",
        ConnectionStatusEvent {
            connection_id,
            status: "disconnected",
        },
    );

    Ok(())
}

#[tauri::command]
pub async fn list_active_sessions(
    state: State<'_, AppState>,
) -> Result<Vec<ConnectionSessionInfo>, CommandError> {
    Ok(state.connection_manager.active_sessions().await)
}
