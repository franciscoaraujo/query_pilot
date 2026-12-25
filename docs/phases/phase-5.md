# Fase 5 — SQL Editor e Execução

## O que foi implementado

- **Segurança & Histórico (`crates/security-engine` e `crates/local-storage`):**
  - `validate_sql_safety`: validação pré-execução que bloqueia comandos destrutivos/escrita em conexões *read-only* ou sem permissão explícita.
  - Tabela `query_history` no SQLite local com `record_query_history` e `list_query_history` (com filtro por texto e conexão).
- **Result Processor (`crates/result-processor`):**
  - `ResultStore` com paginação sob demanda (`fetch_page`), decodificação tipada de linhas PostgreSQL (`pg_row_to_values`) e exportação em **CSV** e **JSON** (`export_string`).
- **Query Executor (`crates/query-executor`):**
  - `QueryExecutor` com execução assíncrona em stream com limite de linhas, timeout configurável, cancelamento via `oneshot` e registro automático no histórico.
- **Tauri Commands (`apps/desktop/src-tauri/src/commands/query.rs`):**
  - `execute_query`, `fetch_result_page`, `cancel_query`, `export_results` e `list_history`.
- **Frontend (`apps/desktop/src/features/`):**
  - `SqlEditorWorkspace.tsx`: Monaco Editor com múltiplas abas, autocomplete de tabelas e colunas do schema, atalho `Ctrl+Enter`, exibição clara da conexão/banco antes de executar e sincronização bidirecional com o Visual Query Builder (com aviso de sincronização parcial preservando o SQL original).
  - `QueryResultsGrid.tsx`: grade com TanStack Table, ordenação, filtro local, redimensionamento de colunas, cópia de células, paginação conectada ao backend e exportação CSV/JSON.
  - `QueryHistoryPanel.tsx`: histórico pesquisável com reabertura direta no SQL Editor.
