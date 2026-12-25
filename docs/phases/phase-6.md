# Fase 6 — Inteligência Artificial

## O que foi implementado

- **Modelos & Armazenamento (`crates/core/src/ai.rs`, `crates/security-engine`, `crates/local-storage`):**
  - `AiProviderKind` (`Ollama`, `OpenAi`, `Gemini`, `Anthropic`), `AiProviderConfig`, `SaveAiProviderInput`, `AiTestResult`, `JoinSuggestion`, `AiCanvasAction`, `AiCanvasProposal`.
  - Tabela `ai_providers` no SQLite local (sem armazenar API keys em texto puro); API keys isoladas no cofre do SO via `ai_provider_secret_key`.
- **AI Orchestrator (`crates/ai-orchestrator`):**
  - `LlmClient` via `reqwest` para **Ollama** (local), **OpenAI**, **Google Gemini** e **Anthropic Claude**, com teste de conexão e listagem de modelos locais do Ollama.
  - `format_schema_context`: envia apenas metadados estruturais (tabelas, colunas, PKs, FKs), nunca registros reais do banco.
  - `nl_to_query_model`: converte linguagem natural em `QueryModel` JSON, valida contra metadados (`qp-query-model`) e gera preview SQL (`qp-sql-generator`) para aprovação do usuário.
  - `explain_sql`, `debug_sql`, `suggest_joins` e `propose_canvas_changes`.
- **Tauri Commands (`apps/desktop/src-tauri/src/commands/ai.rs`):**
  - `list_ai_providers`, `save_ai_provider_config`, `delete_ai_provider`, `test_ai_connection`, `ai_nl_to_query_model`, `ai_explain_sql`, `ai_debug_sql`, `ai_suggest_joins` e `ai_propose_canvas_changes`.
- **Frontend (`apps/desktop/src/features/ai-assistant/`):**
  - `AiSettingsModal.tsx`: configuração de provedores cloud/local e teste de conexão.
  - `AiAssistantPanel.tsx` + `useAiStore.ts`: modos **NL → SQL**, **Explain SQL**, **SQL Debugger**, **Suggest JOINs** e **Canvas Assistant** com aprovação explícita antes de aplicar no Builder/Editor/Canvas.
