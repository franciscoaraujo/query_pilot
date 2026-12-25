use std::collections::HashSet;

use qp_core::{
    AppError, AppResult, ColumnMetadata, ForeignKeyMetadata, IndexMetadata, SchemaInfo, TableKind,
    TableMetadata, TableSummary,
};
use sqlx::{PgPool, Row};
use tracing::debug;

pub fn is_system_schema(name: &str) -> bool {
    name == "information_schema" || name.starts_with("pg_")
}

pub fn map_relkind(relkind: &str) -> Option<TableKind> {
    match relkind {
        "r" | "p" => Some(TableKind::Table),
        "v" => Some(TableKind::View),
        "m" => Some(TableKind::MaterializedView),
        _ => None,
    }
}

/// Applies primary-key and foreign-key participation flags to a column list.
pub fn annotate_columns(
    columns: &mut [ColumnMetadata],
    primary_key_columns: &[String],
    foreign_keys: &[ForeignKeyMetadata],
) {
    let pk_set: HashSet<&str> = primary_key_columns.iter().map(String::as_str).collect();
    let fk_set: HashSet<&str> = foreign_keys
        .iter()
        .map(|fk| fk.column_name.as_str())
        .collect();

    for col in columns.iter_mut() {
        col.is_primary_key = pk_set.contains(col.name.as_str());
        col.is_foreign_key = fk_set.contains(col.name.as_str());
    }
}

pub async fn list_schemas(pool: &PgPool) -> AppResult<Vec<SchemaInfo>> {
    debug!("listing PostgreSQL schemas");
    let rows = sqlx::query(
        r#"
        SELECT nspname AS name
        FROM pg_namespace
        ORDER BY
            CASE
                WHEN nspname = 'public' THEN 0
                WHEN nspname = 'information_schema' OR nspname LIKE 'pg_%' THEN 2
                ELSE 1
            END,
            nspname ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to list PostgreSQL schemas: {e}")))?;

    let mut schemas = Vec::with_capacity(rows.len());
    for row in rows {
        let name: String = row
            .try_get("name")
            .map_err(|e| AppError::Storage(format!("failed to decode schema name: {e}")))?;
        let is_system = is_system_schema(&name);
        schemas.push(SchemaInfo { name, is_system });
    }

    Ok(schemas)
}

pub async fn list_tables(pool: &PgPool, schema: &str) -> AppResult<Vec<TableSummary>> {
    debug!(schema = %schema, "listing PostgreSQL tables and views");
    let rows = sqlx::query(
        r#"
        SELECT
            n.nspname AS schema_name,
            c.relname AS table_name,
            c.relkind::text AS relkind,
            CASE
                WHEN c.reltuples >= 0 THEN c.reltuples::bigint
                ELSE NULL
            END AS estimated_rows
        FROM pg_class c
        JOIN pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = $1
          AND c.relkind IN ('r', 'p', 'v', 'm')
        ORDER BY c.relkind, c.relname ASC
        "#,
    )
    .bind(schema)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to list PostgreSQL tables: {e}")))?;

    let mut tables = Vec::with_capacity(rows.len());
    for row in rows {
        let relkind: String = row
            .try_get("relkind")
            .map_err(|e| AppError::Storage(format!("failed to decode relkind: {e}")))?;
        let Some(kind) = map_relkind(&relkind) else {
            continue;
        };

        tables.push(TableSummary {
            schema: row
                .try_get("schema_name")
                .map_err(|e| AppError::Storage(format!("failed to decode schema_name: {e}")))?,
            name: row
                .try_get("table_name")
                .map_err(|e| AppError::Storage(format!("failed to decode table_name: {e}")))?,
            kind,
            estimated_rows: row.try_get("estimated_rows").ok().flatten(),
        });
    }

    Ok(tables)
}

pub async fn get_table_metadata(
    pool: &PgPool,
    schema: &str,
    table: &str,
) -> AppResult<TableMetadata> {
    debug!(schema = %schema, table = %table, "fetching PostgreSQL table metadata");

    let rel_row = sqlx::query(
        r#"
        SELECT
            c.oid,
            c.relkind::text AS relkind,
            CASE
                WHEN c.reltuples >= 0 THEN c.reltuples::bigint
                ELSE NULL
            END AS estimated_rows
        FROM pg_class c
        JOIN pg_namespace n ON n.oid = c.relnamespace
        WHERE n.nspname = $1 AND c.relname = $2
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch table relation: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("relation {schema}.{table} not found")))?;

    let relkind: String = rel_row
        .try_get("relkind")
        .map_err(|e| AppError::Storage(format!("failed to decode relkind: {e}")))?;
    let kind = map_relkind(&relkind).ok_or_else(|| {
        AppError::Validation(format!("{schema}.{table} is not a supported table or view"))
    })?;
    let estimated_rows: Option<i64> = rel_row.try_get("estimated_rows").ok().flatten();

    let mut columns = fetch_columns(pool, schema, table).await?;
    let primary_key_columns = fetch_primary_keys(pool, schema, table).await?;
    let foreign_keys = fetch_foreign_keys(pool, schema, table).await?;
    let indexes = fetch_indexes(pool, schema, table).await?;

    annotate_columns(&mut columns, &primary_key_columns, &foreign_keys);

    Ok(TableMetadata {
        schema: schema.to_string(),
        name: table.to_string(),
        kind,
        estimated_rows,
        columns,
        primary_key_columns,
        foreign_keys,
        indexes,
    })
}

async fn fetch_columns(
    pool: &PgPool,
    schema: &str,
    table: &str,
) -> AppResult<Vec<ColumnMetadata>> {
    let rows = sqlx::query(
        r#"
        SELECT
            column_name,
            data_type,
            udt_name,
            is_nullable = 'YES' AS is_nullable,
            column_default,
            ordinal_position::int4 AS ordinal_position
        FROM information_schema.columns
        WHERE table_schema = $1 AND table_name = $2
        ORDER BY ordinal_position ASC
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch columns: {e}")))?;

    let mut columns = Vec::with_capacity(rows.len());
    for row in rows {
        columns.push(ColumnMetadata {
            name: row
                .try_get("column_name")
                .map_err(|e| AppError::Storage(format!("failed to decode column_name: {e}")))?,
            data_type: row
                .try_get("data_type")
                .map_err(|e| AppError::Storage(format!("failed to decode data_type: {e}")))?,
            udt_name: row
                .try_get("udt_name")
                .map_err(|e| AppError::Storage(format!("failed to decode udt_name: {e}")))?,
            is_nullable: row.try_get("is_nullable").unwrap_or(true),
            default_value: row.try_get("column_default").ok().flatten(),
            ordinal_position: row.try_get("ordinal_position").unwrap_or(0),
            is_primary_key: false,
            is_foreign_key: false,
        });
    }

    Ok(columns)
}

async fn fetch_primary_keys(
    pool: &PgPool,
    schema: &str,
    table: &str,
) -> AppResult<Vec<String>> {
    let rows = sqlx::query(
        r#"
        SELECT a.attname AS column_name
        FROM pg_index i
        JOIN pg_class c ON c.oid = i.indrelid
        JOIN pg_namespace n ON n.oid = c.relnamespace
        JOIN unnest(i.indkey) WITH ORDINALITY AS k(attnum, ord) ON true
        JOIN pg_attribute a ON a.attrelid = c.oid AND a.attnum = k.attnum
        WHERE n.nspname = $1
          AND c.relname = $2
          AND i.indisprimary
        ORDER BY k.ord ASC
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch primary keys: {e}")))?;

    rows.into_iter()
        .map(|row| {
            row.try_get("column_name")
                .map_err(|e| AppError::Storage(format!("failed to decode pk column: {e}")))
        })
        .collect()
}

async fn fetch_foreign_keys(
    pool: &PgPool,
    schema: &str,
    table: &str,
) -> AppResult<Vec<ForeignKeyMetadata>> {
    let rows = sqlx::query(
        r#"
        SELECT
            con.conname AS constraint_name,
            src_att.attname AS column_name,
            ref_ns.nspname AS referenced_schema,
            ref_cls.relname AS referenced_table,
            ref_att.attname AS referenced_column
        FROM pg_constraint con
        JOIN pg_class src_cls ON src_cls.oid = con.conrelid
        JOIN pg_namespace src_ns ON src_ns.oid = src_cls.relnamespace
        JOIN pg_class ref_cls ON ref_cls.oid = con.confrelid
        JOIN pg_namespace ref_ns ON ref_ns.oid = ref_cls.relnamespace
        JOIN unnest(con.conkey, con.confkey) WITH ORDINALITY AS cols(src_attnum, ref_attnum, ord) ON true
        JOIN pg_attribute src_att ON src_att.attrelid = src_cls.oid AND src_att.attnum = cols.src_attnum
        JOIN pg_attribute ref_att ON ref_att.attrelid = ref_cls.oid AND ref_att.attnum = cols.ref_attnum
        WHERE con.contype = 'f'
          AND src_ns.nspname = $1
          AND src_cls.relname = $2
        ORDER BY con.conname ASC, cols.ord ASC
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch foreign keys: {e}")))?;

    let mut fks = Vec::with_capacity(rows.len());
    for row in rows {
        fks.push(ForeignKeyMetadata {
            constraint_name: row
                .try_get("constraint_name")
                .map_err(|e| AppError::Storage(format!("failed to decode fk name: {e}")))?,
            column_name: row
                .try_get("column_name")
                .map_err(|e| AppError::Storage(format!("failed to decode fk col: {e}")))?,
            referenced_schema: row
                .try_get("referenced_schema")
                .map_err(|e| AppError::Storage(format!("failed to decode fk ref_schema: {e}")))?,
            referenced_table: row
                .try_get("referenced_table")
                .map_err(|e| AppError::Storage(format!("failed to decode fk ref_table: {e}")))?,
            referenced_column: row
                .try_get("referenced_column")
                .map_err(|e| AppError::Storage(format!("failed to decode fk ref_col: {e}")))?,
        });
    }

    Ok(fks)
}

async fn fetch_indexes(pool: &PgPool, schema: &str, table: &str) -> AppResult<Vec<IndexMetadata>> {
    let rows = sqlx::query(
        r#"
        SELECT
            idx_cls.relname AS index_name,
            i.indisunique AS is_unique,
            i.indisprimary AS is_primary,
            ARRAY(
                SELECT a.attname
                FROM unnest(i.indkey) WITH ORDINALITY AS k(attnum, ord)
                JOIN pg_attribute a ON a.attrelid = tbl_cls.oid AND a.attnum = k.attnum
                ORDER BY k.ord ASC
            ) AS columns,
            pg_get_indexdef(idx_cls.oid) AS definition
        FROM pg_index i
        JOIN pg_class tbl_cls ON tbl_cls.oid = i.indrelid
        JOIN pg_namespace ns ON ns.oid = tbl_cls.relnamespace
        JOIN pg_class idx_cls ON idx_cls.oid = i.indexrelid
        WHERE ns.nspname = $1
          AND tbl_cls.relname = $2
        ORDER BY i.indisprimary DESC, idx_cls.relname ASC
        "#,
    )
    .bind(schema)
    .bind(table)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Storage(format!("failed to fetch indexes: {e}")))?;

    let mut indexes = Vec::with_capacity(rows.len());
    for row in rows {
        indexes.push(IndexMetadata {
            name: row
                .try_get("index_name")
                .map_err(|e| AppError::Storage(format!("failed to decode index_name: {e}")))?,
            is_unique: row.try_get("is_unique").unwrap_or(false),
            is_primary: row.try_get("is_primary").unwrap_or(false),
            columns: row.try_get("columns").unwrap_or_default(),
            definition: row.try_get("definition").ok(),
        });
    }

    Ok(indexes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_schema_detection() {
        assert!(is_system_schema("information_schema"));
        assert!(is_system_schema("pg_catalog"));
        assert!(is_system_schema("pg_toast"));
        assert!(!is_system_schema("public"));
        assert!(!is_system_schema("analytics"));
    }

    #[test]
    fn relkind_mapping() {
        assert_eq!(map_relkind("r"), Some(TableKind::Table));
        assert_eq!(map_relkind("p"), Some(TableKind::Table));
        assert_eq!(map_relkind("v"), Some(TableKind::View));
        assert_eq!(map_relkind("m"), Some(TableKind::MaterializedView));
        assert_eq!(map_relkind("i"), None);
    }

    #[test]
    fn annotate_columns_sets_pk_and_fk_flags() {
        let mut cols = vec![
            ColumnMetadata {
                name: "id".into(),
                data_type: "uuid".into(),
                udt_name: "uuid".into(),
                is_nullable: false,
                default_value: None,
                ordinal_position: 1,
                is_primary_key: false,
                is_foreign_key: false,
            },
            ColumnMetadata {
                name: "customer_id".into(),
                data_type: "uuid".into(),
                udt_name: "uuid".into(),
                is_nullable: false,
                default_value: None,
                ordinal_position: 2,
                is_primary_key: false,
                is_foreign_key: false,
            },
            ColumnMetadata {
                name: "total".into(),
                data_type: "numeric".into(),
                udt_name: "numeric".into(),
                is_nullable: true,
                default_value: None,
                ordinal_position: 3,
                is_primary_key: false,
                is_foreign_key: false,
            },
        ];

        let pks = vec!["id".to_string()];
        let fks = vec![ForeignKeyMetadata {
            constraint_name: "fk_orders_customer".into(),
            column_name: "customer_id".into(),
            referenced_schema: "public".into(),
            referenced_table: "customers".into(),
            referenced_column: "id".into(),
        }];

        annotate_columns(&mut cols, &pks, &fks);
        assert!(cols[0].is_primary_key);
        assert!(!cols[0].is_foreign_key);
        assert!(!cols[1].is_primary_key);
        assert!(cols[1].is_foreign_key);
        assert!(!cols[2].is_primary_key);
        assert!(!cols[2].is_foreign_key);
    }
}
