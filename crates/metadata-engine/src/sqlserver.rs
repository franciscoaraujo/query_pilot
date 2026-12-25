use qp_core::{
    AppError, AppResult, ColumnMetadata, ForeignKeyMetadata, IndexMetadata, SchemaInfo, TableKind,
    TableMetadata, TableSummary,
};
use qp_database_drivers::SqlServerEndpoint;

use crate::postgres::annotate_columns;

pub fn is_system_schema(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "sys" | "information_schema" | "guest" | "db_owner" | "db_accessadmin"
            | "db_securityadmin" | "db_ddladmin" | "db_backupoperator"
            | "db_datareader" | "db_datawriter" | "db_denydatareader" | "db_denydatawriter"
    )
}

pub async fn list_schemas(endpoint: &SqlServerEndpoint) -> AppResult<Vec<SchemaInfo>> {
    let mut client = endpoint.open_client().await?;
    let rows = client
        .query("SELECT name FROM sys.schemas ORDER BY name ASC", &[])
        .await
        .map_err(|e| AppError::Storage(format!("failed to list SQL Server schemas: {e}")))?
        .into_first_result()
        .await
        .map_err(|e| AppError::Storage(format!("failed to read SQL Server schemas: {e}")))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if let Some(name) = row.get::<&str, _>("name") {
            out.push(SchemaInfo {
                is_system: is_system_schema(name),
                name: name.to_string(),
            });
        }
    }
    Ok(out)
}

pub async fn list_tables(
    endpoint: &SqlServerEndpoint,
    schema: &str,
) -> AppResult<Vec<TableSummary>> {
    let mut client = endpoint.open_client().await?;
    let rows = client
        .query(
            r#"
            SELECT s.name AS schema_name, o.name AS table_name, o.type AS obj_type
            FROM sys.objects o
            JOIN sys.schemas s ON s.schema_id = o.schema_id
            WHERE s.name = @P1 AND o.type IN ('U', 'V')
            ORDER BY o.type, o.name ASC
            "#,
            &[&schema],
        )
        .await
        .map_err(|e| AppError::Storage(format!("failed to list SQL Server tables: {e}")))?
        .into_first_result()
        .await
        .map_err(|e| AppError::Storage(format!("failed to read SQL Server tables: {e}")))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let obj_type = row.get::<&str, _>("obj_type").unwrap_or("U").trim();
        let kind = if obj_type == "V" {
            TableKind::View
        } else {
            TableKind::Table
        };
        out.push(TableSummary {
            schema: row
                .get::<&str, _>("schema_name")
                .unwrap_or(schema)
                .to_string(),
            name: row.get::<&str, _>("table_name").unwrap_or_default().to_string(),
            kind,
            estimated_rows: None,
        });
    }
    Ok(out)
}

pub async fn get_table_metadata(
    endpoint: &SqlServerEndpoint,
    schema: &str,
    table: &str,
) -> AppResult<TableMetadata> {
    let mut client = endpoint.open_client().await?;

    let col_rows = client
        .query(
            r#"
            SELECT COLUMN_NAME, DATA_TYPE, IS_NULLABLE, COLUMN_DEFAULT, ORDINAL_POSITION
            FROM INFORMATION_SCHEMA.COLUMNS
            WHERE TABLE_SCHEMA = @P1 AND TABLE_NAME = @P2
            ORDER BY ORDINAL_POSITION ASC
            "#,
            &[&schema, &table],
        )
        .await
        .map_err(|e| AppError::Storage(format!("failed to fetch SQL Server columns: {e}")))?
        .into_first_result()
        .await
        .map_err(|e| AppError::Storage(format!("failed to read SQL Server columns: {e}")))?;

    if col_rows.is_empty() {
        return Err(AppError::NotFound(format!(
            "SQL Server relation {schema}.{table} not found"
        )));
    }

    let mut columns: Vec<ColumnMetadata> = col_rows
        .into_iter()
        .map(|row| {
            let dtype = row.get::<&str, _>("DATA_TYPE").unwrap_or_default().to_string();
            let nullable = row
                .get::<&str, _>("IS_NULLABLE")
                .unwrap_or("YES")
                .eq_ignore_ascii_case("YES");
            ColumnMetadata {
                name: row.get::<&str, _>("COLUMN_NAME").unwrap_or_default().to_string(),
                data_type: dtype.clone(),
                udt_name: dtype,
                is_nullable: nullable,
                default_value: row.get::<&str, _>("COLUMN_DEFAULT").map(String::from),
                ordinal_position: row.get::<i32, _>("ORDINAL_POSITION").unwrap_or(0),
                is_primary_key: false,
                is_foreign_key: false,
            }
        })
        .collect();

    let pk_rows = client
        .query(
            r#"
            SELECT c.name AS column_name
            FROM sys.indexes i
            JOIN sys.index_columns ic ON i.object_id = ic.object_id AND i.index_id = ic.index_id
            JOIN sys.columns c ON ic.object_id = c.object_id AND ic.column_id = c.column_id
            JOIN sys.tables t ON i.object_id = t.object_id
            JOIN sys.schemas s ON t.schema_id = s.schema_id
            WHERE i.is_primary_key = 1 AND s.name = @P1 AND t.name = @P2
            ORDER BY ic.key_ordinal ASC
            "#,
            &[&schema, &table],
        )
        .await
        .map_err(|e| AppError::Storage(format!("failed to fetch SQL Server PKs: {e}")))?
        .into_first_result()
        .await
        .map_err(|e| AppError::Storage(format!("failed to read SQL Server PKs: {e}")))?;

    let primary_key_columns: Vec<String> = pk_rows
        .into_iter()
        .filter_map(|r| r.get::<&str, _>("column_name").map(String::from))
        .collect();

    let fk_rows = client
        .query(
            r#"
            SELECT
                fk.name AS constraint_name,
                c1.name AS column_name,
                s2.name AS referenced_schema,
                t2.name AS referenced_table,
                c2.name AS referenced_column
            FROM sys.foreign_keys fk
            JOIN sys.foreign_key_columns fkc ON fk.object_id = fkc.constraint_object_id
            JOIN sys.tables t1 ON fk.parent_object_id = t1.object_id
            JOIN sys.schemas s1 ON t1.schema_id = s1.schema_id
            JOIN sys.columns c1 ON fkc.parent_object_id = c1.object_id AND fkc.parent_column_id = c1.column_id
            JOIN sys.tables t2 ON fk.referenced_object_id = t2.object_id
            JOIN sys.schemas s2 ON t2.schema_id = s2.schema_id
            JOIN sys.columns c2 ON fkc.referenced_object_id = c2.object_id AND fkc.referenced_column_id = c2.column_id
            WHERE s1.name = @P1 AND t1.name = @P2
            ORDER BY fk.name ASC
            "#,
            &[&schema, &table],
        )
        .await
        .map_err(|e| AppError::Storage(format!("failed to fetch SQL Server FKs: {e}")))?
        .into_first_result()
        .await
        .map_err(|e| AppError::Storage(format!("failed to read SQL Server FKs: {e}")))?;

    let foreign_keys: Vec<ForeignKeyMetadata> = fk_rows
        .into_iter()
        .map(|r| ForeignKeyMetadata {
            constraint_name: r
                .get::<&str, _>("constraint_name")
                .unwrap_or_default()
                .to_string(),
            column_name: r.get::<&str, _>("column_name").unwrap_or_default().to_string(),
            referenced_schema: r
                .get::<&str, _>("referenced_schema")
                .unwrap_or("dbo")
                .to_string(),
            referenced_table: r
                .get::<&str, _>("referenced_table")
                .unwrap_or_default()
                .to_string(),
            referenced_column: r
                .get::<&str, _>("referenced_column")
                .unwrap_or_default()
                .to_string(),
        })
        .collect();

    annotate_columns(&mut columns, &primary_key_columns, &foreign_keys);

    Ok(TableMetadata {
        schema: schema.to_string(),
        name: table.to_string(),
        kind: TableKind::Table,
        estimated_rows: None,
        columns,
        primary_key_columns,
        foreign_keys,
        indexes: Vec::<IndexMetadata>::new(),
    })
}
