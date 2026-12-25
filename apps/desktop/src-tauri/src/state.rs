use std::sync::Arc;

use qp_ai_orchestrator::AiOrchestrator;
use qp_connection_manager::ConnectionManager;
use qp_local_storage::SqliteStorage;
use qp_metadata_engine::MetadataEngine;
use qp_query_executor::QueryExecutor;
use qp_result_processor::ResultStore;

/// Shared application state managed by Tauri.
pub struct AppState {
    pub storage: SqliteStorage,
    pub connection_manager: Arc<ConnectionManager>,
    pub metadata_engine: Arc<MetadataEngine>,
    pub result_store: Arc<ResultStore>,
    pub query_executor: Arc<QueryExecutor>,
    pub ai_orchestrator: Arc<AiOrchestrator>,
}
