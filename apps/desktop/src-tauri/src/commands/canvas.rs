use qp_core::{CanvasLayout, CommandError};
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

#[tauri::command]
pub async fn save_canvas_layout(
    state: State<'_, AppState>,
    layout: CanvasLayout,
) -> Result<(), CommandError> {
    state
        .storage
        .save_canvas_layout(&layout)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn load_canvas_layout(
    state: State<'_, AppState>,
    connection_id: Uuid,
) -> Result<Option<CanvasLayout>, CommandError> {
    state
        .storage
        .load_canvas_layout(connection_id)
        .await
        .map_err(CommandError::from)
}
