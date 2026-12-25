mod commands;
mod state;

use std::sync::Arc;

use qp_ai_orchestrator::AiOrchestrator;
use qp_connection_manager::ConnectionManager;
use qp_core::logging::init_logging;
use qp_local_storage::SqliteStorage;
use qp_metadata_engine::MetadataEngine;
use qp_query_executor::QueryExecutor;
use qp_result_processor::ResultStore;
use qp_security_engine::KeyringSecretStore;
use tauri::Manager;
use tracing::info;

use crate::state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    init_logging();

    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("failed to resolve app data directory");
            let db_path = app_data_dir.join("query_pilot.db");

            let storage = tauri::async_runtime::block_on(SqliteStorage::open(&db_path))
                .expect("failed to initialize local SQLite storage");
            let secrets = Arc::new(KeyringSecretStore::new());
            let connection_manager =
                Arc::new(ConnectionManager::new(storage.clone(), Arc::clone(&secrets) as Arc<dyn qp_security_engine::SecretStore>));
            let metadata_engine = Arc::new(MetadataEngine::new(Arc::clone(&connection_manager)));
            let result_store = Arc::new(ResultStore::new());
            let query_executor = Arc::new(QueryExecutor::new(
                Arc::clone(&connection_manager),
                storage.clone(),
                Arc::clone(&result_store),
            ));
            let ai_orchestrator = Arc::new(AiOrchestrator::new(
                storage.clone(),
                secrets,
            ));

            app.manage(AppState {
                storage,
                connection_manager,
                metadata_engine,
                result_store,
                query_executor,
                ai_orchestrator,
            });
            info!(db_path = %db_path.display(), "Query Pilot backend initialized");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::connections::list_connections,
            commands::connections::save_connection,
            commands::connections::delete_connection,
            commands::connections::test_connection,
            commands::connections::connect,
            commands::connections::disconnect,
            commands::connections::list_active_sessions,
            commands::metadata::list_schemas,
            commands::metadata::list_tables,
            commands::metadata::get_table_metadata,
            commands::metadata::refresh_metadata,
            commands::canvas::save_canvas_layout,
            commands::canvas::load_canvas_layout,
            commands::query::build_sql_from_model,
            commands::query::parse_sql_to_model_cmd,
            commands::query::extract_diagram_from_sql_cmd,
            commands::query::validate_query_model_cmd,
            commands::query::execute_query,
            commands::query::fetch_result_page,
            commands::query::cancel_query,
            commands::query::export_results,
            commands::query::list_history,
            commands::ai::list_ai_providers,
            commands::ai::save_ai_provider_config,
            commands::ai::delete_ai_provider,
            commands::ai::test_ai_connection,
            commands::ai::ai_nl_to_query_model,
            commands::ai::ai_explain_sql,
            commands::ai::ai_debug_sql,
            commands::ai::ai_suggest_joins,
            commands::ai::ai_propose_canvas_changes,
            commands::ai::ai_performance_advisor,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Query Pilot application");
}
