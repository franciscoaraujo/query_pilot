use std::collections::{HashMap, VecDeque};

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use qp_core::{AppError, AppResult, ExportFormat, ResultColumn, ResultPage};
use serde_json::{Map, Value};
use sqlx::mysql::MySqlRow;
use sqlx::postgres::PgRow;
use sqlx::{Column, Row, TypeInfo};
use tiberius::ColumnType;
use tokio::sync::RwLock;
use uuid::Uuid;

const MAX_CACHED_RESULTS: usize = 20;

struct StoredResult {
    columns: Vec<ResultColumn>,
    rows: Vec<Vec<Value>>,
}

/// Manages paginated query result sets and CSV/JSON exports without
/// sending unbounded payloads over Tauri IPC.
#[derive(Default)]
pub struct ResultStore {
    inner: RwLock<ResultStoreInner>,
}

#[derive(Default)]
struct ResultStoreInner {
    entries: HashMap<Uuid, StoredResult>,
    order: VecDeque<Uuid>,
}

impl ResultStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn store_result(
        &self,
        execution_id: Uuid,
        columns: Vec<ResultColumn>,
        rows: Vec<Vec<Value>>,
    ) {
        let mut guard = self.inner.write().await;
        if !guard.entries.contains_key(&execution_id) {
            guard.order.push_back(execution_id);
        }
        guard
            .entries
            .insert(execution_id, StoredResult { columns, rows });

        while guard.order.len() > MAX_CACHED_RESULTS {
            if let Some(oldest) = guard.order.pop_front() {
                guard.entries.remove(&oldest);
            }
        }
    }

    pub async fn fetch_page(
        &self,
        execution_id: Uuid,
        page: u32,
        page_size: u32,
    ) -> AppResult<ResultPage> {
        let guard = self.inner.read().await;
        let stored = guard.entries.get(&execution_id).ok_or_else(|| {
            AppError::NotFound(format!("query result {execution_id} not found or expired"))
        })?;

        let size = page_size.clamp(1, 1000) as usize;
        let start = (page as usize).saturating_mul(size);
        let end = start.saturating_add(size).min(stored.rows.len());
        let slice = if start < stored.rows.len() {
            stored.rows[start..end].to_vec()
        } else {
            Vec::new()
        };

        Ok(ResultPage {
            execution_id,
            page,
            page_size: size as u32,
            total_rows: stored.rows.len(),
            rows: slice,
        })
    }

    pub async fn export_string(
        &self,
        execution_id: Uuid,
        format: ExportFormat,
    ) -> AppResult<String> {
        let guard = self.inner.read().await;
        let stored = guard.entries.get(&execution_id).ok_or_else(|| {
            AppError::NotFound(format!("query result {execution_id} not found or expired"))
        })?;

        match format {
            ExportFormat::Csv => Ok(render_csv(&stored.columns, &stored.rows)),
            ExportFormat::Json => render_json(&stored.columns, &stored.rows),
            ExportFormat::Markdown => Ok(render_markdown(&stored.columns, &stored.rows)),
            ExportFormat::SqlInserts => Ok(render_sql_inserts(&stored.columns, &stored.rows)),
        }
    }
}

fn render_markdown(columns: &[ResultColumn], rows: &[Vec<Value>]) -> String {
    if columns.is_empty() {
        return String::new();
    }
    let header = format!(
        "| {} |",
        columns
            .iter()
            .map(|c| c.name.replace('|', "\\|"))
            .collect::<Vec<_>>()
            .join(" | ")
    );
    let sep = format!(
        "| {} |",
        columns.iter().map(|_| "---").collect::<Vec<_>>().join(" | ")
    );
    let mut lines = vec![header, sep];
    for row in rows {
        let cells = row
            .iter()
            .map(|v| match v {
                Value::Null => "NULL".to_string(),
                Value::String(s) => s.replace('|', "\\|").replace('\n', " "),
                other => other.to_string(),
            })
            .collect::<Vec<_>>()
            .join(" | ");
        lines.push(format!("| {cells} |"));
    }
    lines.join("\n")
}

fn render_sql_inserts(columns: &[ResultColumn], rows: &[Vec<Value>]) -> String {
    if columns.is_empty() || rows.is_empty() {
        return String::new();
    }
    let col_list = columns
        .iter()
        .map(|c| format!("\"{}\"", c.name.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(", ");

    rows.iter()
        .map(|row| {
            let vals = row
                .iter()
                .map(|v| match v {
                    Value::Null => "NULL".to_string(),
                    Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.to_string(),
                    Value::Number(n) => n.to_string(),
                    Value::String(s) => format!("'{}'", s.replace('\'', "''")),
                    other => format!("'{}'", other.to_string().replace('\'', "''")),
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("INSERT INTO \"exported_table\" ({col_list}) VALUES ({vals});")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn render_csv(columns: &[ResultColumn], rows: &[Vec<Value>]) -> String {
    let mut out = String::new();
    let header = columns
        .iter()
        .map(|c| csv_escape(&c.name))
        .collect::<Vec<_>>()
        .join(",");
    out.push_str(&header);
    out.push('\n');

    for row in rows {
        let line = row
            .iter()
            .map(|val| match val {
                Value::Null => String::new(),
                Value::String(s) => csv_escape(s),
                other => csv_escape(&other.to_string()),
            })
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&line);
        out.push('\n');
    }

    out
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn render_json(columns: &[ResultColumn], rows: &[Vec<Value>]) -> AppResult<String> {
    let mut objects = Vec::with_capacity(rows.len());
    for row in rows {
        let mut obj = Map::with_capacity(columns.len());
        for (idx, col) in columns.iter().enumerate() {
            let val = row.get(idx).cloned().unwrap_or(Value::Null);
            obj.insert(col.name.clone(), val);
        }
        objects.push(Value::Object(obj));
    }

    serde_json::to_string_pretty(&objects)
        .map_err(|e| AppError::Internal(format!("failed to serialize JSON export: {e}")))
}

/// Extracts column metadata from a PostgreSQL row.
pub fn extract_pg_columns(row: &PgRow) -> Vec<ResultColumn> {
    row.columns()
        .iter()
        .map(|c| ResultColumn {
            name: c.name().to_string(),
            data_type: c.type_info().name().to_string(),
        })
        .collect()
}

/// Decodes a PostgreSQL row into JSON values by inspecting column type names.
pub fn pg_row_to_values(row: &PgRow) -> Vec<Value> {
    let cols = row.columns();
    let mut values = Vec::with_capacity(cols.len());

    for (idx, col) in cols.iter().enumerate() {
        let type_name = col.type_info().name();
        let val = match type_name {
            "BOOL" => row
                .try_get::<Option<bool>, _>(idx)
                .ok()
                .flatten()
                .map(Value::Bool)
                .unwrap_or(Value::Null),
            "INT2" => row
                .try_get::<Option<i16>, _>(idx)
                .ok()
                .flatten()
                .map(|v| Value::Number(v.into()))
                .unwrap_or(Value::Null),
            "INT4" => row
                .try_get::<Option<i32>, _>(idx)
                .ok()
                .flatten()
                .map(|v| Value::Number(v.into()))
                .unwrap_or(Value::Null),
            "INT8" => row
                .try_get::<Option<i64>, _>(idx)
                .ok()
                .flatten()
                .map(|v| Value::Number(v.into()))
                .unwrap_or(Value::Null),
            "FLOAT4" => row
                .try_get::<Option<f32>, _>(idx)
                .ok()
                .flatten()
                .and_then(|v| serde_json::Number::from_f64(f64::from(v)))
                .map(Value::Number)
                .unwrap_or(Value::Null),
            "FLOAT8" => row
                .try_get::<Option<f64>, _>(idx)
                .ok()
                .flatten()
                .and_then(serde_json::Number::from_f64)
                .map(Value::Number)
                .unwrap_or(Value::Null),
            "UUID" => row
                .try_get::<Option<Uuid>, _>(idx)
                .ok()
                .flatten()
                .map(|u| Value::String(u.to_string()))
                .unwrap_or(Value::Null),
            "TIMESTAMPTZ" => row
                .try_get::<Option<DateTime<Utc>>, _>(idx)
                .ok()
                .flatten()
                .map(|dt| Value::String(dt.to_rfc3339()))
                .unwrap_or(Value::Null),
            "TIMESTAMP" => row
                .try_get::<Option<NaiveDateTime>, _>(idx)
                .ok()
                .flatten()
                .map(|dt| Value::String(dt.to_string()))
                .unwrap_or(Value::Null),
            "DATE" => row
                .try_get::<Option<NaiveDate>, _>(idx)
                .ok()
                .flatten()
                .map(|d| Value::String(d.to_string()))
                .unwrap_or(Value::Null),
            "JSON" | "JSONB" => row
                .try_get::<Option<Value>, _>(idx)
                .ok()
                .flatten()
                .unwrap_or(Value::Null),
            "BYTEA" => row
                .try_get::<Option<Vec<u8>>, _>(idx)
                .ok()
                .flatten()
                .map(|bytes| Value::String(format!("<{} bytes>", bytes.len())))
                .unwrap_or(Value::Null),
            _ => row
                .try_get::<Option<String>, _>(idx)
                .ok()
                .flatten()
                .map(Value::String)
                .unwrap_or(Value::Null),
        };
        values.push(val);
    }

    values
}

/// Extracts column metadata from a MySQL row.
pub fn extract_mysql_columns(row: &MySqlRow) -> Vec<ResultColumn> {
    row.columns()
        .iter()
        .map(|c| ResultColumn {
            name: c.name().to_string(),
            data_type: c.type_info().name().to_string(),
        })
        .collect()
}

/// Decodes a MySQL row into JSON values.
pub fn mysql_row_to_values(row: &MySqlRow) -> Vec<Value> {
    let cols = row.columns();
    let mut values = Vec::with_capacity(cols.len());
    for (idx, col) in cols.iter().enumerate() {
        let tname = col.type_info().name();
        let val = match tname {
            "BOOLEAN" | "TINYINT(1)" => row
                .try_get::<Option<bool>, _>(idx)
                .ok()
                .flatten()
                .map(Value::Bool)
                .unwrap_or(Value::Null),
            "TINYINT" | "SMALLINT" | "INT" | "MEDIUMINT" | "BIGINT" => row
                .try_get::<Option<i64>, _>(idx)
                .ok()
                .flatten()
                .map(|v| Value::Number(v.into()))
                .unwrap_or(Value::Null),
            "FLOAT" | "DOUBLE" => row
                .try_get::<Option<f64>, _>(idx)
                .ok()
                .flatten()
                .and_then(serde_json::Number::from_f64)
                .map(Value::Number)
                .unwrap_or(Value::Null),
            _ => row
                .try_get::<Option<String>, _>(idx)
                .ok()
                .flatten()
                .map(Value::String)
                .unwrap_or(Value::Null),
        };
        values.push(val);
    }
    values
}

/// Extracts column metadata from a Tiberius (SQL Server) row.
pub fn extract_tiberius_columns(row: &tiberius::Row) -> Vec<ResultColumn> {
    row.columns()
        .iter()
        .map(|c| ResultColumn {
            name: c.name().to_string(),
            data_type: format!("{:?}", c.column_type()),
        })
        .collect()
}

/// Decodes a Tiberius (SQL Server) row into JSON values.
pub fn tiberius_row_to_values(row: &tiberius::Row) -> Vec<Value> {
    let mut values = Vec::with_capacity(row.len());
    for (idx, col) in row.columns().iter().enumerate() {
        let val = match col.column_type() {
            ColumnType::Bit | ColumnType::Bitn => row
                .try_get::<bool, _>(idx)
                .ok()
                .flatten()
                .map(Value::Bool)
                .unwrap_or(Value::Null),
            ColumnType::Int1 => row
                .try_get::<u8, _>(idx)
                .ok()
                .flatten()
                .map(|n| Value::Number(n.into()))
                .unwrap_or(Value::Null),
            ColumnType::Int2 => row
                .try_get::<i16, _>(idx)
                .ok()
                .flatten()
                .map(|n| Value::Number(n.into()))
                .unwrap_or(Value::Null),
            ColumnType::Int4 => row
                .try_get::<i32, _>(idx)
                .ok()
                .flatten()
                .map(|n| Value::Number(n.into()))
                .unwrap_or(Value::Null),
            ColumnType::Int8 | ColumnType::Intn => row
                .try_get::<i64, _>(idx)
                .ok()
                .flatten()
                .map(|n| Value::Number(n.into()))
                .unwrap_or(Value::Null),
            ColumnType::Float4 => row
                .try_get::<f32, _>(idx)
                .ok()
                .flatten()
                .and_then(|n| serde_json::Number::from_f64(f64::from(n)))
                .map(Value::Number)
                .unwrap_or(Value::Null),
            ColumnType::Float8 | ColumnType::Floatn => row
                .try_get::<f64, _>(idx)
                .ok()
                .flatten()
                .and_then(serde_json::Number::from_f64)
                .map(Value::Number)
                .unwrap_or(Value::Null),
            ColumnType::Guid => row
                .try_get::<uuid::Uuid, _>(idx)
                .ok()
                .flatten()
                .map(|g| Value::String(g.to_string()))
                .unwrap_or(Value::Null),
            ColumnType::BigBinary | ColumnType::BigVarBin | ColumnType::Image => row
                .try_get::<&[u8], _>(idx)
                .ok()
                .flatten()
                .map(|b| Value::String(format!("<{} bytes>", b.len())))
                .unwrap_or(Value::Null),
            _ => row
                .try_get::<&str, _>(idx)
                .ok()
                .flatten()
                .map(|s| Value::String(s.to_string()))
                .unwrap_or(Value::Null),
        };
        values.push(val);
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn result_store_paginates_and_exports_csv_and_json() {
        let store = ResultStore::new();
        let exec_id = Uuid::new_v4();
        let cols = vec![
            ResultColumn {
                name: "id".into(),
                data_type: "INT4".into(),
            },
            ResultColumn {
                name: "name".into(),
                data_type: "TEXT".into(),
            },
        ];
        let rows = vec![
            vec![Value::Number(1.into()), Value::String("Alice, A.".into())],
            vec![Value::Number(2.into()), Value::String("Bob".into())],
            vec![Value::Number(3.into()), Value::Null],
        ];

        store.store_result(exec_id, cols, rows).await;

        let p0 = store.fetch_page(exec_id, 0, 2).await.unwrap();
        assert_eq!(p0.total_rows, 3);
        assert_eq!(p0.rows.len(), 2);

        let p1 = store.fetch_page(exec_id, 1, 2).await.unwrap();
        assert_eq!(p1.rows.len(), 1);

        let csv = store.export_string(exec_id, ExportFormat::Csv).await.unwrap();
        assert!(csv.contains("id,name\n1,\"Alice, A.\"\n2,Bob\n3,\n"));

        let json = store.export_string(exec_id, ExportFormat::Json).await.unwrap();
        assert!(json.contains("\"name\": \"Alice, A.\""));

        let md = store.export_string(exec_id, ExportFormat::Markdown).await.unwrap();
        assert!(md.contains("| id | name |"));
        assert!(md.contains("| 1 | Alice, A. |"));

        let inserts = store.export_string(exec_id, ExportFormat::SqlInserts).await.unwrap();
        assert!(inserts.contains("INSERT INTO \"exported_table\" (\"id\", \"name\") VALUES (1, 'Alice, A.');"));
    }
}
