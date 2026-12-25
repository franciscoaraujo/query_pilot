pub mod providers;

use std::sync::Arc;

use chrono::Utc;
use qp_core::{
    AiCanvasProposal, AiProviderConfig, AiProviderKind, AiTestResult, AppError, AppResult,
    DbDialect, JoinSuggestion, SaveAiProviderInput, TableMetadata,
};
use qp_local_storage::SqliteStorage;
use qp_query_model::{validate_query_model, QueryModel, QueryValidationResult};
use qp_security_engine::{ai_provider_secret_key, SecretStore};
use qp_sql_generator::generate_sql;
use serde::{Deserialize, Serialize};
use tracing::info;
use uuid::Uuid;

use crate::providers::LlmClient;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiQueryProposal {
    pub explanation: String,
    pub model: QueryModel,
    pub sql: String,
    pub validation: QueryValidationResult,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiDebugProposal {
    pub diagnosis: String,
    pub model: Option<QueryModel>,
    pub suggested_sql: Option<String>,
    pub validation: Option<QueryValidationResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceAdvice {
    pub explain_plan: String,
    pub summary: String,
    pub recommendations: Vec<String>,
}

/// Coordinates AI provider configuration, secure API key storage,
/// metadata-only prompt construction, and structured QueryModel generation.
pub struct AiOrchestrator {
    storage: SqliteStorage,
    secrets: Arc<dyn SecretStore>,
    client: LlmClient,
}

impl AiOrchestrator {
    pub fn new(storage: SqliteStorage, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            storage,
            secrets,
            client: LlmClient::new(),
        }
    }

    pub async fn list_providers(&self) -> AppResult<Vec<AiProviderConfig>> {
        let mut list = self.storage.list_ai_providers().await?;
        for item in &mut list {
            let key = ai_provider_secret_key(&item.id.to_string());
            item.has_api_key = self.secrets.has_secret(&key).await.unwrap_or(false);
        }
        Ok(list)
    }

    pub async fn save_provider(&self, input: SaveAiProviderInput) -> AppResult<AiProviderConfig> {
        if input.name.trim().is_empty() {
            return Err(AppError::Validation("provider name is required".into()));
        }
        if input.model.trim().is_empty() {
            return Err(AppError::Validation("model name is required".into()));
        }

        let now = Utc::now();
        let (id, created_at) = match input.id {
            Some(existing_id) => {
                let existing = self.storage.get_ai_provider(existing_id).await?;
                (existing_id, existing.map(|p| p.created_at).unwrap_or(now))
            }
            None => (Uuid::new_v4(), now),
        };

        let endpoint = input
            .endpoint
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| input.kind.default_endpoint())
            .to_string();

        let mut config = AiProviderConfig {
            id,
            name: input.name.trim().to_string(),
            kind: input.kind,
            endpoint,
            model: input.model.trim().to_string(),
            is_active: input.is_active,
            has_api_key: false,
            created_at,
            updated_at: now,
        };

        self.storage.upsert_ai_provider(&config).await?;

        let secret_key = ai_provider_secret_key(&id.to_string());
        if let Some(api_key) = input.api_key {
            if !api_key.trim().is_empty() {
                self.secrets.set_secret(&secret_key, api_key.trim()).await?;
            }
        }
        config.has_api_key = self.secrets.has_secret(&secret_key).await.unwrap_or(false);

        info!(provider_id = %config.id, kind = config.kind.as_str(), "saved AI provider");
        Ok(config)
    }

    pub async fn delete_provider(&self, id: Uuid) -> AppResult<()> {
        let deleted = self.storage.delete_ai_provider(id).await?;
        if !deleted {
            return Err(AppError::NotFound(format!("AI provider {id} not found")));
        }
        let key = ai_provider_secret_key(&id.to_string());
        let _ = self.secrets.delete_secret(&key).await;
        Ok(())
    }

    pub async fn test_provider(&self, id: Uuid) -> AppResult<AiTestResult> {
        let provider = self
            .storage
            .get_ai_provider(id)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("AI provider {id} not found")))?;
        let key = ai_provider_secret_key(&id.to_string());
        let api_key = self.secrets.get_secret(&key).await?;
        self.client
            .test_connection(provider.kind, &provider.endpoint, api_key.as_deref())
            .await
    }

    pub async fn nl_to_query_model(
        &self,
        prompt: &str,
        tables: &[TableMetadata],
        dialect: DbDialect,
    ) -> AppResult<AiQueryProposal> {
        if prompt.trim().is_empty() {
            return Err(AppError::Validation("prompt cannot be empty".into()));
        }
        let (provider, api_key) = self.active_provider().await?;
        let schema_ctx = format_schema_context(tables);

        let system = r#"You are a SQL QueryModel architect. Never return raw SQL directly; return ONLY a valid JSON object with keys:
{
  "explanation": "short explanation",
  "model": {
    "distinct": false,
    "from": { "schema": "public", "table": "orders", "alias": null },
    "joins": [{ "joinType": "inner"|"left"|"right"|"fullOuter"|"cross", "table": { "schema": "public", "table": "customers", "alias": null }, "conditions": [{ "left": { "tableOrAlias": "orders", "column": "customer_id" }, "op": "eq", "right": { "tableOrAlias": "customers", "column": "id" } }] }],
    "select": [{ "column": { "tableOrAlias": "orders", "column": "id" }, "aggregate": null|"COUNT"|"SUM"|"AVG"|"MIN"|"MAX", "alias": null }],
    "filters": [{ "logicalOp": "AND"|"OR", "column": { "tableOrAlias": "orders", "column": "total" }, "op": "gt"|"eq"|"neq"|"lt"|"lte"|"gte"|"like"|"iLike"|"isNull"|"isNotNull", "value": { "kind": "number"|"string"|"boolean", "value": 1000 } }],
    "groupBy": [],
    "having": [],
    "orderBy": [{ "column": { "tableOrAlias": "orders", "column": "total" }, "direction": "ASC"|"DESC" }],
    "limit": 100,
    "offset": null
  }
}
Use ONLY tables and columns from the provided schema metadata."#;

        let user = format!("Schema metadata:\n{schema_ctx}\n\nUser request:\n{prompt}");
        let raw = self
            .client
            .complete(
                provider.kind,
                &provider.endpoint,
                &provider.model,
                api_key.as_deref(),
                system,
                &user,
                true,
            )
            .await?;

        #[derive(Deserialize)]
        struct RawNlResponse {
            explanation: String,
            model: QueryModel,
        }

        let json_str = extract_json_block(&raw);
        let parsed: RawNlResponse = serde_json::from_str(json_str).map_err(|e| {
            AppError::Validation(format!("AI returned invalid QueryModel JSON: {e}"))
        })?;

        let validation = validate_query_model(&parsed.model, tables);
        let generated = generate_sql(dialect, &parsed.model)?;

        Ok(AiQueryProposal {
            explanation: parsed.explanation,
            model: parsed.model,
            sql: generated.sql,
            validation,
        })
    }

    pub async fn explain_sql(&self, sql: &str) -> AppResult<String> {
        if sql.trim().is_empty() {
            return Err(AppError::Validation("SQL cannot be empty".into()));
        }
        let (provider, api_key) = self.active_provider().await?;
        let system = "You are a senior database engineer. Explain the SQL query clearly in Portuguese (Brazil), breaking down tables, joins, filters, aggregations, and ordering.";
        let user = format!("Explain this SQL query:\n```sql\n{sql}\n```");
        self.client
            .complete(
                provider.kind,
                &provider.endpoint,
                &provider.model,
                api_key.as_deref(),
                system,
                &user,
                false,
            )
            .await
    }

    pub async fn debug_sql(
        &self,
        sql: &str,
        error_message: &str,
        tables: &[TableMetadata],
        dialect: DbDialect,
    ) -> AppResult<AiDebugProposal> {
        let (provider, api_key) = self.active_provider().await?;
        let schema_ctx = format_schema_context(tables);

        let system = r#"You are a SQL debugger. Analyze the SQL error using the schema metadata and return ONLY JSON:
{
  "diagnosis": "clear explanation of the bug and fix",
  "model": <optional QueryModel object or null>
}"#;

        let user = format!(
            "Schema metadata:\n{schema_ctx}\n\nFailing SQL:\n{sql}\n\nDatabase error:\n{error_message}"
        );
        let raw = self
            .client
            .complete(
                provider.kind,
                &provider.endpoint,
                &provider.model,
                api_key.as_deref(),
                system,
                &user,
                true,
            )
            .await?;

        #[derive(Deserialize)]
        struct RawDebug {
            diagnosis: String,
            model: Option<QueryModel>,
        }

        let json_str = extract_json_block(&raw);
        let parsed: RawDebug = serde_json::from_str(json_str).map_err(|e| {
            AppError::Validation(format!("AI returned invalid debug JSON: {e}"))
        })?;

        let (suggested_sql, validation) = if let Some(ref m) = parsed.model {
            let v = validate_query_model(m, tables);
            let s = generate_sql(dialect, m).ok().map(|g| g.sql);
            (s, Some(v))
        } else {
            (None, None)
        };

        Ok(AiDebugProposal {
            diagnosis: parsed.diagnosis,
            model: parsed.model,
            suggested_sql,
            validation,
        })
    }

    pub async fn suggest_joins(&self, tables: &[TableMetadata]) -> AppResult<Vec<JoinSuggestion>> {
        if tables.len() < 2 {
            return Ok(vec![]);
        }
        let (provider, api_key) = self.active_provider().await?;
        let schema_ctx = format_schema_context(tables);

        let system = r#"Analyze the table metadata and suggest JOIN relationships. Return ONLY JSON:
{
  "suggestions": [
    {
      "sourceSchema": "public",
      "sourceTable": "orders",
      "sourceColumn": "customer_id",
      "targetSchema": "public",
      "targetTable": "customers",
      "targetColumn": "id",
      "reason": "matching naming/FK pattern"
    }
  ]
}"#;
        let raw = self
            .client
            .complete(
                provider.kind,
                &provider.endpoint,
                &provider.model,
                api_key.as_deref(),
                system,
                &schema_ctx,
                true,
            )
            .await?;

        #[derive(Deserialize)]
        struct RawJoins {
            suggestions: Vec<JoinSuggestion>,
        }

        let parsed: RawJoins = serde_json::from_str(extract_json_block(&raw)).map_err(|e| {
            AppError::Validation(format!("AI returned invalid join suggestions JSON: {e}"))
        })?;
        Ok(parsed.suggestions)
    }

    pub async fn propose_canvas_changes(
        &self,
        prompt: &str,
        tables: &[TableMetadata],
        canvas_tables: &[String],
    ) -> AppResult<AiCanvasProposal> {
        let (provider, api_key) = self.active_provider().await?;
        let schema_ctx = format_schema_context(tables);

        let system = r#"You are a Schema Canvas assistant. Propose canvas actions as ONLY JSON:
{
  "explanation": "what will be changed",
  "actions": [
    { "type": "addTable", "schema": "public", "table": "orders" },
    { "type": "connectTables", "sourceSchema": "public", "sourceTable": "orders", "sourceColumn": "customer_id", "targetSchema": "public", "targetTable": "customers", "targetColumn": "id" }
  ]
}
Supported action types: "addTable", "connectTables", "removeTable"."#;

        let user = format!(
            "Tables currently on canvas: {:?}\n\nAvailable schema metadata:\n{schema_ctx}\n\nInstruction:\n{prompt}",
            canvas_tables
        );
        let raw = self
            .client
            .complete(
                provider.kind,
                &provider.endpoint,
                &provider.model,
                api_key.as_deref(),
                system,
                &user,
                true,
            )
            .await?;

        serde_json::from_str(extract_json_block(&raw)).map_err(|e| {
            AppError::Validation(format!("AI returned invalid canvas proposal JSON: {e}"))
        })
    }

    pub async fn analyze_performance(
        &self,
        sql: &str,
        explain_plan: &str,
        tables: &[TableMetadata],
    ) -> AppResult<PerformanceAdvice> {
        let (provider, api_key) = self.active_provider().await?;
        let schema_ctx = format_schema_context(tables);

        let system = r#"You are a database performance advisor. Analyze the SQL, EXPLAIN plan, and schema indexes, and return ONLY JSON:
{
  "summary": "concise diagnosis in Portuguese (Brazil)",
  "recommendations": ["actionable index or query optimization 1", "..."]
}"#;

        let user = format!(
            "Schema metadata:\n{schema_ctx}\n\nSQL:\n{sql}\n\nEXPLAIN Plan:\n{explain_plan}"
        );
        let raw = self
            .client
            .complete(
                provider.kind,
                &provider.endpoint,
                &provider.model,
                api_key.as_deref(),
                system,
                &user,
                true,
            )
            .await?;

        #[derive(Deserialize)]
        struct RawPerf {
            summary: String,
            recommendations: Vec<String>,
        }

        let parsed: RawPerf = serde_json::from_str(extract_json_block(&raw)).map_err(|e| {
            AppError::Validation(format!("AI returned invalid performance advice JSON: {e}"))
        })?;

        Ok(PerformanceAdvice {
            explain_plan: explain_plan.to_string(),
            summary: parsed.summary,
            recommendations: parsed.recommendations,
        })
    }

    async fn active_provider(&self) -> AppResult<(AiProviderConfig, Option<String>)> {
        let providers = self.storage.list_ai_providers().await?;
        let active = providers
            .into_iter()
            .find(|p| p.is_active)
            .ok_or_else(|| {
                AppError::Validation(
                    "No active AI provider configured. Open AI Settings to configure Ollama, OpenAI, Gemini, or Claude."
                        .into(),
                )
            })?;

        let key = ai_provider_secret_key(&active.id.to_string());
        let api_key = self.secrets.get_secret(&key).await?;
        Ok((active, api_key))
    }
}

/// Formats only table/column/PK/FK metadata (never real data rows) for LLM prompts.
pub fn format_schema_context(tables: &[TableMetadata]) -> String {
    let mut lines = Vec::new();
    for tbl in tables {
        let cols = tbl
            .columns
            .iter()
            .map(|c| {
                let mut flags = Vec::new();
                if c.is_primary_key {
                    flags.push("PK");
                }
                if c.is_foreign_key {
                    flags.push("FK");
                }
                if flags.is_empty() {
                    format!("{}: {}", c.name, c.udt_name)
                } else {
                    format!("{}: {} [{}]", c.name, c.udt_name, flags.join(","))
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(format!("TABLE {}.{} ({})", tbl.schema, tbl.name, cols));
        for fk in &tbl.foreign_keys {
            lines.push(format!(
                "  FK: {}.{} -> {}.{}.{}",
                tbl.name,
                fk.column_name,
                fk.referenced_schema,
                fk.referenced_table,
                fk.referenced_column
            ));
        }
    }
    lines.join("\n")
}

/// Extracts JSON payload from raw or markdown-fenced LLM output.
pub fn extract_json_block(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```json") {
        if let Some(end) = rest.rfind("```") {
            return rest[..end].trim();
        }
    }
    if let Some(rest) = trimmed.strip_prefix("```") {
        if let Some(end) = rest.rfind("```") {
            return rest[..end].trim();
        }
    }
    trimmed
}

#[cfg(test)]
mod tests {
    use super::*;
    use qp_core::{ColumnMetadata, TableKind};
    use qp_security_engine::InMemorySecretStore;

    #[tokio::test]
    async fn provider_crud_keeps_api_key_in_secret_store_only() {
        let storage = SqliteStorage::in_memory().await.unwrap();
        let secrets = Arc::new(InMemorySecretStore::new());
        let orchestrator = AiOrchestrator::new(storage, secrets.clone());

        let saved = orchestrator
            .save_provider(SaveAiProviderInput {
                id: None,
                name: "OpenAI Dev".into(),
                kind: AiProviderKind::OpenAi,
                endpoint: None,
                model: "gpt-4o-mini".into(),
                api_key: Some("sk-test-secret".into()),
                is_active: true,
            })
            .await
            .unwrap();

        assert!(saved.has_api_key);
        assert!(saved.is_active);
        assert_eq!(saved.endpoint, "https://api.openai.com/v1");

        let key = ai_provider_secret_key(&saved.id.to_string());
        assert_eq!(
            secrets.get_secret(&key).await.unwrap().as_deref(),
            Some("sk-test-secret")
        );

        orchestrator.delete_provider(saved.id).await.unwrap();
        assert!(orchestrator.list_providers().await.unwrap().is_empty());
        assert_eq!(secrets.get_secret(&key).await.unwrap(), None);
    }

    #[test]
    fn extracts_fenced_json_and_formats_schema_metadata_only() {
        let fenced = "```json\n{\"ok\": true}\n```";
        assert_eq!(extract_json_block(fenced), "{\"ok\": true}");

        let tbl = TableMetadata {
            schema: "public".into(),
            name: "customers".into(),
            kind: TableKind::Table,
            estimated_rows: Some(42),
            primary_key_columns: vec!["id".into()],
            foreign_keys: vec![],
            indexes: vec![],
            columns: vec![ColumnMetadata {
                name: "id".into(),
                data_type: "uuid".into(),
                udt_name: "uuid".into(),
                is_nullable: false,
                default_value: None,
                ordinal_position: 1,
                is_primary_key: true,
                is_foreign_key: false,
            }],
        };

        let ctx = format_schema_context(&[tbl]);
        assert!(ctx.contains("TABLE public.customers (id: uuid [PK])"));
    }
}
