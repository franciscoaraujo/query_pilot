import { describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import {
  aiApi,
  BackendError,
  canvasApi,
  connectionApi,
  executionApi,
  metadataApi,
  queryApi,
} from "@/services/tauri";
import { createEmptyQueryModel } from "@/types/query";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(),
}));

describe("connectionApi", () => {
  it("invokes list_connections and returns results", async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);
    const result = await connectionApi.list();
    expect(result).toEqual([]);
    expect(invoke).toHaveBeenCalledWith("list_connections", undefined);
  });

  it("normalizes backend CommandError into BackendError", async () => {
    vi.mocked(invoke).mockRejectedValueOnce({
      code: "CONNECTION_FAILED",
      message: "database connection failed: refused",
    });

    await expect(connectionApi.list()).rejects.toBeInstanceOf(BackendError);
  });
});

describe("metadataApi", () => {
  it("invokes list_schemas, list_tables and get_table_metadata", async () => {
    vi.mocked(invoke).mockResolvedValueOnce([{ name: "public", isSystem: false }]);
    const schemas = await metadataApi.listSchemas("conn-1");
    expect(schemas).toHaveLength(1);
    expect(invoke).toHaveBeenCalledWith("list_schemas", { connectionId: "conn-1" });

    vi.mocked(invoke).mockResolvedValueOnce([]);
    await metadataApi.listTables("conn-1", "public");
    expect(invoke).toHaveBeenCalledWith("list_tables", {
      connectionId: "conn-1",
      schema: "public",
    });

    vi.mocked(invoke).mockResolvedValueOnce({
      schema: "public",
      name: "users",
      kind: "table",
      estimatedRows: 10,
      columns: [],
      primaryKeyColumns: [],
      foreignKeys: [],
      indexes: [],
    });
    const meta = await metadataApi.getTableMetadata("conn-1", "public", "users");
    expect(meta.name).toBe("users");
  });
});

describe("canvasApi", () => {
  it("invokes save_canvas_layout and load_canvas_layout", async () => {
    vi.mocked(invoke).mockResolvedValueOnce(undefined);
    await canvasApi.saveLayout({
      connectionId: "conn-1",
      nodes: [],
      manualRelations: [],
    });
    expect(invoke).toHaveBeenCalledWith("save_canvas_layout", {
      layout: { connectionId: "conn-1", nodes: [], manualRelations: [] },
    });

    vi.mocked(invoke).mockResolvedValueOnce(null);
    const loaded = await canvasApi.loadLayout("conn-1");
    expect(loaded).toBeNull();
  });
});

describe("queryApi", () => {
  it("invokes build_sql_from_model and validate_query_model_cmd", async () => {
    const model = {
      ...createEmptyQueryModel(),
      from: { schema: "public", table: "users", alias: null },
    };

    vi.mocked(invoke).mockResolvedValueOnce({
      sql: 'SELECT *\nFROM "public"."users"\nLIMIT 100',
      parameterizedSql: 'SELECT *\nFROM "public"."users"\nLIMIT 100',
      params: [],
    });
    const gen = await queryApi.buildSql("postgres", model);
    expect(gen.sql).toContain("SELECT *");

    vi.mocked(invoke).mockResolvedValueOnce({
      valid: true,
      errors: [],
      warnings: [],
    });
    const val = await queryApi.validateModel(null, model);
    expect(val.valid).toBe(true);
  });
});

describe("executionApi", () => {
  it("invokes execute_query, fetch_result_page, export_results, and list_history", async () => {
    vi.mocked(invoke).mockResolvedValueOnce({
      executionId: "exec-1",
      columns: [],
      totalRows: 0,
      truncated: false,
      durationMs: 12,
      firstPage: { executionId: "exec-1", page: 0, pageSize: 100, totalRows: 0, rows: [] },
    });
    const summary = await executionApi.executeQuery({
      connectionId: "conn-1",
      sql: "SELECT 1",
    });
    expect(summary.executionId).toBe("exec-1");

    vi.mocked(invoke).mockResolvedValueOnce("id\n1\n");
    const csv = await executionApi.exportResults("exec-1", "csv");
    expect(csv).toContain("id");

    vi.mocked(invoke).mockResolvedValueOnce([]);
    const history = await executionApi.listHistory({ limit: 50 });
    expect(history).toEqual([]);
  });
});

describe("aiApi", () => {
  it("invokes list_ai_providers and ai_explain_sql", async () => {
    vi.mocked(invoke).mockResolvedValueOnce([]);
    const providers = await aiApi.listProviders();
    expect(providers).toEqual([]);

    vi.mocked(invoke).mockResolvedValueOnce("Consulta simples de seleção.");
    const explanation = await aiApi.explainSql("SELECT 1");
    expect(explanation).toContain("Consulta");
  });
});
