use std::collections::{HashMap, HashSet};

use qp_core::TableMetadata;
use serde::{Deserialize, Serialize};

/// Supported SQL aggregate functions in the dialect-independent Query Model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AggregateFn {
    Count,
    Sum,
    Avg,
    Min,
    Max,
}

/// Supported JOIN types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JoinType {
    Inner,
    Left,
    Right,
    FullOuter,
    Cross,
}

/// Comparison operators for JOIN ON clauses and WHERE/HAVING filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ComparisonOp {
    Eq,
    Neq,
    Lt,
    Lte,
    Gt,
    Gte,
    Like,
    ILike,
    In,
    IsNull,
    IsNotNull,
}

/// Logical combinator for filter predicates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LogicalOp {
    #[default]
    And,
    Or,
}

/// Sort direction for ORDER BY items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SortDirection {
    #[default]
    Asc,
    Desc,
}

/// Table reference in FROM or JOIN.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRef {
    pub schema: Option<String>,
    pub table: String,
    pub alias: Option<String>,
}

impl TableRef {
    pub fn effective_name(&self) -> &str {
        self.alias.as_deref().unwrap_or(&self.table)
    }
}

/// Column reference optionally qualified by table/alias.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColumnRef {
    pub table_or_alias: Option<String>,
    pub column: String,
}

/// A projected item in SELECT.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectItem {
    pub column: ColumnRef,
    pub aggregate: Option<AggregateFn>,
    pub alias: Option<String>,
}

/// Single condition inside a JOIN ON clause (supports multi-column joins).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinCondition {
    pub left: ColumnRef,
    pub op: ComparisonOp,
    pub right: ColumnRef,
}

/// A JOIN clause linking a target table to the query.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinClause {
    pub join_type: JoinType,
    pub table: TableRef,
    pub conditions: Vec<JoinCondition>,
}

/// Literal or parameterized value in a filter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum FilterValue {
    String(String),
    Number(f64),
    Boolean(bool),
    List(Vec<String>),
}

/// A WHERE or HAVING predicate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterPredicate {
    pub logical_op: LogicalOp,
    pub column: ColumnRef,
    pub op: ComparisonOp,
    pub value: Option<FilterValue>,
}

/// An ORDER BY item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderByItem {
    pub column: ColumnRef,
    pub direction: SortDirection,
}

/// A Common Table Expression (CTE) in a `WITH` clause.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CteClause {
    pub name: String,
    pub query: Box<QueryModel>,
}

/// Dialect-independent canonical representation of a SQL query.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryModel {
    #[serde(default)]
    pub ctes: Vec<CteClause>,
    pub distinct: bool,
    pub from: Option<TableRef>,
    #[serde(default)]
    pub from_subquery: Option<Box<QueryModel>>,
    pub joins: Vec<JoinClause>,
    pub select: Vec<SelectItem>,
    pub filters: Vec<FilterPredicate>,
    pub group_by: Vec<ColumnRef>,
    pub having: Vec<FilterPredicate>,
    pub order_by: Vec<OrderByItem>,
    pub limit: Option<u64>,
    pub offset: Option<u64>,
}

/// Validation result produced by checking a QueryModel against schema metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryValidationResult {
    pub valid: bool,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Validates a `QueryModel` structurally and semantically against known table metadata.
pub fn validate_query_model(
    model: &QueryModel,
    known_tables: &[TableMetadata],
) -> QueryValidationResult {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let Some(from) = &model.from else {
        errors.push("Query must specify a FROM table.".to_string());
        return QueryValidationResult {
            valid: false,
            errors,
            warnings,
        };
    };

    // Map table_or_alias -> TableMetadata when metadata is available.
    let mut alias_map: HashMap<String, &TableMetadata> = HashMap::new();
    let mut register_table = |tref: &TableRef, errs: &mut Vec<String>| {
        let matched = known_tables.iter().find(|meta| {
            meta.name.eq_ignore_ascii_case(&tref.table)
                && tref
                    .schema
                    .as_ref()
                    .map_or(true, |s| meta.schema.eq_ignore_ascii_case(s))
        });

        match matched {
            Some(meta) => {
                alias_map.insert(tref.effective_name().to_lowercase(), meta);
                alias_map.insert(tref.table.to_lowercase(), meta);
            }
            None if !known_tables.is_empty() => {
                errs.push(format!("Unknown table '{}'.", tref.table));
            }
            None => {}
        }
    };

    register_table(from, &mut errors);
    for join in &model.joins {
        register_table(&join.table, &mut errors);
        if join.join_type != JoinType::Cross && join.conditions.is_empty() {
            errors.push(format!(
                "JOIN on '{}' requires at least one ON condition.",
                join.table.table
            ));
        }
    }

    let validate_col = |col: &ColumnRef, context: &str, errs: &mut Vec<String>| {
        if col.column == "*" {
            return;
        }
        if known_tables.is_empty() {
            return;
        }
        if let Some(qualifier) = &col.table_or_alias {
            if let Some(meta) = alias_map.get(&qualifier.to_lowercase()) {
                if !meta
                    .columns
                    .iter()
                    .any(|c| c.name.eq_ignore_ascii_case(&col.column))
                {
                    errs.push(format!(
                        "Unknown column '{}.{}' in {context}.",
                        qualifier, col.column
                    ));
                }
            } else {
                errs.push(format!(
                    "Unknown table or alias '{qualifier}' in {context}."
                ));
            }
        } else {
            let found_in_any = alias_map.values().any(|meta| {
                meta.columns
                    .iter()
                    .any(|c| c.name.eq_ignore_ascii_case(&col.column))
            });
            if !found_in_any && !alias_map.is_empty() {
                errs.push(format!(
                    "Unknown column '{}' in {context}.",
                    col.column
                ));
            }
        }
    };

    if model.select.is_empty() {
        warnings.push("No columns selected; defaulting to SELECT *.".to_string());
    }

    let has_aggregates = model.select.iter().any(|s| s.aggregate.is_some());
    let group_set: HashSet<String> = model
        .group_by
        .iter()
        .map(|c| c.column.to_lowercase())
        .collect();

    for item in &model.select {
        validate_col(&item.column, "SELECT", &mut errors);
        if has_aggregates
            && item.aggregate.is_none()
            && item.column.column != "*"
            && !group_set.contains(&item.column.column.to_lowercase())
        {
            warnings.push(format!(
                "Non-aggregated column '{}' should be included in GROUP BY.",
                item.column.column
            ));
        }
    }

    for filter in &model.filters {
        validate_col(&filter.column, "WHERE", &mut errors);
        if !matches!(filter.op, ComparisonOp::IsNull | ComparisonOp::IsNotNull)
            && filter.value.is_none()
        {
            errors.push(format!(
                "Filter on '{}' requires a comparison value.",
                filter.column.column
            ));
        }
    }

    for grp in &model.group_by {
        validate_col(grp, "GROUP BY", &mut errors);
    }

    for ord in &model.order_by {
        validate_col(&ord.column, "ORDER BY", &mut errors);
    }

    QueryValidationResult {
        valid: errors.is_empty(),
        errors,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qp_core::{ColumnMetadata, TableKind};

    fn sample_users_table() -> TableMetadata {
        TableMetadata {
            schema: "public".into(),
            name: "users".into(),
            kind: TableKind::Table,
            estimated_rows: Some(100),
            primary_key_columns: vec!["id".into()],
            foreign_keys: vec![],
            indexes: vec![],
            columns: vec![
                ColumnMetadata {
                    name: "id".into(),
                    data_type: "uuid".into(),
                    udt_name: "uuid".into(),
                    is_nullable: false,
                    default_value: None,
                    ordinal_position: 1,
                    is_primary_key: true,
                    is_foreign_key: false,
                },
                ColumnMetadata {
                    name: "email".into(),
                    data_type: "text".into(),
                    udt_name: "text".into(),
                    is_nullable: false,
                    default_value: None,
                    ordinal_position: 2,
                    is_primary_key: false,
                    is_foreign_key: false,
                },
            ],
        }
    }

    #[test]
    fn validates_missing_from_and_unknown_column() {
        let empty_res = validate_query_model(&QueryModel::default(), &[]);
        assert!(!empty_res.valid);

        let model = QueryModel {
            from: Some(TableRef {
                schema: Some("public".into()),
                table: "users".into(),
                alias: None,
            }),
            select: vec![SelectItem {
                column: ColumnRef {
                    table_or_alias: Some("users".into()),
                    column: "nonexistent".into(),
                },
                aggregate: None,
                alias: None,
            }],
            ..Default::default()
        };

        let res = validate_query_model(&model, &[sample_users_table()]);
        assert!(!res.valid);
        assert!(res.errors.iter().any(|e| e.contains("nonexistent")));
    }

    #[test]
    fn warns_when_non_aggregated_column_missing_from_group_by() {
        let model = QueryModel {
            from: Some(TableRef {
                schema: Some("public".into()),
                table: "users".into(),
                alias: None,
            }),
            select: vec![
                SelectItem {
                    column: ColumnRef {
                        table_or_alias: Some("users".into()),
                        column: "email".into(),
                    },
                    aggregate: None,
                    alias: None,
                },
                SelectItem {
                    column: ColumnRef {
                        table_or_alias: Some("users".into()),
                        column: "id".into(),
                    },
                    aggregate: Some(AggregateFn::Count),
                    alias: Some("total".into()),
                },
            ],
            ..Default::default()
        };

        let res = validate_query_model(&model, &[sample_users_table()]);
        assert!(res.valid);
        assert_eq!(res.warnings.len(), 1);
    }
}
