pub mod mysql;
pub mod postgres;
pub mod sqlserver;

use std::collections::HashMap;
use std::sync::Arc;

use qp_connection_manager::ConnectionManager;
use qp_core::{AppResult, SchemaInfo, TableMetadata, TableSummary};
use qp_database_drivers::DriverConnection;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Default)]
struct MetadataCache {
    schemas: HashMap<Uuid, Vec<SchemaInfo>>,
    tables: HashMap<(Uuid, String), Vec<TableSummary>>,
    table_details: HashMap<(Uuid, String, String), TableMetadata>,
}

/// Extracts and caches normalized database metadata across supported dialects.
pub struct MetadataEngine {
    connections: Arc<ConnectionManager>,
    cache: RwLock<MetadataCache>,
}

impl MetadataEngine {
    pub fn new(connections: Arc<ConnectionManager>) -> Self {
        Self {
            connections,
            cache: RwLock::new(MetadataCache::default()),
        }
    }

    pub async fn list_schemas(&self, connection_id: Uuid) -> AppResult<Vec<SchemaInfo>> {
        if let Some(cached) = self.cache.read().await.schemas.get(&connection_id) {
            return Ok(cached.clone());
        }

        let driver = self.connections.get_driver_connection(connection_id).await?;
        let schemas = match driver {
            DriverConnection::Postgres(pool) => postgres::list_schemas(&pool).await?,
            DriverConnection::Mysql(pool) => mysql::list_schemas(&pool).await?,
            DriverConnection::SqlServer(ep) => sqlserver::list_schemas(&ep).await?,
        };

        self.cache
            .write()
            .await
            .schemas
            .insert(connection_id, schemas.clone());
        Ok(schemas)
    }

    pub async fn list_tables(
        &self,
        connection_id: Uuid,
        schema: &str,
    ) -> AppResult<Vec<TableSummary>> {
        let key = (connection_id, schema.to_string());
        if let Some(cached) = self.cache.read().await.tables.get(&key) {
            return Ok(cached.clone());
        }

        let driver = self.connections.get_driver_connection(connection_id).await?;
        let tables = match driver {
            DriverConnection::Postgres(pool) => postgres::list_tables(&pool, schema).await?,
            DriverConnection::Mysql(pool) => mysql::list_tables(&pool, schema).await?,
            DriverConnection::SqlServer(ep) => sqlserver::list_tables(&ep, schema).await?,
        };

        self.cache
            .write()
            .await
            .tables
            .insert(key, tables.clone());
        Ok(tables)
    }

    pub async fn get_table_metadata(
        &self,
        connection_id: Uuid,
        schema: &str,
        table: &str,
    ) -> AppResult<TableMetadata> {
        let key = (connection_id, schema.to_string(), table.to_string());
        if let Some(cached) = self.cache.read().await.table_details.get(&key) {
            return Ok(cached.clone());
        }

        let driver = self.connections.get_driver_connection(connection_id).await?;
        let metadata = match driver {
            DriverConnection::Postgres(pool) => {
                postgres::get_table_metadata(&pool, schema, table).await?
            }
            DriverConnection::Mysql(pool) => {
                mysql::get_table_metadata(&pool, schema, table).await?
            }
            DriverConnection::SqlServer(ep) => {
                sqlserver::get_table_metadata(&ep, schema, table).await?
            }
        };

        self.cache
            .write()
            .await
            .table_details
            .insert(key, metadata.clone());
        Ok(metadata)
    }

    /// Clears all cached metadata for a given connection so the next read fetches fresh data.
    pub async fn invalidate_connection(&self, connection_id: Uuid) {
        let mut cache = self.cache.write().await;
        cache.schemas.remove(&connection_id);
        cache.tables.retain(|(cid, _), _| *cid != connection_id);
        cache
            .table_details
            .retain(|(cid, _, _), _| *cid != connection_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qp_core::AppError;
    use qp_local_storage::SqliteStorage;
    use qp_security_engine::InMemorySecretStore;

    #[tokio::test]
    async fn returns_error_when_connection_is_not_active() {
        let storage = SqliteStorage::in_memory().await.unwrap();
        let secrets = Arc::new(InMemorySecretStore::new());
        let manager = Arc::new(ConnectionManager::new(storage, secrets));
        let engine = MetadataEngine::new(manager);

        let err = engine.list_schemas(Uuid::new_v4()).await.unwrap_err();
        assert!(matches!(err, AppError::ConnectionFailed(_)));
    }
}
