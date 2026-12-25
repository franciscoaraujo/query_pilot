# Projeto: Query Pilot

## 1. Objetivo do produto

Crie um aplicativo desktop profissional para exploração de bancos de dados, construção visual de consultas SQL e assistência por Inteligência Artificial.

O aplicativo deve permitir que desenvolvedores backend, engenheiros de software, analistas de dados e profissionais de BI conectem bancos de dados, visualizem suas estruturas em um canvas interativo e construam consultas SQL sem precisar escrever todo o código manualmente.

O produto deve combinar:

- Database Explorer.
- Visual Query Builder.
- Interactive Schema Diagram.
- SQL Editor.
- SQL Execution Engine.
- AI SQL Assistant.
- Query History.
- Data Explorer.

Não desenvolva apenas uma interface demonstrativa. O objetivo é construir um produto desktop funcional, extensível e preparado para evolução comercial.

## 2. Stack tecnológica obrigatória

### Desktop
- Tauri 2.
- React.
- TypeScript.
- Vite.

### Frontend
- React Flow para diagramas e canvas interativo.
- Monaco Editor para edição SQL.
- Tailwind CSS.
- shadcn/ui para componentes de interface.
- Zustand para gerenciamento de estado.
- TanStack Table para resultados de consultas.
- Lucide para ícones.

### Backend
Utilizar Rust como linguagem principal do backend.

Bibliotecas e tecnologias:
- Tokio para operações assíncronas.
- SQLx para PostgreSQL, MySQL e SQLite.
- Tiberius para SQL Server.
- rust-oracledb para Oracle, sujeito a validação técnica.
- Serde para serialização.
- Reqwest para comunicação com APIs de IA.
- sqlparser-rs para parsing SQL.
- tracing para logs.
- thiserror e anyhow para tratamento de erros.
- SQLite para armazenamento local das configurações e histórico.

A comunicação entre frontend e backend deverá utilizar Tauri Commands e Events.

Não criar um servidor REST local desnecessariamente.

## 3. Arquitetura

Implementar uma arquitetura modular, com separação clara entre interface, domínio e infraestrutura.

Estrutura inicial sugerida:

visual-sql-ai/
├── apps/
│   └── desktop/
│       ├── src/
│       │   ├── components/
│       │   ├── features/
│       │   │   ├── database-explorer/
│       │   │   ├── schema-canvas/
│       │   │   ├── query-builder/
│       │   │   ├── sql-editor/
│       │   │   ├── ai-assistant/
│       │   │   ├── query-results/
│       │   │   └── query-history/
│       │   ├── stores/
│       │   ├── hooks/
│       │   └── services/
│       └── src-tauri/
├── crates/
│   ├── core/
│   ├── connection-manager/
│   ├── database-drivers/
│   ├── metadata-engine/
│   ├── query-model/
│   ├── sql-parser/
│   ├── sql-generator/
│   ├── query-executor/
│   ├── ai-orchestrator/
│   ├── security-engine/
│   ├── result-processor/
│   └── local-storage/
├── docs/
│   ├── architecture/
│   ├── specifications/
│   └── adr/
└── Cargo.toml

A estrutura poderá ser ajustada conforme a evolução, mas os módulos devem manter responsabilidades independentes.

Utilize monólito modular. Não introduza microsserviços.

## 4. Design e experiência do usuário

Criar uma interface desktop moderna, profissional e sofisticada, inspirada na experiência de ferramentas como DataGrip, DBeaver, TablePlus e VS Code.

Não copiar a interface desses produtos.

Características visuais:

- Tema escuro como padrão.
- Tema claro opcional.
- Interface limpa e organizada.
- Painéis redimensionáveis.
- Navegação intuitiva.
- Ícones consistentes.
- Tipografia moderna.
- Espaçamento equilibrado.
- Feedback visual para operações.
- Estados de carregamento e erro.
- Atalhos de teclado.
- Layout adaptável ao tamanho da janela.

A experiência deve priorizar produtividade e facilidade de exploração de estruturas complexas.

## 5. Estrutura principal da aplicação

A aplicação deverá possuir as seguintes áreas:

### A. Database Explorer

Painel lateral para visualizar as conexões cadastradas.

Permitir:

- Criar conexão.
- Editar conexão.
- Remover conexão.
- Testar conexão.
- Conectar e desconectar.
- Visualizar schemas.
- Visualizar tabelas e views.
- Visualizar colunas e tipos.
- Identificar Primary Keys.
- Identificar Foreign Keys.
- Visualizar índices.
- Consultar informações de tabelas.

Suportar inicialmente PostgreSQL.

Preparar arquitetura para MySQL, SQL Server e Oracle.

### B. Schema Canvas

Criar um canvas visual interativo usando React Flow.

Quando o usuário selecionar tabelas no Database Explorer, poderá adicioná-las ao canvas.

Cada tabela deverá ser representada por um componente visual contendo:

- Nome da tabela.
- Nome do schema.
- Lista de colunas.
- Tipo de cada coluna.
- Indicador de Primary Key.
- Indicador de Foreign Key.
- Indicadores de índices.
- Opção de expandir e recolher colunas.

O usuário deverá poder:

- Arrastar tabelas.
- Mover elementos.
- Redimensionar visualmente os componentes quando aplicável.
- Criar conexões entre tabelas.
- Remover tabelas do canvas.
- Organizar automaticamente o diagrama.
- Zoom in e zoom out.
- Navegar pelo canvas.

As relações detectadas no banco devem ser apresentadas visualmente.

Permitir criar relações manuais quando não houver Foreign Key declarada.

### C. Visual Query Builder

O usuário deverá construir consultas SQL visualmente.

Funcionalidades:

1. Selecionar tabelas.
2. Selecionar colunas.
3. Criar JOINs.
4. Configurar condições.
5. Adicionar filtros.
6. Configurar ordenação.
7. Configurar agrupamentos.
8. Utilizar funções agregadas.
9. Configurar LIMIT e OFFSET.

Tipos de JOIN:

- INNER JOIN.
- LEFT JOIN.
- RIGHT JOIN.
- FULL OUTER JOIN.
- CROSS JOIN.

Permitir configurar:

- Coluna da tabela de origem.
- Coluna da tabela de destino.
- Operador de comparação.
- Condições adicionais.
- Relacionamentos com múltiplas colunas.

O usuário deverá visualizar as conexões entre as tabelas e compreender quais relacionamentos estão sendo utilizados na consulta.

### D. SQL Editor

Criar editor SQL integrado utilizando Monaco Editor.

Funcionalidades:

- Syntax highlighting.
- Autocomplete.
- Identificação de tabelas.
- Identificação de colunas.
- Formatação SQL.
- Numeração de linhas.
- Exibição de erros.
- Execução de consultas.
- Atalhos de teclado.
- Múltiplas abas de consultas.

O editor deverá possuir sincronização com o Visual Query Builder.

Quando o usuário modificar uma consulta visualmente, atualizar o SQL.

Quando o usuário modificar SQL manualmente, tentar interpretar a consulta e atualizar o modelo visual quando suportado.

Se a consulta contiver estruturas não suportadas pelo construtor visual, preservar o SQL e informar que a sincronização visual é parcial.

### E. Query Results

Exibir os resultados das consultas em uma grade de dados.

Funcionalidades:

- Paginação.
- Ordenação.
- Filtros locais.
- Redimensionamento de colunas.
- Copiar valores.
- Exportar CSV.
- Exportar JSON.
- Visualizar quantidade de registros.
- Tempo de execução.
- Informações de execução.

Evitar carregar grandes volumes de dados integralmente na memória.

Implementar leitura paginada ou processamento em lotes.

### F. Query History

Armazenar localmente:

- Consulta SQL.
- Conexão utilizada.
- Data e horário.
- Duração.
- Status.
- Quantidade de registros retornados.

Permitir pesquisar, visualizar e executar novamente consultas anteriores.

O histórico deverá ser armazenado no SQLite local.

## 6. Inteligência Artificial

Criar um módulo de IA independente dos demais componentes.

O usuário deverá conseguir configurar diferentes provedores.

### Provedores Cloud

- OpenAI.
- Google Gemini.
- Anthropic Claude.

### Provedor Local

- Ollama.

A aplicação deverá permitir:

- Configurar API Key.
- Selecionar provedor.
- Selecionar modelo.
- Testar conexão.
- Configurar endpoint local.
- Selecionar modelo local.

Nunca armazenar API Keys em texto puro no banco SQLite. Utilizar o armazenamento seguro do sistema operacional.

### Funcionalidades da IA

#### Natural Language to SQL

O usuário poderá escrever:

"Liste os clientes que realizaram compras acima de R$ 1.000 nos últimos 30 dias."

A IA deverá interpretar o pedido e construir uma consulta compatível com o banco conectado.

#### Sugestão de JOINs

A IA deverá analisar os metadados e sugerir relacionamentos entre tabelas.

#### Explicação de SQL

Permitir selecionar uma consulta e solicitar uma explicação detalhada.

#### SQL Debugger

Analisar erros e sugerir correções.

#### Performance Advisor

Analisar o plano EXPLAIN quando suportado e sugerir possíveis melhorias.

#### AI Canvas Assistant

Permitir comandos como:

"Adicione a tabela orders ao canvas e conecte com customers."

A IA deverá propor alterações no modelo visual.

O usuário deverá aprovar a alteração antes de aplicá-la.

### Arquitetura da IA

A IA não deverá gerar SQL livre e executá-lo diretamente.

Implementar um Query Model estruturado.

Fluxo esperado:

Usuário
   ↓
AI Orchestrator
   ↓
Contexto do Schema
   ↓
Modelo estruturado da consulta
   ↓
Validação de tabelas e colunas
   ↓
Validação de tipos e relacionamentos
   ↓
SQL Generator
   ↓
Preview SQL
   ↓
Aprovação do usuário
   ↓
Query Executor

A IA deverá receber somente os metadados necessários para executar a tarefa.

Não enviar registros reais do banco para provedores cloud por padrão.

## 7. Query Model

Criar um modelo intermediário independente do dialeto SQL.

Esse modelo será a representação oficial da consulta.

Deverá contemplar:

- SELECT.
- FROM.
- JOIN.
- WHERE.
- GROUP BY.
- HAVING.
- ORDER BY.
- LIMIT.
- OFFSET.
- DISTINCT.
- Funções agregadas.
- Aliases.
- Subqueries.
- CTEs em etapas posteriores.

O modelo deverá permitir:

- Construção visual.
- Geração SQL.
- Parsing de SQL.
- Manipulação por IA.
- Validação semântica.

Não vincular o modelo de domínio diretamente à biblioteca de geração SQL.

## 8. Segurança

Segurança deverá ser considerada desde o início.

Requisitos:

- Conexões read-only como padrão.
- Não armazenar senhas em texto puro.
- Utilizar armazenamento seguro do sistema operacional.
- Validar todas as consultas antes da execução.
- Implementar timeout.
- Implementar limite de registros.
- Bloquear comandos destrutivos por padrão.
- Não executar SQL produzido por IA sem aprovação.
- Utilizar parâmetros para valores fornecidos pelo usuário.
- Não registrar credenciais nos logs.
- Separar metadados de dados reais.
- Exibir claramente a conexão e o banco selecionados antes de executar uma consulta.

Permitir configuração explícita para conexões com permissões maiores, mantendo mecanismos de proteção.

## 9. Banco de dados e persistência local

Utilizar SQLite para persistir informações locais.

Armazenar:

- Conexões cadastradas.
- Preferências.
- Configurações de interface.
- Histórico de consultas.
- Projetos.
- Layouts de diagramas.
- Configurações de provedores de IA.

Não armazenar dados sensíveis desnecessariamente.

## 10. Compatibilidade de bancos

Desenvolver a arquitetura com suporte a diferentes dialetos.

Ordem de implementação:

1. PostgreSQL.
2. MySQL.
3. SQL Server.
4. Oracle.

Cada driver deverá implementar uma interface comum para:

- Abrir conexão.
- Testar conexão.
- Listar schemas.
- Listar tabelas.
- Listar colunas.
- Listar PKs.
- Listar FKs.
- Listar índices.
- Executar consultas.
- Obter metadados.

A implementação de um novo banco não deverá exigir alterações significativas nos módulos de interface, Query Model ou IA.

## 11. MVP — Ordem de desenvolvimento

Não tentar implementar todas as funcionalidades simultaneamente.

Desenvolver em etapas.

### Fase 1 — Fundação

- Configurar Tauri 2.
- Configurar React e TypeScript.
- Criar layout principal.
- Criar comunicação Tauri Commands.
- Implementar conexão PostgreSQL.
- Implementar teste de conexão.

### Fase 2 — Database Explorer

- Listar schemas.
- Listar tabelas.
- Listar colunas.
- Identificar PKs e FKs.
- Apresentar metadados.

### Fase 3 — Schema Canvas

- Criar componentes visuais de tabelas.
- Adicionar tabelas ao canvas.
- Implementar movimentação.
- Exibir relações.
- Implementar organização automática.

### Fase 4 — Visual Query Builder

- Criar Query Model.
- Selecionar colunas.
- Configurar JOINs.
- Configurar filtros.
- Gerar SQL PostgreSQL.
- Validar a consulta.

### Fase 5 — SQL Editor e execução

- Integrar Monaco.
- Executar consultas.
- Exibir resultados.
- Implementar paginação.
- Implementar histórico.

### Fase 6 — IA

- Integrar Ollama.
- Integrar OpenAI.
- Implementar Natural Language to SQL.
- Implementar explicação de SQL.
- Implementar sugestões de JOIN.
- Implementar modificações propostas no canvas.

### Fase 7 — Expansão

- MySQL.
- SQL Server.
- Oracle.
- CTEs e subqueries.
- Performance Advisor.
- Exportações avançadas.

## 12. Qualidade e engenharia

Requisitos obrigatórios:

- Código limpo e modular.
- Tipagem forte.
- Tratamento adequado de erros.
- Logs estruturados.
- Testes unitários.
- Testes de integração.
- Documentação técnica.
- Separação de responsabilidades.
- Nenhuma credencial hardcoded.
- Nenhuma funcionalidade crítica simulada como se fosse real.
- Não utilizar dados fictícios para representar uma conexão funcional.

Criar testes para o Query Model e SQL Generator, incluindo diferentes dialetos.

Criar testes de integração utilizando banco de dados de teste.

## 13. Entregáveis

Produzir:

1. Aplicativo desktop executável.
2. Código-fonte completo.
3. Estrutura modular Rust.
4. Frontend React.
5. Scripts para ambiente de desenvolvimento.
6. Configuração de build.
7. Documentação de instalação.
8. Documentação arquitetural.
9. Documentação dos módulos.
10. Testes automatizados.
11. README com instruções de execução.

## 14. Diretrizes de execução

Antes de desenvolver:

1. Apresente a arquitetura proposta.
2. Explique as responsabilidades dos módulos.
3. Apresente a estrutura de diretórios.
4. Identifique riscos técnicos.
5. Defina contratos entre frontend e backend.
6. Apresente o plano de implementação.

Depois, implemente uma fase por vez.

Ao terminar cada fase:

- Execute os testes.
- Corrija os erros.
- Documente o que foi implementado.
- Informe o que está funcional.
- Informe o que ainda não foi implementado.
- Aguarde aprovação para avançar para a próxima fase.

Não gere todo o projeto em um único bloco de código.

**Resultado esperado:** um aplicativo desktop profissional, local-first, capaz de conectar bancos de dados, explorar schemas, construir consultas SQL visualmente e utilizar IA local ou cloud como assistente de desenvolvimento e análise de dados.