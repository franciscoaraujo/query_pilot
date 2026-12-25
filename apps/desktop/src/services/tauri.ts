import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  CommandError,
  ConnectionSessionInfo,
  ConnectionStatusEvent,
  ConnectionSummary,
  ConnectionTestResult,
  DbDialect,
  SaveConnectionInput,
  TestConnectionInput,
} from "@/types/connection";
import type {
  SchemaInfo,
  TableMetadata,
  TableSummary,
} from "@/types/metadata";
import type { CanvasLayout } from "@/types/canvas";
import type {
  DiagramFromSql,
  GeneratedSql,
  ParseSqlResult,
  QueryModel,
  QueryValidationResult,
} from "@/types/query";
import type {
  ExecuteQueryRequest,
  ExportFormat,
  HistoryFilter,
  QueryExecutionSummary,
  QueryHistoryEntry,
  ResultPage,
} from "@/types/execution";
import type {
  AiCanvasProposal,
  AiDebugProposal,
  AiProviderConfig,
  AiQueryProposal,
  AiTestResult,
  JoinSuggestion,
  PerformanceAdvice,
  SaveAiProviderInput,
  TableRefInput,
} from "@/types/ai";

export class BackendError extends Error {
  public readonly code: string;

  constructor(err: CommandError) {
    super(err.message);
    this.name = "BackendError";
    this.code = err.code;
  }
}

function normalizeError(error: unknown): BackendError {
  if (
    typeof error === "object" &&
    error !== null &&
    "code" in error &&
    "message" in error
  ) {
    return new BackendError(error as CommandError);
  }
  if (error instanceof Error) {
    return new BackendError({ code: "INTERNAL_ERROR", message: error.message });
  }
  return new BackendError({
    code: "INTERNAL_ERROR",
    message: String(error),
  });
}

async function callCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    throw normalizeError(err);
  }
}

export const connectionApi = {
  list: () => callCommand<ConnectionSummary[]>("list_connections"),
  save: (input: SaveConnectionInput) =>
    callCommand<ConnectionSummary>("save_connection", { input }),
  delete: (connectionId: string) =>
    callCommand<void>("delete_connection", { connectionId }),
  test: (input: TestConnectionInput) =>
    callCommand<ConnectionTestResult>("test_connection", { input }),
  connect: (connectionId: string) =>
    callCommand<ConnectionSessionInfo>("connect", { connectionId }),
  disconnect: (connectionId: string) =>
    callCommand<void>("disconnect", { connectionId }),
  listActiveSessions: () =>
    callCommand<ConnectionSessionInfo[]>("list_active_sessions"),
  onStatusChanged: (
    handler: (event: ConnectionStatusEvent) => void,
  ): Promise<UnlistenFn> =>
    listen<ConnectionStatusEvent>("connection:status-changed", (event) =>
      handler(event.payload),
    ),
};

export const metadataApi = {
  listSchemas: (connectionId: string) =>
    callCommand<SchemaInfo[]>("list_schemas", { connectionId }),
  listTables: (connectionId: string, schema: string) =>
    callCommand<TableSummary[]>("list_tables", { connectionId, schema }),
  getTableMetadata: (connectionId: string, schema: string, table: string) =>
    callCommand<TableMetadata>("get_table_metadata", {
      connectionId,
      schema,
      table,
    }),
  refreshMetadata: (connectionId: string) =>
    callCommand<void>("refresh_metadata", { connectionId }),
};

export const canvasApi = {
  saveLayout: (layout: CanvasLayout) =>
    callCommand<void>("save_canvas_layout", { layout }),
  loadLayout: (connectionId: string) =>
    callCommand<CanvasLayout | null>("load_canvas_layout", { connectionId }),
};

export const queryApi = {
  buildSql: (dialect: DbDialect, model: QueryModel) =>
    callCommand<GeneratedSql>("build_sql_from_model", { dialect, model }),
  parseSql: (dialect: DbDialect, sql: string) =>
    callCommand<ParseSqlResult>("parse_sql_to_model_cmd", { dialect, sql }),
  extractDiagramFromSql: (dialect: DbDialect, sql: string) =>
    callCommand<DiagramFromSql>("extract_diagram_from_sql_cmd", {
      dialect,
      sql,
    }),
  validateModel: (connectionId: string | null, model: QueryModel) =>
    callCommand<QueryValidationResult>("validate_query_model_cmd", {
      connectionId,
      model,
    }),
};

export const executionApi = {
  executeQuery: (request: ExecuteQueryRequest, executionId?: string) =>
    callCommand<QueryExecutionSummary>("execute_query", {
      executionId,
      request,
    }),
  fetchResultPage: (executionId: string, page: number, pageSize: number) =>
    callCommand<ResultPage>("fetch_result_page", {
      executionId,
      page,
      pageSize,
    }),
  cancelQuery: (executionId: string) =>
    callCommand<void>("cancel_query", { executionId }),
  exportResults: (executionId: string, format: ExportFormat) =>
    callCommand<string>("export_results", { executionId, format }),
  listHistory: (filter: HistoryFilter) =>
    callCommand<QueryHistoryEntry[]>("list_history", { filter }),
};

export const aiApi = {
  listProviders: () => callCommand<AiProviderConfig[]>("list_ai_providers"),
  saveProvider: (input: SaveAiProviderInput) =>
    callCommand<AiProviderConfig>("save_ai_provider_config", { input }),
  deleteProvider: (providerId: string) =>
    callCommand<void>("delete_ai_provider", { providerId }),
  testConnection: (providerId: string) =>
    callCommand<AiTestResult>("test_ai_connection", { providerId }),
  nlToQueryModel: (
    connectionId: string | null,
    prompt: string,
    tables: TableRefInput[],
  ) =>
    callCommand<AiQueryProposal>("ai_nl_to_query_model", {
      request: { connectionId, prompt, tables },
    }),
  explainSql: (sql: string) =>
    callCommand<string>("ai_explain_sql", { sql }),
  debugSql: (
    connectionId: string | null,
    sql: string,
    errorMessage: string,
    tables: TableRefInput[],
  ) =>
    callCommand<AiDebugProposal>("ai_debug_sql", {
      request: { connectionId, sql, errorMessage, tables },
    }),
  suggestJoins: (connectionId: string, tables: TableRefInput[]) =>
    callCommand<JoinSuggestion[]>("ai_suggest_joins", {
      request: { connectionId, tables },
    }),
  proposeCanvasChanges: (
    connectionId: string | null,
    prompt: string,
    tables: TableRefInput[],
    canvasTables: string[],
  ) =>
    callCommand<AiCanvasProposal>("ai_propose_canvas_changes", {
      request: { connectionId, prompt, tables, canvasTables },
    }),
  analyzePerformance: (
    connectionId: string,
    sql: string,
    tables: TableRefInput[],
  ) =>
    callCommand<PerformanceAdvice>("ai_performance_advisor", {
      request: { connectionId, sql, tables },
    }),
};
