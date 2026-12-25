# Fase 1 — Fundação

## O que foi implementado

- **Workspace Cargo e Tauri 2:** `Cargo.toml` raiz, `apps/desktop/src-tauri` configurado com `tauri.conf.json`, `capabilities/default.json` e `AppState`.
- **Crates base:**
  - `qp-core`: modelos compartilhados (`ConnectionConfig`, `ConnectionSummary`, `SaveConnectionInput`, `TestConnectionInput`, `ConnectionTestResult`, `ConnectionSessionInfo`), `AppError`/`CommandError` e inicialização de logs (`tracing`).
  - `qp-security-engine`: interface `SecretStore`, implementação `KeyringSecretStore` (cofre nativo do SO), `InMemorySecretStore` para testes e redação de segredos em logs/erros.
  - `qp-local-storage`: persistência SQLite via `sqlx` para metadados de conexões (sem senhas em texto puro) e tabela de preferências.
  - `qp-database-drivers`: trait `DatabaseDriver` e `PostgresDriver` com suporte a teste de conexão (`SELECT version()`), pool assíncrono e sessão *read-only* padrão (`SET default_transaction_read_only = on`).
  - `qp-connection-manager`: orquestração de CRUD, teste de conexão, abertura/fechamento de pools ativos e validação de campos.
- **Comunicação Tauri:** Commands (`list_connections`, `save_connection`, `delete_connection`, `test_connection`, `connect`, `disconnect`, `list_active_sessions`) e Event `connection:status-changed`.
- **Frontend React/TS:** Layout desktop com tema escuro padrão e claro opcional, sidebar redimensionável (`DatabaseExplorerSidebar`), modal de criação/edição/teste de conexão PostgreSQL (`ConnectionModal`) e store Zustand (`useAppStore`).
