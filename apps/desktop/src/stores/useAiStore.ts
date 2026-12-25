import { create } from "zustand";
import { aiApi } from "@/services/tauri";
import { useAppStore } from "@/stores/useAppStore";
import { useCanvasStore } from "@/stores/useCanvasStore";
import { useMetadataStore } from "@/stores/useMetadataStore";
import { useQueryBuilderStore } from "@/stores/useQueryBuilderStore";
import { useSqlEditorStore } from "@/stores/useSqlEditorStore";
import type {
  AiCanvasProposal,
  AiDebugProposal,
  AiProviderConfig,
  AiQueryProposal,
  JoinSuggestion,
  PerformanceAdvice,
  SaveAiProviderInput,
  TableRefInput,
} from "@/types/ai";

function collectContextTables(): TableRefInput[] {
  const connId = useAppStore.getState().selectedConnectionId;
  const { tablesBySchema } = useMetadataStore.getState();
  const { nodes } = useCanvasStore.getState();

  const map = new Map<string, TableRefInput>();
  for (const n of nodes) {
    const m = n.data.metadata;
    map.set(`${m.schema}.${m.name}`, { schema: m.schema, table: m.name });
  }
  if (connId) {
    for (const [key, list] of Object.entries(tablesBySchema)) {
      if (!key.startsWith(`${connId}::`)) continue;
      for (const t of list) {
        map.set(`${t.schema}.${t.name}`, { schema: t.schema, table: t.name });
      }
    }
  }
  return Array.from(map.values()).slice(0, 20);
}

interface AiStoreState {
  providers: AiProviderConfig[];
  settingsOpen: boolean;
  loadingProviders: boolean;
  running: boolean;
  aiError: string | null;

  nlProposal: AiQueryProposal | null;
  explanationText: string | null;
  debugProposal: AiDebugProposal | null;
  joinSuggestions: JoinSuggestion[];
  canvasProposal: AiCanvasProposal | null;
  performanceAdvice: PerformanceAdvice | null;

  openSettings: () => void;
  closeSettings: () => void;
  clearError: () => void;
  fetchProviders: () => Promise<void>;
  saveProvider: (input: SaveAiProviderInput) => Promise<AiProviderConfig>;
  deleteProvider: (providerId: string) => Promise<void>;

  generateFromNl: (prompt: string) => Promise<void>;
  approveQueryProposal: () => void;
  discardQueryProposal: () => void;

  explainSql: (sql: string) => Promise<void>;
  debugSql: (sql: string, errorMessage: string) => Promise<void>;
  approveDebugProposal: () => void;

  suggestJoins: () => Promise<void>;
  proposeCanvasChanges: (prompt: string) => Promise<void>;
  approveCanvasProposal: () => Promise<void>;
  discardCanvasProposal: () => void;
  analyzePerformance: (sql: string) => Promise<void>;
}

export const useAiStore = create<AiStoreState>((set, get) => ({
  providers: [],
  settingsOpen: false,
  loadingProviders: false,
  running: false,
  aiError: null,

  nlProposal: null,
  explanationText: null,
  debugProposal: null,
  joinSuggestions: [],
  canvasProposal: null,
  performanceAdvice: null,

  openSettings: () => set({ settingsOpen: true }),
  closeSettings: () => set({ settingsOpen: false }),
  clearError: () => set({ aiError: null }),

  fetchProviders: async () => {
    set({ loadingProviders: true });
    try {
      const providers = await aiApi.listProviders();
      set({ providers, loadingProviders: false });
    } catch (err) {
      set({
        loadingProviders: false,
        aiError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  saveProvider: async (input) => {
    const saved = await aiApi.saveProvider(input);
    await get().fetchProviders();
    return saved;
  },

  deleteProvider: async (providerId) => {
    await aiApi.deleteProvider(providerId);
    await get().fetchProviders();
  },

  generateFromNl: async (prompt) => {
    const connId = useAppStore.getState().selectedConnectionId;
    set({ running: true, aiError: null, nlProposal: null });
    try {
      const proposal = await aiApi.nlToQueryModel(
        connId,
        prompt,
        collectContextTables(),
      );
      set({ nlProposal: proposal, running: false });
    } catch (err) {
      set({
        running: false,
        aiError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  approveQueryProposal: () => {
    const proposal = get().nlProposal;
    if (!proposal) return;
    useQueryBuilderStore.getState().setModel(proposal.model);
    useSqlEditorStore.getState().openSqlInNewTab("AI Query", proposal.sql);
    set({ nlProposal: null });
  },

  discardQueryProposal: () => set({ nlProposal: null }),

  explainSql: async (sql) => {
    set({ running: true, aiError: null, explanationText: null });
    try {
      const text = await aiApi.explainSql(sql);
      set({ explanationText: text, running: false });
    } catch (err) {
      set({
        running: false,
        aiError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  debugSql: async (sql, errorMessage) => {
    const connId = useAppStore.getState().selectedConnectionId;
    set({ running: true, aiError: null, debugProposal: null });
    try {
      const proposal = await aiApi.debugSql(
        connId,
        sql,
        errorMessage,
        collectContextTables(),
      );
      set({ debugProposal: proposal, running: false });
    } catch (err) {
      set({
        running: false,
        aiError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  approveDebugProposal: () => {
    const proposal = get().debugProposal;
    if (!proposal?.suggestedSql) return;
    if (proposal.model) {
      useQueryBuilderStore.getState().setModel(proposal.model);
    }
    useSqlEditorStore
      .getState()
      .openSqlInNewTab("AI Fix", proposal.suggestedSql);
    set({ debugProposal: null });
  },

  suggestJoins: async () => {
    const connId = useAppStore.getState().selectedConnectionId;
    if (!connId) {
      set({ aiError: "Connect to a database first to suggest JOINs." });
      return;
    }
    set({ running: true, aiError: null, joinSuggestions: [] });
    try {
      const suggestions = await aiApi.suggestJoins(
        connId,
        collectContextTables(),
      );
      set({ joinSuggestions: suggestions, running: false });
    } catch (err) {
      set({
        running: false,
        aiError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  proposeCanvasChanges: async (prompt) => {
    const connId = useAppStore.getState().selectedConnectionId;
    const canvasTables = useCanvasStore.getState().nodes.map((n) => n.id);
    set({ running: true, aiError: null, canvasProposal: null });
    try {
      const proposal = await aiApi.proposeCanvasChanges(
        connId,
        prompt,
        collectContextTables(),
        canvasTables,
      );
      set({ canvasProposal: proposal, running: false });
    } catch (err) {
      set({
        running: false,
        aiError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  approveCanvasProposal: async () => {
    const proposal = get().canvasProposal;
    const connId = useAppStore.getState().selectedConnectionId;
    if (!proposal || !connId) return;

    const canvas = useCanvasStore.getState();
    for (const action of proposal.actions) {
      if (action.type === "addTable") {
        await canvas.addTableToCanvas(connId, action.schema, action.table);
      } else if (action.type === "removeTable") {
        canvas.removeTableFromCanvas(`${action.schema}.${action.table}`);
      } else if (action.type === "connectTables") {
        canvas.onConnect({
          source: `${action.sourceSchema}.${action.sourceTable}`,
          sourceHandle: `source:${action.sourceColumn}`,
          target: `${action.targetSchema}.${action.targetTable}`,
          targetHandle: `target:${action.targetColumn}`,
        });
      }
    }

    useAppStore.getState().setWorkspaceView("canvas");
    set({ canvasProposal: null });
  },

  discardCanvasProposal: () => set({ canvasProposal: null }),

  analyzePerformance: async (sql) => {
    const connId = useAppStore.getState().selectedConnectionId;
    if (!connId) {
      set({ aiError: "Connect to a database first to run Performance Advisor." });
      return;
    }
    set({ running: true, aiError: null, performanceAdvice: null });
    try {
      const advice = await aiApi.analyzePerformance(
        connId,
        sql,
        collectContextTables(),
      );
      set({ performanceAdvice: advice, running: false });
    } catch (err) {
      set({
        running: false,
        aiError: err instanceof Error ? err.message : String(err),
      });
    }
  },
}));
