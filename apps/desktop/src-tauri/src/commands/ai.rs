use qp_ai_orchestrator::{AiDebugProposal, AiQueryProposal, PerformanceAdvice};
use qp_core::{
    AiCanvasProposal, AiProviderConfig, AiTestResult, CommandError, DbDialect, JoinSuggestion,
    SaveAiProviderInput, TableMetadata,
};
use serde::Deserialize;
use tauri::State;
use uuid::Uuid;

use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRefInput {
    pub schema: String,
    pub table: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiNlRequest {
    pub connection_id: Option<Uuid>,
    pub prompt: String,
    pub tables: Vec<TableRefInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiDebugRequest {
    pub connection_id: Option<Uuid>,
    pub sql: String,
    pub error_message: String,
    pub tables: Vec<TableRefInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiJoinRequest {
    pub connection_id: Uuid,
    pub tables: Vec<TableRefInput>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiCanvasRequest {
    pub connection_id: Option<Uuid>,
    pub prompt: String,
    pub tables: Vec<TableRefInput>,
    pub canvas_tables: Vec<String>,
}

async fn collect_table_metadata(
    state: &AppState,
    connection_id: Option<Uuid>,
    tables: &[TableRefInput],
) -> Vec<TableMetadata> {
    let Some(conn_id) = connection_id else {
        return Vec::new();
    };

    let mut collected = Vec::new();
    for t in tables {
        if let Ok(meta) = state
            .metadata_engine
            .get_table_metadata(conn_id, &t.schema, &t.table)
            .await
        {
            collected.push(meta);
        }
    }

    if collected.is_empty() {
        if let Ok(summaries) = state.metadata_engine.list_tables(conn_id, "public").await {
            for s in summaries.into_iter().take(15) {
                if let Ok(meta) = state
                    .metadata_engine
                    .get_table_metadata(conn_id, &s.schema, &s.name)
                    .await
                {
                    collected.push(meta);
                }
            }
        }
    }

    collected
}

#[tauri::command]
pub async fn list_ai_providers(
    state: State<'_, AppState>,
) -> Result<Vec<AiProviderConfig>, CommandError> {
    state
        .ai_orchestrator
        .list_providers()
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn save_ai_provider_config(
    state: State<'_, AppState>,
    input: SaveAiProviderInput,
) -> Result<AiProviderConfig, CommandError> {
    state
        .ai_orchestrator
        .save_provider(input)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn delete_ai_provider(
    state: State<'_, AppState>,
    provider_id: Uuid,
) -> Result<(), CommandError> {
    state
        .ai_orchestrator
        .delete_provider(provider_id)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn test_ai_connection(
    state: State<'_, AppState>,
    provider_id: Uuid,
) -> Result<AiTestResult, CommandError> {
    state
        .ai_orchestrator
        .test_provider(provider_id)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn ai_nl_to_query_model(
    state: State<'_, AppState>,
    request: AiNlRequest,
) -> Result<AiQueryProposal, CommandError> {
    let tables = collect_table_metadata(&state, request.connection_id, &request.tables).await;
    state
        .ai_orchestrator
        .nl_to_query_model(&request.prompt, &tables, DbDialect::Postgres)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn ai_explain_sql(
    state: State<'_, AppState>,
    sql: String,
) -> Result<String, CommandError> {
    state
        .ai_orchestrator
        .explain_sql(&sql)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn ai_debug_sql(
    state: State<'_, AppState>,
    request: AiDebugRequest,
) -> Result<AiDebugProposal, CommandError> {
    let tables = collect_table_metadata(&state, request.connection_id, &request.tables).await;
    state
        .ai_orchestrator
        .debug_sql(
            &request.sql,
            &request.error_message,
            &tables,
            DbDialect::Postgres,
        )
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn ai_suggest_joins(
    state: State<'_, AppState>,
    request: AiJoinRequest,
) -> Result<Vec<JoinSuggestion>, CommandError> {
    let tables = collect_table_metadata(&state, Some(request.connection_id), &request.tables).await;
    state
        .ai_orchestrator
        .suggest_joins(&tables)
        .await
        .map_err(CommandError::from)
}

#[tauri::command]
pub async fn ai_propose_canvas_changes(
    state: State<'_, AppState>,
    request: AiCanvasRequest,
) -> Result<AiCanvasProposal, CommandError> {
    let tables = collect_table_metadata(&state, request.connection_id, &request.tables).await;
    state
        .ai_orchestrator
        .propose_canvas_changes(&request.prompt, &tables, &request.canvas_tables)
        .await
        .map_err(CommandError::from)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiPerformanceRequest {
    pub connection_id: Uuid,
    pub sql: String,
    pub tables: Vec<TableRefInput>,
}

#[tauri::command]
pub async fn ai_performance_advisor(
    state: State<'_, AppState>,
    request: AiPerformanceRequest,
) -> Result<PerformanceAdvice, CommandError> {
    let explain_plan = state
        .query_executor
        .explain_plan(request.connection_id, &request.sql)
        .await
        .map_err(CommandError::from)?;
    let tables = collect_table_metadata(&state, Some(request.connection_id), &request.tables).await;
    state
        .ai_orchestrator
        .analyze_performance(&request.sql, &explain_plan, &tables)
        .await
        .map_err(CommandError::from)
}
