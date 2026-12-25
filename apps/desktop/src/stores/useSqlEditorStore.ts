import { create } from "zustand";
import { executionApi, queryApi } from "@/services/tauri";
import { useAppStore } from "@/stores/useAppStore";
import { useCanvasStore } from "@/stores/useCanvasStore";
import { useQueryBuilderStore } from "@/stores/useQueryBuilderStore";
import type {
  ExportFormat,
  QueryExecutionSummary,
  QueryHistoryEntry,
  ResultPage,
} from "@/types/execution";

export interface SqlTab {
  id: string;
  title: string;
  sql: string;
  syncStatus: "none" | "full" | "partial";
  syncWarnings: string[];
  executing: boolean;
  startedAt: number | null;
  activeExecutionId: string | null;
  summary: QueryExecutionSummary | null;
  currentPage: ResultPage | null;
  error: string | null;
}

function makeTab(index: number, title?: string, sql = "SELECT 1 AS ok;"): SqlTab {
  return {
    id: crypto.randomUUID(),
    title: title ?? `Query ${index}`,
    sql,
    syncStatus: "none",
    syncWarnings: [],
    executing: false,
    startedAt: null,
    activeExecutionId: null,
    summary: null,
    currentPage: null,
    error: null,
  };
}

interface SqlEditorState {
  tabs: SqlTab[];
  activeTabId: string;
  maxRows: number;
  history: QueryHistoryEntry[];
  historySearch: string;
  loadingHistory: boolean;

  createTab: (title?: string, sql?: string) => void;
  closeTab: (tabId: string) => void;
  setActiveTab: (tabId: string) => void;
  updateTabSql: (tabId: string, sql: string) => void;
  setMaxRows: (maxRows: number) => void;
  openSqlInNewTab: (title: string, sql: string) => void;
  syncTabToBuilder: (tabId: string) => Promise<void>;
  generateDiagramFromTab: (tabId: string) => Promise<void>;
  executeTab: (tabId: string, connectionId: string) => Promise<void>;
  cancelTab: (tabId: string) => Promise<void>;
  fetchPage: (tabId: string, page: number, pageSize: number) => Promise<void>;
  exportTabResults: (tabId: string, format: ExportFormat) => Promise<void>;
  setHistorySearch: (search: string) => void;
  fetchHistory: (searchOverride?: string) => Promise<void>;
}

const initialTab = makeTab(1, "Query 1", "-- Write SQL or send from Visual Query Builder\nSELECT version();");

export const useSqlEditorStore = create<SqlEditorState>((set, get) => ({
  tabs: [initialTab],
  activeTabId: initialTab.id,
  maxRows: 1000,
  history: [],
  historySearch: "",
  loadingHistory: false,

  createTab: (title, sql) => {
    const next = makeTab(get().tabs.length + 1, title, sql);
    set((s) => ({ tabs: [...s.tabs, next], activeTabId: next.id }));
  },

  closeTab: (tabId) => {
    const tabs = get().tabs;
    if (tabs.length <= 1) return;
    const filtered = tabs.filter((t) => t.id !== tabId);
    const activeTabId =
      get().activeTabId === tabId ? filtered[filtered.length - 1].id : get().activeTabId;
    set({ tabs: filtered, activeTabId });
  },

  setActiveTab: (activeTabId) => set({ activeTabId }),

  updateTabSql: (tabId, sql) =>
    set((s) => ({
      tabs: s.tabs.map((t) =>
        t.id === tabId ? { ...t, sql, syncStatus: "none", syncWarnings: [] } : t,
      ),
    })),

  setMaxRows: (maxRows) => set({ maxRows }),

  openSqlInNewTab: (title, sql) => {
    const next = makeTab(get().tabs.length + 1, title, sql);
    set((s) => ({ tabs: [...s.tabs, next], activeTabId: next.id }));
    useAppStore.getState().setWorkspaceView("editor");
  },

  syncTabToBuilder: async (tabId) => {
    const tab = get().tabs.find((t) => t.id === tabId);
    if (!tab) return;
    try {
      const res = await queryApi.parseSql("postgres", tab.sql);
      if (res.model) {
        useQueryBuilderStore.getState().setModel(res.model);
      }
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tabId
            ? {
                ...t,
                syncStatus: res.status,
                syncWarnings: res.warnings,
                error: null,
              }
            : t,
        ),
      }));
    } catch (err) {
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tabId
            ? {
                ...t,
                syncStatus: "partial",
                syncWarnings: [
                  err instanceof Error ? err.message : String(err),
                ],
              }
            : t,
        ),
      }));
    }
  },

  generateDiagramFromTab: async (tabId) => {
    const tab = get().tabs.find((t) => t.id === tabId);
    const connId = useAppStore.getState().selectedConnectionId;
    if (!tab || !connId) return;

    try {
      const diagram = await queryApi.extractDiagramFromSql("postgres", tab.sql);
      if (diagram.tables.length === 0) {
        set((s) => ({
          tabs: s.tabs.map((t) =>
            t.id === tabId
              ? {
                  ...t,
                  syncStatus: "partial",
                  syncWarnings: ["No tables found in SQL query to draw on Schema Canvas."],
                }
              : t,
          ),
        }));
        return;
      }

      await useCanvasStore.getState().buildFromSqlDiagram(connId, diagram);
      const parsed = await queryApi.parseSql("postgres", tab.sql);
      if (parsed.model) {
        useQueryBuilderStore.getState().setModel(parsed.model);
      }
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tabId
            ? {
                ...t,
                syncStatus: parsed.status,
                syncWarnings: parsed.warnings,
                error: null,
              }
            : t,
        ),
      }));
    } catch (err) {
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tabId
            ? {
                ...t,
                error: err instanceof Error ? err.message : String(err),
              }
            : t,
        ),
      }));
    }
  },

  executeTab: async (tabId, connectionId) => {
    const tab = get().tabs.find((t) => t.id === tabId);
    if (!tab) return;

    const executionId = crypto.randomUUID();
    set((s) => ({
      tabs: s.tabs.map((t) =>
        t.id === tabId
          ? {
              ...t,
              executing: true,
              startedAt: Date.now(),
              activeExecutionId: executionId,
              error: null,
            }
          : t,
      ),
    }));

    try {
      const summary = await executionApi.executeQuery(
        {
          connectionId,
          sql: tab.sql,
          maxRows: get().maxRows,
          timeoutSecs: 30,
          allowDestructive: false,
        },
        executionId,
      );

      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tabId
            ? {
                ...t,
                executing: false,
                startedAt: null,
                activeExecutionId: null,
                summary,
                currentPage: summary.firstPage,
                error: null,
              }
            : t,
        ),
      }));
    } catch (err) {
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tabId
            ? {
                ...t,
                executing: false,
                startedAt: null,
                activeExecutionId: null,
                error: err instanceof Error ? err.message : String(err),
              }
            : t,
        ),
      }));
    } finally {
      void get().fetchHistory();
    }
  },

  cancelTab: async (tabId) => {
    const tab = get().tabs.find((t) => t.id === tabId);
    if (!tab?.activeExecutionId) return;
    try {
      await executionApi.cancelQuery(tab.activeExecutionId);
    } catch {
      // Ignore if already finished.
    }
  },

  fetchPage: async (tabId, page, pageSize) => {
    const tab = get().tabs.find((t) => t.id === tabId);
    if (!tab?.summary) return;
    try {
      const resultPage = await executionApi.fetchResultPage(
        tab.summary.executionId,
        page,
        pageSize,
      );
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tabId ? { ...t, currentPage: resultPage } : t,
        ),
      }));
    } catch (err) {
      set((s) => ({
        tabs: s.tabs.map((t) =>
          t.id === tabId
            ? {
                ...t,
                error: err instanceof Error ? err.message : String(err),
              }
            : t,
        ),
      }));
    }
  },

  exportTabResults: async (tabId, format) => {
    const tab = get().tabs.find((t) => t.id === tabId);
    if (!tab?.summary) return;
    const content = await executionApi.exportResults(
      tab.summary.executionId,
      format,
    );
    const mime =
      format === "csv"
        ? "text/csv;charset=utf-8"
        : format === "json"
          ? "application/json;charset=utf-8"
          : format === "markdown"
            ? "text/markdown;charset=utf-8"
            : "application/sql;charset=utf-8";
    const ext =
      format === "markdown" ? "md" : format === "sqlInserts" ? "sql" : format;
    const blob = new Blob([content], { type: mime });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `query-pilot-export.${ext}`;
    anchor.click();
    URL.revokeObjectURL(url);
  },

  setHistorySearch: (historySearch) => set({ historySearch }),

  fetchHistory: async (searchOverride) => {
    const search = searchOverride ?? get().historySearch;
    set({ loadingHistory: true });
    try {
      const entries = await executionApi.listHistory({
        search: search || undefined,
        limit: 100,
      });
      set({ history: entries, loadingHistory: false });
    } catch {
      set({ loadingHistory: false });
    }
  },
}));
