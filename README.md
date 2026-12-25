# Query Pilot

Aplicativo desktop profissional para exploração de bancos de dados, construção visual de consultas SQL e assistência por Inteligência Artificial.

## Stack

- **Desktop & Backend:** Tauri 2, Rust, Tokio, SQLx (PostgreSQL e SQLite), keyring, tracing
- **Frontend:** React 19, TypeScript, Vite, Tailwind CSS, Zustand, Lucide

## Pré-requisitos

- Rust (`rustc` / `cargo` 1.80+)
- Node.js 20+ e npm
- Pré-requisitos de sistema do Tauri 2 (WebView2 no Windows)

## Execução em Desenvolvimento

```bash
npm install --prefix apps/desktop
npm run dev
```

## Testes

```bash
# Backend Rust (todos os crates do workspace)
npm run test:rust

# Frontend (lint, build e testes unitários)
npm run lint:web
npm run test:web
```

Para executar o teste de integração ao vivo contra um PostgreSQL real:

```powershell
$env:QUERY_PILOT_TEST_PG_HOST="localhost"
$env:QUERY_PILOT_TEST_PG_PORT="5432"
$env:QUERY_PILOT_TEST_PG_DB="postgres"
$env:QUERY_PILOT_TEST_PG_USER="postgres"
$env:QUERY_PILOT_TEST_PG_PASSWORD="sua_senha"
cargo test --workspace
```
