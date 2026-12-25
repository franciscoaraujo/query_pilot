use qp_core::{AppError, AppResult, DbDialect};
use qp_query_model::{
    AggregateFn, ColumnRef, ComparisonOp, FilterPredicate, FilterValue, JoinClause, JoinCondition,
    JoinType, LogicalOp, OrderByItem, QueryModel, SelectItem, SortDirection, TableRef,
};
use serde::{Deserialize, Serialize};
use sqlparser::ast::{
    BinaryOperator, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, GroupByExpr, Join,
    JoinConstraint, JoinOperator, ObjectName, Query, SelectItem as SqlSelectItem, SetExpr,
    Statement, TableFactor, Value as SqlValue,
};
use sqlparser::dialect::{AnsiDialect, MsSqlDialect, MySqlDialect, PostgreSqlDialect};
use sqlparser::parser::Parser;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParseStatus {
    Full,
    Partial,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParseSqlResult {
    pub status: ParseStatus,
    pub model: Option<QueryModel>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramTableRef {
    pub schema: Option<String>,
    pub table: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramRelation {
    pub source_schema: Option<String>,
    pub source_table: String,
    pub source_column: String,
    pub target_schema: Option<String>,
    pub target_table: String,
    pub target_column: String,
    pub join_type: JoinType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagramFromSql {
    pub tables: Vec<DiagramTableRef>,
    pub relations: Vec<DiagramRelation>,
    pub warnings: Vec<String>,
}

/// Extracts all physical tables and JOIN relationships from a complex SQL query
/// (including CTEs, UNION ALL, and derived subqueries) for Schema Canvas rendering.
pub fn extract_diagram_from_sql(dialect: DbDialect, sql: &str) -> AppResult<DiagramFromSql> {
    let normalized = normalize_psql_vars(sql.trim());
    if normalized.is_empty() {
        return Ok(DiagramFromSql {
            tables: vec![],
            relations: vec![],
            warnings: vec![],
        });
    }

    let statements = match dialect {
        DbDialect::Postgres => Parser::parse_sql(&PostgreSqlDialect {}, &normalized),
        DbDialect::Mysql => Parser::parse_sql(&MySqlDialect {}, &normalized),
        DbDialect::SqlServer => Parser::parse_sql(&MsSqlDialect {}, &normalized),
        DbDialect::Oracle => Parser::parse_sql(&AnsiDialect {}, &normalized),
    }
    .map_err(|e| AppError::Validation(format!("SQL syntax error: {e}")))?;

    let mut tables: Vec<DiagramTableRef> = Vec::new();
    let mut relations: Vec<DiagramRelation> = Vec::new();
    let mut cte_primary_table: std::collections::HashMap<String, DiagramTableRef> =
        std::collections::HashMap::new();

    for stmt in &statements {
        if let Statement::Query(query) = stmt {
            collect_from_query(
                query,
                &mut cte_primary_table,
                &mut tables,
                &mut relations,
            );
        }
    }

    Ok(DiagramFromSql {
        tables,
        relations,
        warnings: vec![],
    })
}

fn normalize_psql_vars(sql: &str) -> String {
    let mut out = String::with_capacity(sql.len());
    let chars: Vec<char> = sql.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == ':' && i + 1 < chars.len() && chars[i + 1] == '\'' {
            i += 2;
            out.push_str("'__param_");
            while i < chars.len() && chars[i] != '\'' {
                out.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                i += 1;
            }
            out.push('\'');
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn collect_from_query(
    query: &Query,
    cte_map: &mut std::collections::HashMap<String, DiagramTableRef>,
    tables: &mut Vec<DiagramTableRef>,
    relations: &mut Vec<DiagramRelation>,
) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            let cte_name = cte.alias.name.value.to_lowercase();
            let before_len = tables.len();
            collect_from_set_expr(&cte.query.body, cte_map, tables, relations);
            if tables.len() > before_len {
                cte_map.insert(cte_name, tables[before_len].clone());
            }
        }
    }

    collect_from_set_expr(&query.body, cte_map, tables, relations);
}

fn collect_from_set_expr(
    body: &SetExpr,
    cte_map: &mut std::collections::HashMap<String, DiagramTableRef>,
    tables: &mut Vec<DiagramTableRef>,
    relations: &mut Vec<DiagramRelation>,
) {
    match body {
        SetExpr::Select(select) => {
            let mut alias_map: std::collections::HashMap<String, DiagramTableRef> =
                std::collections::HashMap::new();

            for twj in &select.from {
                register_factor_for_diagram(
                    &twj.relation,
                    cte_map,
                    &mut alias_map,
                    tables,
                    relations,
                );
                for join in &twj.joins {
                    register_factor_for_diagram(
                        &join.relation,
                        cte_map,
                        &mut alias_map,
                        tables,
                        relations,
                    );
                }

                for join in &twj.joins {
                    let (join_type, constraint) = match &join.join_operator {
                        JoinOperator::Inner(c) => (JoinType::Inner, Some(c)),
                        JoinOperator::LeftOuter(c) => (JoinType::Left, Some(c)),
                        JoinOperator::RightOuter(c) => (JoinType::Right, Some(c)),
                        JoinOperator::FullOuter(c) => (JoinType::FullOuter, Some(c)),
                        JoinOperator::CrossJoin => (JoinType::Cross, None),
                        _ => (JoinType::Inner, None),
                    };

                    if let Some(JoinConstraint::On(expr)) = constraint {
                        let mut conds = Vec::new();
                        extract_join_conditions(&expr, &mut conds);
                        for cond in conds {
                            let left_t = cond
                                .left
                                .table_or_alias
                                .as_ref()
                                .and_then(|k| alias_map.get(&k.to_lowercase()));
                            let right_t = cond
                                .right
                                .table_or_alias
                                .as_ref()
                                .and_then(|k| alias_map.get(&k.to_lowercase()));

                            if let (Some(lt), Some(rt)) = (left_t, right_t) {
                                if lt == rt && cond.left.column == cond.right.column {
                                    continue;
                                }
                                let rel = DiagramRelation {
                                    source_schema: lt.schema.clone(),
                                    source_table: lt.table.clone(),
                                    source_column: cond.left.column,
                                    target_schema: rt.schema.clone(),
                                    target_table: rt.table.clone(),
                                    target_column: cond.right.column,
                                    join_type,
                                };
                                if !relations.contains(&rel) {
                                    relations.push(rel);
                                }
                            }
                        }
                    }
                }
            }
        }
        SetExpr::SetOperation { left, right, .. } => {
            collect_from_set_expr(left, cte_map, tables, relations);
            collect_from_set_expr(right, cte_map, tables, relations);
        }
        SetExpr::Query(inner) => collect_from_query(inner, cte_map, tables, relations),
        _ => {}
    }
}

fn register_factor_for_diagram(
    factor: &TableFactor,
    cte_map: &mut std::collections::HashMap<String, DiagramTableRef>,
    alias_map: &mut std::collections::HashMap<String, DiagramTableRef>,
    tables: &mut Vec<DiagramTableRef>,
    relations: &mut Vec<DiagramRelation>,
) {
    match factor {
        TableFactor::Table { .. } => {
            if let Some(tref) = extract_table_ref(factor, None) {
                let lower_name = tref.table.to_lowercase();
                let resolved = if tref.schema.is_none() {
                    if let Some(cte_target) = cte_map.get(&lower_name) {
                        cte_target.clone()
                    } else {
                        let dref = DiagramTableRef {
                            schema: tref.schema.clone(),
                            table: tref.table.clone(),
                        };
                        if !tables.contains(&dref) {
                            tables.push(dref.clone());
                        }
                        dref
                    }
                } else {
                    let dref = DiagramTableRef {
                        schema: tref.schema.clone(),
                        table: tref.table.clone(),
                    };
                    if !tables.contains(&dref) {
                        tables.push(dref.clone());
                    }
                    dref
                };

                alias_map.insert(lower_name, resolved.clone());
                if let Some(alias) = tref.alias {
                    alias_map.insert(alias.to_lowercase(), resolved);
                }
            }
        }
        TableFactor::Derived { subquery, .. } => {
            collect_from_query(subquery, cte_map, tables, relations);
        }
        _ => {}
    }
}

/// Parses a SQL string into a `QueryModel` when supported, reporting `Partial`
/// when constructs fall outside the visual builder's scope.
pub fn parse_sql_to_model(dialect: DbDialect, sql: &str) -> AppResult<ParseSqlResult> {
    let trimmed = normalize_psql_vars(sql.trim());
    if trimmed.is_empty() {
        return Ok(ParseSqlResult {
            status: ParseStatus::Full,
            model: Some(QueryModel::default()),
            warnings: vec![],
        });
    }

    let statements = match dialect {
        DbDialect::Postgres => Parser::parse_sql(&PostgreSqlDialect {}, &trimmed),
        DbDialect::Mysql => Parser::parse_sql(&MySqlDialect {}, &trimmed),
        DbDialect::SqlServer => Parser::parse_sql(&MsSqlDialect {}, &trimmed),
        DbDialect::Oracle => Parser::parse_sql(&AnsiDialect {}, &trimmed),
    }
    .map_err(|e| AppError::Validation(format!("SQL syntax error: {e}")))?;

    if statements.len() != 1 {
        return Ok(ParseSqlResult {
            status: ParseStatus::Partial,
            model: None,
            warnings: vec![
                "Only single-statement SELECT queries can be synchronized with the Visual Query Builder."
                    .to_string(),
            ],
        });
    }

    let Statement::Query(query) = &statements[0] else {
        return Ok(ParseSqlResult {
            status: ParseStatus::Partial,
            model: None,
            warnings: vec![
                "Non-SELECT statements are preserved in the SQL Editor only.".to_string(),
            ],
        });
    };

    let mut warnings = Vec::new();
    let mut partial = false;

    if query.with.is_some() {
        partial = true;
        warnings.push("CTEs (WITH) are partially represented; full SQL is preserved in the SQL Editor.".into());
    }

    let select = match unwrap_first_select(query.body.as_ref(), &mut partial, &mut warnings) {
        Some(s) => s,
        None => {
            return Ok(ParseSqlResult {
                status: ParseStatus::Partial,
                model: None,
                warnings: vec![
                    "Complex query structure is preserved in the SQL Editor only.".to_string(),
                ],
            });
        }
    };

    let mut model = QueryModel {
        distinct: select.distinct.is_some(),
        ..Default::default()
    };

    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            if let Some(cte_select) = unwrap_first_select(cte.query.body.as_ref(), &mut partial, &mut warnings) {
                let mut cte_model = QueryModel::default();
                populate_select_into_model(cte_select, &mut cte_model, &mut partial, &mut warnings);
                if cte_model.from.is_some() {
                    model.ctes.push(qp_query_model::CteClause {
                        name: cte.alias.name.value.clone(),
                        query: Box::new(cte_model),
                    });
                }
            }
        }
    }

    populate_select_into_model(select, &mut model, &mut partial, &mut warnings);

    // ORDER BY
    if let Some(order_by) = &query.order_by {
        for ord in &order_by.exprs {
            if let Some(col) = extract_column_ref(&ord.expr) {
                model.order_by.push(OrderByItem {
                    column: col,
                    direction: if ord.asc == Some(false) {
                        SortDirection::Desc
                    } else {
                        SortDirection::Asc
                    },
                });
            } else {
                partial = true;
                warnings.push("Complex ORDER BY expression preserved in SQL Editor.".into());
            }
        }
    }

    // LIMIT / OFFSET
    if let Some(lim) = &query.limit {
        if let Some(n) = extract_u64(lim) {
            model.limit = Some(n);
        } else {
            partial = true;
        }
    }
    if let Some(off) = &query.offset {
        if let Some(n) = extract_u64(&off.value) {
            model.offset = Some(n);
        } else {
            partial = true;
        }
    }

    Ok(ParseSqlResult {
        status: if partial {
            ParseStatus::Partial
        } else {
            ParseStatus::Full
        },
        model: Some(model),
        warnings,
    })
}

trait RelationAliasExt {
    fn relation_alias(&self) -> Option<String>;
}

fn unwrap_first_select<'a>(
    body: &'a SetExpr,
    partial: &mut bool,
    warnings: &mut Vec<String>,
) -> Option<&'a sqlparser::ast::Select> {
    match body {
        SetExpr::Select(s) => Some(s.as_ref()),
        SetExpr::SetOperation { left, .. } => {
            *partial = true;
            let msg = "Set operations (UNION/INTERSECT) are partially represented in the Visual Query Builder; full SQL is preserved in the SQL Editor.".to_string();
            if !warnings.contains(&msg) {
                warnings.push(msg);
            }
            unwrap_first_select(left, partial, warnings)
        }
        SetExpr::Query(q) => unwrap_first_select(q.body.as_ref(), partial, warnings),
        _ => None,
    }
}

fn populate_select_into_model(
    select: &sqlparser::ast::Select,
    model: &mut QueryModel,
    partial: &mut bool,
    warnings: &mut Vec<String>,
) {
    if let Some(first_from) = select.from.first() {
        if let Some(tref) = extract_table_ref(&first_from.relation, first_from.relation_alias()) {
            model.from = Some(tref);
        } else {
            *partial = true;
            warnings.push("Derived tables/subqueries in FROM are not represented visually.".into());
        }

        for join in &first_from.joins {
            if let Some(j) = extract_join(join, partial, warnings) {
                model.joins.push(j);
            }
        }
    }

    if select.from.len() > 1 {
        *partial = true;
        warnings.push("Implicit comma-separated FROM tables are partially represented.".into());
    }

    for item in &select.projection {
        match item {
            SqlSelectItem::Wildcard(_) => {}
            SqlSelectItem::QualifiedWildcard(name, _) => {
                model.select.push(SelectItem {
                    column: ColumnRef {
                        table_or_alias: Some(object_name_last(name)),
                        column: "*".into(),
                    },
                    aggregate: None,
                    alias: None,
                });
            }
            SqlSelectItem::UnnamedExpr(expr) => {
                if let Some(si) = extract_select_item(expr, None) {
                    model.select.push(si);
                } else {
                    *partial = true;
                }
            }
            SqlSelectItem::ExprWithAlias { expr, alias } => {
                if let Some(si) = extract_select_item(expr, Some(alias.value.clone())) {
                    model.select.push(si);
                } else {
                    *partial = true;
                }
            }
        }
    }

    if let Some(selection) = &select.selection {
        if !extract_filters(selection, LogicalOp::And, &mut model.filters) {
            *partial = true;
        }
    }

    if let GroupByExpr::Expressions(exprs, _) = &select.group_by {
        for expr in exprs {
            if let Some(col) = extract_column_ref(expr) {
                model.group_by.push(col);
            } else {
                *partial = true;
            }
        }
    }
}

impl RelationAliasExt for sqlparser::ast::TableWithJoins {
    fn relation_alias(&self) -> Option<String> {
        if let TableFactor::Table { alias: Some(a), .. } = &self.relation {
            Some(a.name.value.clone())
        } else {
            None
        }
    }
}

fn extract_table_ref(factor: &TableFactor, alias_override: Option<String>) -> Option<TableRef> {
    let TableFactor::Table { name, alias, .. } = factor else {
        return None;
    };
    let parts: Vec<String> = name.0.iter().map(|id| id.value.clone()).collect();

    let (schema, table) = match parts.as_slice() {
        [t] => (None, t.clone()),
        [s, t] => (Some(s.clone()), t.clone()),
        [.., s, t] => (Some(s.clone()), t.clone()),
        [] => return None,
    };

    Some(TableRef {
        schema,
        table,
        alias: alias_override.or_else(|| alias.as_ref().map(|a| a.name.value.clone())),
    })
}

fn extract_join(
    join: &Join,
    partial: &mut bool,
    warnings: &mut Vec<String>,
) -> Option<JoinClause> {
    let table = extract_table_ref(&join.relation, None).or_else(|| {
        *partial = true;
        warnings.push("Subquery in JOIN is not supported in Visual Query Builder.".into());
        None
    })?;

    let (join_type, constraint) = match &join.join_operator {
        JoinOperator::Inner(c) => (JoinType::Inner, Some(c)),
        JoinOperator::LeftOuter(c) => (JoinType::Left, Some(c)),
        JoinOperator::RightOuter(c) => (JoinType::Right, Some(c)),
        JoinOperator::FullOuter(c) => (JoinType::FullOuter, Some(c)),
        JoinOperator::CrossJoin => (JoinType::Cross, None),
        _ => {
            *partial = true;
            warnings.push("Unsupported JOIN variant defaulted to INNER JOIN.".into());
            (JoinType::Inner, None)
        }
    };

    let mut conditions = Vec::new();
    if let Some(JoinConstraint::On(expr)) = constraint {
        if !extract_join_conditions(&expr, &mut conditions) {
            *partial = true;
            warnings.push("Complex JOIN ON expression partially represented.".into());
        }
    }

    Some(JoinClause {
        join_type,
        table,
        conditions,
    })
}

fn extract_join_conditions(expr: &Expr, out: &mut Vec<JoinCondition>) -> bool {
    match expr {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => extract_join_conditions(left, out) && extract_join_conditions(right, out),
        Expr::BinaryOp { left, op, right } => {
            let (Some(l_col), Some(cmp), Some(r_col)) = (
                extract_column_ref(left),
                map_binary_op(op),
                extract_column_ref(right),
            ) else {
                return false;
            };
            out.push(JoinCondition {
                left: l_col,
                op: cmp,
                right: r_col,
            });
            true
        }
        _ => false,
    }
}

fn extract_select_item(expr: &Expr, alias: Option<String>) -> Option<SelectItem> {
    if let Some(col) = extract_column_ref(expr) {
        return Some(SelectItem {
            column: col,
            aggregate: None,
            alias,
        });
    }

    if let Expr::Function(func) = expr {
        let fn_name = object_name_last(&func.name).to_uppercase();
        let aggregate = match fn_name.as_str() {
            "COUNT" => AggregateFn::Count,
            "SUM" => AggregateFn::Sum,
            "AVG" => AggregateFn::Avg,
            "MIN" => AggregateFn::Min,
            "MAX" => AggregateFn::Max,
            _ => return None,
        };
        if let FunctionArguments::List(arg_list) = &func.args {
            if let Some(FunctionArg::Unnamed(arg_expr)) = arg_list.args.first() {
                let col = match arg_expr {
                    FunctionArgExpr::Wildcard => ColumnRef {
                        table_or_alias: None,
                        column: "*".into(),
                    },
                    FunctionArgExpr::Expr(inner) => extract_column_ref(inner)?,
                    _ => return None,
                };
                return Some(SelectItem {
                    column: col,
                    aggregate: Some(aggregate),
                    alias,
                });
            }
        }
    }

    None
}

fn extract_filters(expr: &Expr, logical_op: LogicalOp, out: &mut Vec<FilterPredicate>) -> bool {
    match expr {
        Expr::Nested(inner) => extract_filters(inner, logical_op, out),
        Expr::BinaryOp {
            left,
            op: BinaryOperator::And,
            right,
        } => {
            extract_filters(left, logical_op, out) && extract_filters(right, LogicalOp::And, out)
        }
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Or,
            right,
        } => extract_filters(left, logical_op, out) && extract_filters(right, LogicalOp::Or, out),
        Expr::BinaryOp { left, op, right } => {
            let (Some(col), Some(cmp), Some(val)) = (
                extract_column_ref(left),
                map_binary_op(op),
                extract_filter_value(right),
            ) else {
                return false;
            };
            out.push(FilterPredicate {
                logical_op,
                column: col,
                op: cmp,
                value: Some(val),
            });
            true
        }
        Expr::IsNull(inner) => {
            let Some(col) = extract_column_ref(inner) else {
                return false;
            };
            out.push(FilterPredicate {
                logical_op,
                column: col,
                op: ComparisonOp::IsNull,
                value: None,
            });
            true
        }
        Expr::IsNotNull(inner) => {
            let Some(col) = extract_column_ref(inner) else {
                return false;
            };
            out.push(FilterPredicate {
                logical_op,
                column: col,
                op: ComparisonOp::IsNotNull,
                value: None,
            });
            true
        }
        _ => false,
    }
}

fn extract_column_ref(expr: &Expr) -> Option<ColumnRef> {
    match expr {
        Expr::Identifier(id) => Some(ColumnRef {
            table_or_alias: None,
            column: id.value.clone(),
        }),
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [t, c] => Some(ColumnRef {
                table_or_alias: Some(t.value.clone()),
                column: c.value.clone(),
            }),
            [.., t, c] => Some(ColumnRef {
                table_or_alias: Some(t.value.clone()),
                column: c.value.clone(),
            }),
            _ => None,
        },
        _ => None,
    }
}

fn extract_filter_value(expr: &Expr) -> Option<FilterValue> {
    match expr {
        Expr::Value(v) => match v {
            SqlValue::SingleQuotedString(s) | SqlValue::DoubleQuotedString(s) => {
                Some(FilterValue::String(s.clone()))
            }
            SqlValue::Number(n, _) => n.parse::<f64>().ok().map(FilterValue::Number),
            SqlValue::Boolean(b) => Some(FilterValue::Boolean(*b)),
            _ => None,
        },
        _ => None,
    }
}

fn extract_u64(expr: &Expr) -> Option<u64> {
    if let Expr::Value(SqlValue::Number(n, _)) = expr {
        return n.parse::<u64>().ok();
    }
    None
}

fn map_binary_op(op: &BinaryOperator) -> Option<ComparisonOp> {
    match op {
        BinaryOperator::Eq => Some(ComparisonOp::Eq),
        BinaryOperator::NotEq => Some(ComparisonOp::Neq),
        BinaryOperator::Lt => Some(ComparisonOp::Lt),
        BinaryOperator::LtEq => Some(ComparisonOp::Lte),
        BinaryOperator::Gt => Some(ComparisonOp::Gt),
        BinaryOperator::GtEq => Some(ComparisonOp::Gte),
        BinaryOperator::PGRegexMatch => Some(ComparisonOp::Like),
        _ => None,
    }
}

fn object_name_last(name: &ObjectName) -> String {
    name.0.last().map(|id| id.value.clone()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_select_fully() {
        let sql = r#"
            SELECT o.id, COUNT(o.id) AS total_orders
            FROM public.orders AS o
            LEFT JOIN public.customers AS c ON o.customer_id = c.id
            WHERE o.status = 'paid'
            GROUP BY o.id
            ORDER BY o.id DESC
            LIMIT 25 OFFSET 5
        "#;

        let res = parse_sql_to_model(DbDialect::Postgres, sql).unwrap();
        assert_eq!(res.status, ParseStatus::Full);
        let model = res.model.unwrap();
        assert_eq!(model.from.as_ref().unwrap().table, "orders");
        assert_eq!(model.joins.len(), 1);
        assert_eq!(model.select.len(), 2);
        assert_eq!(model.filters.len(), 1);
        assert_eq!(model.limit, Some(25));
        assert_eq!(model.offset, Some(5));
    }

    #[test]
    fn marks_cte_as_partial() {
        let sql = "WITH recent AS (SELECT id FROM orders) SELECT id FROM recent";
        let res = parse_sql_to_model(DbDialect::Postgres, sql).unwrap();
        assert_eq!(res.status, ParseStatus::Partial);
        assert!(!res.warnings.is_empty());
    }

    #[test]
    fn extracts_diagram_from_complex_cte_and_union_all_query() {
        let sql = r#"
WITH periodo AS (
    SELECT :'ini'::timestamp AS ini, :'fim'::timestamp AS fim, upper(:'uf') AS uf
),
endereco AS (
    SELECT DISTINCT ON (a.merchant_id) a.*
      FROM core.merchant_address a
     ORDER BY a.merchant_id, a.is_main_address DESC NULLS LAST, a.id
),
operacoes AS (
    SELECT t.*, e.state AS uf_lojista
      FROM core.transaction t
      JOIN endereco e ON e.merchant_id = t.merchant_id
      JOIN periodo p ON t.created_at >= p.ini AND t.created_at < p.fim AND e.state = p.uf
     WHERE t.status IN ('APPROVED', 'SETTLEMENT_SENT')
)
SELECT 'CLIENTE' AS bloco, m.document
  FROM core.merchant m JOIN endereco e ON e.merchant_id = m.id
UNION ALL
SELECT 'OPERACAO', m.document
  FROM operacoes o JOIN core.merchant m ON m.id = o.merchant_id
ORDER BY bloco;
"#;

        let diagram = extract_diagram_from_sql(DbDialect::Postgres, sql).unwrap();
        let table_names: Vec<_> = diagram.tables.iter().map(|t| t.table.as_str()).collect();
        assert!(table_names.contains(&"merchant_address"));
        assert!(table_names.contains(&"transaction"));
        assert!(table_names.contains(&"merchant"));
        assert!(!diagram.relations.is_empty());
    }
}
