# ADR-001: Suporte ao Driver Oracle (`rust-oracledb`)

## Contexto

O projeto Query Pilot prevê suporte a PostgreSQL, MySQL, SQL Server e Oracle. Diferentemente dos drivers `sqlx` (PostgreSQL/MySQL) e `tiberius` (SQL Server), o `rust-oracledb` depende da biblioteca nativa **Oracle Instant Client (OCI / ODPI-C)** em tempo de compilação e execução no sistema operacional hospedeiro.

## Decisão

1. Manter o dialeto `DbDialect::Oracle` tipado no `qp-core`, no `qp-sql-generator` e na interface de seleção de conexões.
2. Retornar erro explícito `UnsupportedDialect` quando o host não possuir o Oracle Instant Client (OCI) provisionado, evitando quebrar o build padrão Windows/Linux/macOS do aplicativo.
3. Em ambientes com Oracle Instant Client instalado, habilitar a integração via feature flag dedicada no crate `qp-database-drivers`.
