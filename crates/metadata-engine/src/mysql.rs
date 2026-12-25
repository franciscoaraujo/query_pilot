use qp_core::{
    AppError, AppResult, ColumnMetadata, ForeignKeyMetadata, IndexMetadata, SchemaInfo, TableKind,
    TableMetadata, TableSummary,
};
use sqlx::{MySqlPool, Row};

use crate::postgres::annotate_columns;

pub fn is_system_schema(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "information_schema" | "mysql" | "performance_schema" | "sys"
    )
}

pub async fn list_schemas(pool: &MySqlPool) -> AppResult<Vec<SchemaInfo>> {
    let rows = sqlx::query(
        "SELECT SCHEMA_NAME AS name FROM information_schema.SCHEMATA ORDER BY SCHEMA_NAME ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to list MySQL schemas: {e}")))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let name: String = row
            .try_get("name")
            .map_err(|e| AppError::Storage(format!("failed to decode MySQL schema: {e}")))?;
        let is_system = is_system_schema(&name);
        out.push(SchemaInfo { name, is_system });
    }
    Ok(out)
}

pub async fn list_tables(pool: &MySqlPool, schema: &str) -> AppResult<Vec<TableSummary>> {
    let rows = sqlx::query(
        r#"
        SELECT TABLE_SCHEMA AS schema_name, TABLE_NAME AS table_name, TABLE_TYPE AS table_type, TABLE_ROWS AS table_rows
        FROM information_schema.TABLES
        WHERE TABLE_SCHEMA = ?
        ORDER BY TABLE_TYPE, TABLE_NAME ASC
        "#,
    )
    .bind(schema)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to list MySQL tables: {e}")))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let ttype: String = row.try_get("table_type").unwrap_or_default();
        let kind = if ttype.eq_ignore_ascii_case("VIEW") {
            TableKind::View
        } else {
            TableKind::Table
        };
        let est: Option<u64> = row.try_get("table_rows").ok().flatten();
        out.push(TableSummary {
            schema: row.try_get("schema_name").unwrap_or_else(|_| schema.into()),
            name: row.try_get("table_name").unwrap_or_default(),
            kind,
            estimated_rows: est.map(|v| v as i64),
        });
    }
    Ok(out)
}

pub async fn get_table_metadata(
    pool: &MySqlPool,
    schema: &str,
    table: &str,
) -> AppResult<TableMetadata> {
    let col_rows = sqlx::query(
        r#"
        SELECT COLUMN_NAME, DATA_TYPE, COLUMN_TYPE, IS_NULLABLE, COLUMN_DEFAULT, ORDINAL_POSITION
        FROM information_schema.COLUMNS
        WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?
        ORDER BY ORDINAL_POSITION ASC
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch MySQL columns: {e}")))?;

    if col_rows.is_empty() {
        return Err(AppError::NotFound(format!(
            "MySQL table {schema}.{table} not found"
        )));
    }

    let mut columns: Vec<ColumnMetadata> = col_rows
        .into_iter()
        .map(|row| {
            let nullable_str: String = row.try_get("IS_NULLABLE").unwrap_or_default();
            let ord: u32 = row.try_get("ORDINAL_POSITION").unwrap_or(0);
            ColumnMetadata {
                name: row.try_get("COLUMN_NAME").unwrap_or_default(),
                data_type: row.try_get("DATA_TYPE").unwrap_or_default(),
                udt_name: row.try_get("COLUMN_TYPE").unwrap_or_default(),
                is_nullable: nullable_str.eq_ignore_ascii_case("YES"),
                default_value: row.try_get("COLUMN_DEFAULT").ok().flatten(),
                ordinal_position: ord as i32,
                is_primary_key: false,
                is_foreign_key: false,
            }
        })
        .collect();

    let pk_rows = sqlx::query(
        r#"
        SELECT COLUMN_NAME
        FROM information_schema.KEY_COLUMN_USAGE
        WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? AND CONSTRAINT_NAME = 'PRIMARY'
        ORDER BY ORDINAL_POSITION ASC
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch MySQL PKs: {e}")))?;

    let primary_key_columns: Vec<String> = pk_rows
        .into_iter()
        .filter_map(|r| r.try_get::<String, _>("COLUMN_NAME").ok())
        .collect();

    let fk_rows = sqlx::query(
        r#"
        SELECT CONSTRAINT_NAME, COLUMN_NAME, REFERENCED_TABLE_SCHEMA, REFERENCED_TABLE_NAME, REFERENCED_COLUMN_NAME
        FROM information_schema.KEY_COLUMN_USAGE
        WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ? AND REFERENCED_TABLE_NAME IS NOT NULL
        ORDER BY CONSTRAINT_NAME, ORDINAL_POSITION ASC
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch MySQL FKs: {e}")))?;

    let foreign_keys: Vec<ForeignKeyMetadata> = fk_rows
        .into_iter()
        .map(|r| ForeignKeyMetadata {
            constraint_name: r.try_get("CONSTRAINT_NAME").unwrap_or_default(),
            column_name: r.try_get("COLUMN_NAME").unwrap_or_default(),
            referenced_schema: r
                .try_get("REFERENCED_TABLE_SCHEMA")
                .unwrap_or_else(|_| schema.into()),
            referenced_table: r.try_get("REFERENCED_TABLE_NAME").unwrap_or_default(),
            referenced_column: r.try_get("REFERENCED_COLUMN_NAME").unwrap_or_default(),
        })
        .collect();

    let idx_rows = sqlx::query(
        r#"
        SELECT INDEX_NAME, NON_UNIQUE, COLUMN_NAME
        FROM information_schema.STATISTICS
        WHERE TABLE_SCHEMA = ? AND TABLE_NAME = ?
        ORDER BY INDEX_NAME, SEQ_IN_INDEX ASC
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch MySQL indexes: {e}")))?;

    let mut indexes: Vec<IndexMetadata> = Vec::new();
    for r in idx_rows {
        let name: String = r.try_get("INDEX_NAME").unwrap_or_default();
        let non_unique: i64 = r.try_get("NON_UNIQUE").unwrap_or(1);
        let col: String = r.try_get("COLUMN_NAME").unwrap_or_default();
        if let Some(existing) = indexes.iter_mut().find(|i| i.name == name) {
            existing.columns.push(col);
        } else {
            indexes.push(IndexMetadata {
                is_primary: name == "PRIMARY",
                is_unique: non_unique == 0,
                name,
                columns: vec![col],
                definition: None,
            });
        }
    }

    annotate_columns(&mut columns, &primary_key_columns, &foreign_keys);

    Ok(TableMetadata {
        schema: schema.to_string(),
        name: table.to_string(),
        kind: TableKind::Table,
        estimated_rows: None,
        columns,
        primary_key_columns,
        foreign_keys,
        indexes,
    })
}
