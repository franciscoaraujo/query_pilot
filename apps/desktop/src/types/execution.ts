export type QueryStatus = "success" | "error" | "cancelled";

export type ExportFormat = "csv" | "json" | "markdown" | "sqlInserts";

export interface QueryHistoryEntry {
  id: string;
  connectionId: string;
  connectionName: string;
  sql: string;
  executedAt: string;
  durationMs: number;
  status: QueryStatus;
  rowCount: number | null;
  errorMessage: string | null;
}

export interface HistoryFilter {
  connectionId?: string;
  search?: string;
  limit?: number;
}

export interface ExecuteQueryRequest {
  connectionId: string;
  sql: string;
  maxRows?: number;
  timeoutSecs?: number;
  allowDestructive?: boolean;
}

export interface ResultColumn {
  name: string;
  dataType: string;
}

export interface ResultPage {
  executionId: string;
  page: number;
  pageSize: number;
  totalRows: number;
  rows: unknown[][];
}

export interface QueryExecutionSummary {
  executionId: string;
  columns: ResultColumn[];
  totalRows: number;
  truncated: boolean;
  durationMs: number;
  firstPage: ResultPage;
}
