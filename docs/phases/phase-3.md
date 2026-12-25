# Fase 3 — Schema Canvas

## O que foi implementado

- **Persistência de Layout (`crates/core/src/canvas.rs` e `crates/local-storage`):**
  - Modelos `CanvasNodeLayout`, `ManualRelation` e `CanvasLayout`.
  - Tabela `canvas_layouts` no SQLite local com `save_canvas_layout` e `load_canvas_layout`.
  - Tauri Commands `save_canvas_layout` e `load_canvas_layout` registrados em `apps/desktop/src-tauri`.
- **Canvas Interativo (`apps/desktop/src/features/schema-canvas/`):**
  - `TableNode.tsx`: componente visual React Flow com nome da tabela, schema, lista de colunas, tipos, indicadores de Primary Key, Foreign Key e Índice, botão de expandir/recolher colunas, botão de remover do canvas e `NodeResizer`.
  - `SchemaCanvas.tsx`: canvas com zoom/pan, `Controls`, `MiniMap`, `Background`, legenda de FKs vs. relações manuais e botão **Auto Layout** (`autoLayout.ts` via `@dagrejs/dagre`).
  - `useCanvasStore.ts`: adição de tabelas a partir do Explorer ou Table Inspector, detecção automática de arestas de Foreign Key entre tabelas presentes no canvas, criação de relações manuais arrastando entre colunas e persistência automática no SQLite.
