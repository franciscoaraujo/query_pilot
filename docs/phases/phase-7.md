# Fase 7 — Expansão

## O que foi implementado

- **MySQL & SQL Server (`crates/database-drivers`, `crates/metadata-engine`, `crates/result-processor`, `crates/query-executor`):**
  - `MysqlDriver` via `sqlx` (`mysql` + `tls-rustls`) com sessão *read-only* (`SET SESSION TRANSACTION READ ONLY`), extração de metadados (`information_schema`) e execução/decodificação de linhas.
  - `SqlServerDriver` via `tiberius` + `tokio-util` (`compat`) sobre `TcpStream` com TLS, extração de metadados (`sys.schemas`, `sys.objects`, `sys.indexes`, `sys.foreign_keys`) e execução/decodificação de linhas.
  - **Oracle:** documentado tecnicamente em [docs/adr/001-oracle-driver.md](file:///c:/Users/chico/Github/projects/query_pilot/docs/adr/001-oracle-driver.md) (requer Oracle Instant Client / OCI nativo no sistema operacional).
- **CTEs e Subqueries (`crates/query-model`, `crates/sql-generator`):**
  - `CteClause` (`ctes`) e `from_subquery` adicionados ao `QueryModel` com geração de cláusulas `WITH ... AS (...)` e `FROM (...) AS ...`.
- **Performance Advisor (`crates/query-executor`, `crates/ai-orchestrator`, `AiAssistantPanel`):**
  - Execução segura de `EXPLAIN` (`explain_plan`) e análise assistida por IA (`analyze_performance`) com diagnóstico e recomendações de índices/reescrita.
- **Exportações Avançadas (`crates/result-processor`, `QueryResultsGrid`):**
  - Novos formatos **Markdown** (`ExportFormat::Markdown`) e **SQL INSERTs** (`ExportFormat::SqlInserts`) além de CSV e JSON.
- **UI Multi-Engine (`ConnectionModal`):**
  - Seleção de engine (**PostgreSQL**, **MySQL**, **SQL Server**, **Oracle (OCI)**) com preenchimento automático da porta padrão.
