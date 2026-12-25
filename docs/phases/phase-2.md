# Fase 2 — Database Explorer

## O que foi implementado

- **Modelos de Metadados (`crates/core/src/metadata.rs`):**
  - `SchemaInfo`, `TableKind` (`Table`, `View`, `MaterializedView`), `TableSummary`, `ColumnMetadata`, `ForeignKeyMetadata`, `IndexMetadata` e `TableMetadata`.
- **Motor de Metadados (`crates/metadata-engine`):**
  - `MetadataEngine` com cache em memória por conexão (`list_schemas`, `list_tables`, `get_table_metadata`, `invalidate_connection`).
  - Queries PostgreSQL via `pg_catalog` e `information_schema` para schemas (distinguindo schemas de sistema), tabelas/views/materialized views com estimativa de linhas, colunas com tipos, nulabilidade e valores default, Primary Keys, Foreign Keys e Índices (incluindo definição SQL via `pg_get_indexdef`).
- **Tauri Commands (`apps/desktop/src-tauri/src/commands/metadata.rs`):**
  - `list_schemas`, `list_tables`, `get_table_metadata` e `refresh_metadata`, além da invalidação automática de cache ao desconectar.
- **Frontend (`apps/desktop/src/`):**
  - Store `useMetadataStore` para árvore de schemas/tabelas/colunas e seleção de tabela.
  - `DatabaseExplorerSidebar` com árvore expansível (Conexão → Schemas → Tabelas/Views → Colunas com ícones de PK/FK e tipos), filtro de schemas de sistema e atualização de metadados.
  - `TableInspector` no workspace central com abas de **Columns**, **Foreign Keys** e **Indexes**.
