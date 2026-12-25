use qp_core::{AppError, AppResult, DbDialect};
use qp_query_model::{
    AggregateFn, ColumnRef, ComparisonOp, FilterPredicate, FilterValue, JoinType, LogicalOp,
    QueryModel, SortDirection, TableRef,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Output of SQL generation containing both readable SQL and parameterized form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedSql {
    pub sql: String,
    pub parameterized_sql: String,
    pub params: Vec<Value>,
}

/// Generates dialect-appropriate SQL from a canonical `QueryModel`.
pub fn generate_sql(dialect: DbDialect, model: &QueryModel) -> AppResult<GeneratedSql> {
    let mut params: Vec<Value> = Vec::new();
    let (sql, parameterized_sql) = generate_query_parts(dialect, model, &mut params)?;
    Ok(GeneratedSql {
        sql,
        parameterized_sql,
        params,
    })
}

fn generate_query_parts(
    dialect: DbDialect,
    model: &QueryModel,
    params: &mut Vec<Value>,
) -> AppResult<(String, String)> {
    if model.from.is_none() && model.from_subquery.is_none() {
        return Err(AppError::Validation(
            "cannot generate SQL without a FROM table or subquery".to_string(),
        ));
    }

    let mut readable_lines: Vec<String> = Vec::new();
    let mut param_lines: Vec<String> = Vec::new();

    // WITH (CTEs)
    if !model.ctes.is_empty() {
        let mut r_ctes = Vec::with_capacity(model.ctes.len());
        let mut p_ctes = Vec::with_capacity(model.ctes.len());
        for cte in &model.ctes {
            let (r_sub, p_sub) = generate_query_parts(dialect, &cte.query, params)?;
            let name = quote_ident(dialect, cte.name.trim());
            r_ctes.push(format!("{name} AS (\n{r_sub}\n)"));
            p_ctes.push(format!("{name} AS (\n{p_sub}\n)"));
        }
        readable_lines.push(format!("WITH {}", r_ctes.join(",\n")));
        param_lines.push(format!("WITH {}", p_ctes.join(",\n")));
    }

    // SELECT
    let distinct_kw = if model.distinct { "DISTINCT " } else { "" };
    let select_list = if model.select.is_empty() {
        "*".to_string()
    } else {
        model
            .select
            .iter()
            .map(|item| {
                let col_expr = format_col(dialect, &item.column);
                let agg_expr = match item.aggregate {
                    Some(AggregateFn::Count) => format!("COUNT({col_expr})"),
                    Some(AggregateFn::Sum) => format!("SUM({col_expr})"),
                    Some(AggregateFn::Avg) => format!("AVG({col_expr})"),
                    Some(AggregateFn::Min) => format!("MIN({col_expr})"),
                    Some(AggregateFn::Max) => format!("MAX({col_expr})"),
                    None => col_expr,
                };
                match &item.alias {
                    Some(alias) if !alias.trim().is_empty() => {
                        format!("{agg_expr} AS {}", quote_ident(dialect, alias.trim()))
                    }
                    _ => agg_expr,
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let select_clause = format!("SELECT {distinct_kw}{select_list}");
    readable_lines.push(select_clause.clone());
    param_lines.push(select_clause);

    // FROM (table or subquery)
    if let Some(sub) = &model.from_subquery {
        let (r_sub, p_sub) = generate_query_parts(dialect, sub, params)?;
        let alias = model
            .from
            .as_ref()
            .and_then(|f| f.alias.as_deref())
            .unwrap_or("sub");
        let q_alias = quote_ident(dialect, alias);
        readable_lines.push(format!("FROM (\n{r_sub}\n) AS {q_alias}"));
        param_lines.push(format!("FROM (\n{p_sub}\n) AS {q_alias}"));
    } else if let Some(from) = &model.from {
        let from_clause = format!("FROM {}", format_table(dialect, from));
        readable_lines.push(from_clause.clone());
        param_lines.push(from_clause);
    }

    // JOINs
    for join in &model.joins {
        let join_kw = match join.join_type {
            JoinType::Inner => "INNER JOIN",
            JoinType::Left => "LEFT JOIN",
            JoinType::Right => "RIGHT JOIN",
            JoinType::FullOuter => "FULL OUTER JOIN",
            JoinType::Cross => "CROSS JOIN",
        };
        let target = format_table(dialect, &join.table);
        let clause = if join.join_type == JoinType::Cross || join.conditions.is_empty() {
            format!("{join_kw} {target}")
        } else {
            let conds = join
                .conditions
                .iter()
                .map(|c| {
                    format!(
                        "{} {} {}",
                        format_col(dialect, &c.left),
                        format_op(dialect, c.op),
                        format_col(dialect, &c.right)
                    )
                })
                .collect::<Vec<_>>()
                .join(" AND ");
            format!("{join_kw} {target} ON {conds}")
        };
        readable_lines.push(clause.clone());
        param_lines.push(clause);
    }

    // WHERE
    if !model.filters.is_empty() {
        let (readable_where, param_where) =
            format_predicates(dialect, &model.filters, params);
        readable_lines.push(format!("WHERE {readable_where}"));
        param_lines.push(format!("WHERE {param_where}"));
    }

    // GROUP BY
    if !model.group_by.is_empty() {
        let cols = model
            .group_by
            .iter()
            .map(|c| format_col(dialect, c))
            .collect::<Vec<_>>()
            .join(", ");
        let grp_clause = format!("GROUP BY {cols}");
        readable_lines.push(grp_clause.clone());
        param_lines.push(grp_clause);
    }

    // HAVING
    if !model.having.is_empty() {
        let (readable_having, param_having) =
            format_predicates(dialect, &model.having, params);
        readable_lines.push(format!("HAVING {readable_having}"));
        param_lines.push(format!("HAVING {param_having}"));
    }

    // ORDER BY
    if !model.order_by.is_empty() {
        let items = model
            .order_by
            .iter()
            .map(|o| {
                let dir = match o.direction {
                    SortDirection::Asc => "ASC",
                    SortDirection::Desc => "DESC",
                };
                format!("{} {dir}", format_col(dialect, &o.column))
            })
            .collect::<Vec<_>>()
            .join(", ");
        let ord_clause = format!("ORDER BY {items}");
        readable_lines.push(ord_clause.clone());
        param_lines.push(ord_clause);
    }

    // LIMIT & OFFSET per dialect
    append_pagination(
        dialect,
        model.limit,
        model.offset,
        &mut readable_lines,
        &mut param_lines,
    );

    Ok((readable_lines.join("\n"), param_lines.join("\n")))
}

fn append_pagination(
    dialect: DbDialect,
    limit: Option<u64>,
    offset: Option<u64>,
    readable: &mut Vec<String>,
    param: &mut Vec<String>,
) {
    match dialect {
        DbDialect::Postgres | DbDialect::Mysql => {
            if let Some(lim) = limit {
                let s = format!("LIMIT {lim}");
                readable.push(s.clone());
                param.push(s);
            }
            if let Some(off) = offset {
                let s = format!("OFFSET {off}");
                readable.push(s.clone());
                param.push(s);
            }
        }
        DbDialect::SqlServer | DbDialect::Oracle => {
            if limit.is_some() || offset.is_some() {
                let off = offset.unwrap_or(0);
                let off_str = format!("OFFSET {off} ROWS");
                readable.push(off_str.clone());
                param.push(off_str);
                if let Some(lim) = limit {
                    let lim_str = format!("FETCH NEXT {lim} ROWS ONLY");
                    readable.push(lim_str.clone());
                    param.push(lim_str);
                }
            }
        }
    }
}

fn format_predicates(
    dialect: DbDialect,
    predicates: &[FilterPredicate],
    params: &mut Vec<Value>,
) -> (String, String) {
    let mut readable_parts = Vec::with_capacity(predicates.len());
    let mut param_parts = Vec::with_capacity(predicates.len());

    for (idx, pred) in predicates.iter().enumerate() {
        let prefix = if idx == 0 {
            String::new()
        } else {
            match pred.logical_op {
                LogicalOp::And => "AND ".to_string(),
                LogicalOp::Or => "OR ".to_string(),
            }
        };

        let col = format_col(dialect, &pred.column);
        let op = format_op(dialect, pred.op);

        let (r_expr, p_expr) = match pred.op {
            ComparisonOp::IsNull | ComparisonOp::IsNotNull => {
                (format!("{col} {op}"), format!("{col} {op}"))
            }
            ComparisonOp::In => {
                let list_vals = match &pred.value {
                    Some(FilterValue::List(items)) => items.clone(),
                    Some(FilterValue::String(s)) => s
                        .split(',')
                        .map(|part| part.trim().to_string())
                        .filter(|p| !p.is_empty())
                        .collect(),
                    _ => Vec::new(),
                };
                let r_list = list_vals
                    .iter()
                    .map(|v| format!("'{}'", escape_sql_str(v)))
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut p_placeholders = Vec::with_capacity(list_vals.len());
                for v in list_vals {
                    params.push(Value::String(v));
                    p_placeholders.push(placeholder(dialect, params.len()));
                }
                (
                    format!("{col} IN ({r_list})"),
                    format!("{col} IN ({})", p_placeholders.join(", ")),
                )
            }
            _ => {
                let (r_val, j_val) = match &pred.value {
                    Some(FilterValue::String(s)) => (
                        format!("'{}'", escape_sql_str(s)),
                        Value::String(s.clone()),
                    ),
                    Some(FilterValue::Number(n)) => {
                        let json_num = serde_json::Number::from_f64(*n)
                            .map(Value::Number)
                            .unwrap_or(Value::Null);
                        (n.to_string(), json_num)
                    }
                    Some(FilterValue::Boolean(b)) => (
                        if *b { "TRUE" } else { "FALSE" }.to_string(),
                        Value::Bool(*b),
                    ),
                    Some(FilterValue::List(items)) => {
                        let joined = items.join(",");
                        (format!("'{}'", escape_sql_str(&joined)), Value::String(joined))
                    }
                    None => ("NULL".to_string(), Value::Null),
                };
                params.push(j_val);
                let ph = placeholder(dialect, params.len());
                (format!("{col} {op} {r_val}"), format!("{col} {op} {ph}"))
            }
        };

        readable_parts.push(format!("{prefix}{r_expr}"));
        param_parts.push(format!("{prefix}{p_expr}"));
    }

    (readable_parts.join(" "), param_parts.join(" "))
}

fn placeholder(dialect: DbDialect, index_1_based: usize) -> String {
    match dialect {
        DbDialect::Postgres => format!("${index_1_based}"),
        DbDialect::Mysql => "?".to_string(),
        DbDialect::SqlServer => format!("@P{index_1_based}"),
        DbDialect::Oracle => format!(":{index_1_based}"),
    }
}

fn escape_sql_str(input: &str) -> String {
    input.replace('\'', "''")
}

fn quote_ident(dialect: DbDialect, ident: &str) -> String {
    match dialect {
        DbDialect::Postgres | DbDialect::Oracle => {
            format!("\"{}\"", ident.replace('"', "\"\""))
        }
        DbDialect::Mysql => format!("`{}`", ident.replace('`', "``")),
        DbDialect::SqlServer => format!("[{}]", ident.replace(']', "]]")),
    }
}

fn format_table(dialect: DbDialect, tref: &TableRef) -> String {
    let base = match &tref.schema {
        Some(schema) if !schema.trim().is_empty() => format!(
            "{}.{}",
            quote_ident(dialect, schema.trim()),
            quote_ident(dialect, tref.table.trim())
        ),
        _ => quote_ident(dialect, tref.table.trim()),
    };

    match &tref.alias {
        Some(alias) if !alias.trim().is_empty() => {
            format!("{base} AS {}", quote_ident(dialect, alias.trim()))
        }
        _ => base,
    }
}

fn format_col(dialect: DbDialect, col: &ColumnRef) -> String {
    if col.column == "*" {
        return match &col.table_or_alias {
            Some(t) if !t.trim().is_empty() => {
                format!("{}.*", quote_ident(dialect, t.trim()))
            }
            _ => "*".to_string(),
        };
    }

    match &col.table_or_alias {
        Some(t) if !t.trim().is_empty() => format!(
            "{}.{}",
            quote_ident(dialect, t.trim()),
            quote_ident(dialect, col.column.trim())
        ),
        _ => quote_ident(dialect, col.column.trim()),
    }
}

fn format_op(dialect: DbDialect, op: ComparisonOp) -> &'static str {
    match op {
        ComparisonOp::Eq => "=",
        ComparisonOp::Neq => "<>",
        ComparisonOp::Lt => "<",
        ComparisonOp::Lte => "<=",
        ComparisonOp::Gt => ">",
        ComparisonOp::Gte => ">=",
        ComparisonOp::Like => "LIKE",
        ComparisonOp::ILike => match dialect {
            DbDialect::Postgres => "ILIKE",
            _ => "LIKE",
        },
        ComparisonOp::In => "IN",
        ComparisonOp::IsNull => "IS NULL",
        ComparisonOp::IsNotNull => "IS NOT NULL",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qp_query_model::{JoinClause, JoinCondition, OrderByItem, SelectItem};

    fn sample_model() -> QueryModel {
        QueryModel {
            ctes: vec![],
            distinct: true,
            from: Some(TableRef {
                schema: Some("public".into()),
                table: "orders".into(),
                alias: Some("o".into()),
            }),
            from_subquery: None,
            joins: vec![JoinClause {
                join_type: JoinType::Left,
                table: TableRef {
                    schema: Some("public".into()),
                    table: "customers".into(),
                    alias: Some("c".into()),
                },
                conditions: vec![JoinCondition {
                    left: ColumnRef {
                        table_or_alias: Some("o".into()),
                        column: "customer_id".into(),
                    },
                    op: ComparisonOp::Eq,
                    right: ColumnRef {
                        table_or_alias: Some("c".into()),
                        column: "id".into(),
                    },
                }],
            }],
            select: vec![
                SelectItem {
                    column: ColumnRef {
                        table_or_alias: Some("c".into()),
                        column: "name".into(),
                    },
                    aggregate: None,
                    alias: Some("customer_name".into()),
                },
                SelectItem {
                    column: ColumnRef {
                        table_or_alias: Some("o".into()),
                        column: "total".into(),
                    },
                    aggregate: Some(AggregateFn::Sum),
                    alias: Some("total_spent".into()),
                },
            ],
            filters: vec![FilterPredicate {
                logical_op: LogicalOp::And,
                column: ColumnRef {
                    table_or_alias: Some("o".into()),
                    column: "status".into(),
                },
                op: ComparisonOp::Eq,
                value: Some(FilterValue::String("paid".into())),
            }],
            group_by: vec![ColumnRef {
                table_or_alias: Some("c".into()),
                column: "name".into(),
            }],
            having: vec![],
            order_by: vec![OrderByItem {
                column: ColumnRef {
                    table_or_alias: Some("o".into()),
                    column: "total".into(),
                },
                direction: SortDirection::Desc,
            }],
            limit: Some(50),
            offset: Some(10),
        }
    }

    #[test]
    fn generates_postgres_sql_and_params() {
        let out = generate_sql(DbDialect::Postgres, &sample_model()).unwrap();
        assert!(out.sql.contains("SELECT DISTINCT \"c\".\"name\" AS \"customer_name\""));
        assert!(out.sql.contains("LEFT JOIN \"public\".\"customers\" AS \"c\" ON \"o\".\"customer_id\" = \"c\".\"id\""));
        assert!(out.sql.contains("WHERE \"o\".\"status\" = 'paid'"));
        assert!(out.sql.contains("LIMIT 50\nOFFSET 10"));
        assert!(out.parameterized_sql.contains("WHERE \"o\".\"status\" = $1"));
        assert_eq!(out.params, vec![Value::String("paid".into())]);
    }

    #[test]
    fn generates_mysql_and_sqlserver_dialects() {
        let model = sample_model();
        let mysql = generate_sql(DbDialect::Mysql, &model).unwrap();
        assert!(mysql.sql.contains("`public`.`orders` AS `o`"));
        assert!(mysql.parameterized_sql.contains("WHERE `o`.`status` = ?"));

        let mssql = generate_sql(DbDialect::SqlServer, &model).unwrap();
        assert!(mssql.sql.contains("[public].[orders] AS [o]"));
        assert!(mssql.sql.contains("OFFSET 10 ROWS\nFETCH NEXT 50 ROWS ONLY"));
        assert!(mssql.parameterized_sql.contains("WHERE [o].[status] = @P1"));
    }

    #[test]
    fn generates_cte_with_clause() {
        use qp_query_model::CteClause;

        let inner = QueryModel {
            from: Some(TableRef {
                schema: Some("public".into()),
                table: "orders".into(),
                alias: None,
            }),
            ..Default::default()
        };
        let outer = QueryModel {
            ctes: vec![CteClause {
                name: "recent_orders".into(),
                query: Box::new(inner),
            }],
            from: Some(TableRef {
                schema: None,
                table: "recent_orders".into(),
                alias: None,
            }),
            ..Default::default()
        };

        let out = generate_sql(DbDialect::Postgres, &outer).unwrap();
        assert!(out.sql.starts_with("WITH \"recent_orders\" AS ("));
        assert!(out.sql.contains("FROM \"recent_orders\""));
    }
}
