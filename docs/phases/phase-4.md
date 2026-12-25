# Fase 4 — Visual Query Builder

## O que foi implementado

- **Query Model (`crates/query-model`):**
  - Modelo intermediário independente de dialeto SQL (`QueryModel`, `TableRef`, `ColumnRef`, `SelectItem`, `JoinClause`, `JoinCondition`, `FilterPredicate`, `OrderByItem`, `AggregateFn`, `JoinType`, `ComparisonOp`).
  - Validação semântica (`validate_query_model`) contra metadados de tabelas e colunas, incluindo verificação de `GROUP BY` para colunas não agregadas.
- **SQL Generator (`crates/sql-generator`):**
  - Geração de SQL legível e parametrizado (`sql` + `parameterizedSql` + `params`) para múltiplos dialetos (`Postgres`, `Mysql`, `SqlServer`, `Oracle`), com quoting de identificadores e paginação específica por dialeto.
- **SQL Parser (`crates/sql-parser`):**
  - Parsing via `sqlparser-rs` (`parse_sql_to_model`) com classificação `Full` vs. `Partial` quando o SQL contém CTEs, subqueries ou expressões complexas.
- **Tauri Commands (`apps/desktop/src-tauri/src/commands/query.rs`):**
  - `build_sql_from_model`, `parse_sql_to_model_cmd` e `validate_query_model_cmd`.
- **Frontend (`apps/desktop/src/features/query-builder/`):**
  - `useQueryBuilderStore.ts` e `VisualQueryBuilder.tsx` integrados ao `AppShell` com seleção de `FROM`, importação direta do Schema Canvas, `JOIN`s (`INNER`, `LEFT`, `RIGHT`, `FULL OUTER`, `CROSS`) com múltiplas condições `ON`, colunas com agregações/aliases, `GROUP BY`, `WHERE` (`AND`/`OR`), `ORDER BY`, `LIMIT/OFFSET` e preview SQL em tempo real com status de validação.
