export type DbDialect = "postgres" | "mysql" | "sqlServer" | "oracle";

export type SslMode = "disable" | "prefer" | "require";

export interface CommandError {
  code: string;
  message: string;
}

export interface ConnectionSummary {
  id: string;
  name: string;
  dialect: DbDialect;
  host: string;
  port: number;
  databaseName: string;
  username: string;
  sslMode: SslMode;
  readOnly: boolean;
  isConnected: boolean;
  hasStoredPassword: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface SaveConnectionInput {
  id?: string;
  name: string;
  dialect: DbDialect;
  host: string;
  port: number;
  databaseName: string;
  username: string;
  password?: string;
  sslMode: SslMode;
  readOnly: boolean;
}

export interface TestConnectionInput {
  connectionId?: string;
  dialect: DbDialect;
  host: string;
  port: number;
  databaseName: string;
  username: string;
  password?: string;
  sslMode: SslMode;
}

export interface ConnectionTestResult {
  success: boolean;
  latencyMs: number;
  serverVersion: string | null;
  message: string;
}

export interface ConnectionSessionInfo {
  connectionId: string;
  name: string;
  dialect: DbDialect;
  databaseName: string;
  readOnly: boolean;
  serverVersion: string | null;
  connectedAt: string;
}

export interface ConnectionStatusEvent {
  connectionId: string;
  status: "connected" | "disconnected";
}
