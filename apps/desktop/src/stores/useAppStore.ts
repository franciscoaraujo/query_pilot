import { create } from "zustand";
import { connectionApi } from "@/services/tauri";
import { useCanvasStore } from "@/stores/useCanvasStore";
import { useMetadataStore } from "@/stores/useMetadataStore";
import type {
  ConnectionSessionInfo,
  ConnectionSummary,
  SaveConnectionInput,
} from "@/types/connection";

export type ThemeMode = "dark" | "light";
export type WorkspaceView =
  | "overview"
  | "canvas"
  | "inspector"
  | "builder"
  | "editor"
  | "history"
  | "performance"
  | "ai";

interface AppStoreState {
  theme: ThemeMode;
  sidebarWidth: number;
  workspaceView: WorkspaceView;
  connections: ConnectionSummary[];
  activeSessions: Record<string, ConnectionSessionInfo>;
  selectedConnectionId: string | null;
  loadingConnections: boolean;
  busyConnectionId: string | null;
  errorMessage: string | null;
  modalOpen: boolean;
  editingConnection: ConnectionSummary | null;

  setTheme: (theme: ThemeMode) => void;
  toggleTheme: () => void;
  setSidebarWidth: (width: number) => void;
  setWorkspaceView: (view: WorkspaceView) => void;
  clearError: () => void;
  openCreateModal: () => void;
  openEditModal: (connection: ConnectionSummary) => void;
  closeModal: () => void;
  selectConnection: (connectionId: string | null) => void;

  fetchConnections: () => Promise<void>;
  saveConnection: (input: SaveConnectionInput) => Promise<ConnectionSummary>;
  deleteConnection: (connectionId: string) => Promise<void>;
  connect: (connectionId: string) => Promise<void>;
  disconnect: (connectionId: string) => Promise<void>;
}

export const useAppStore = create<AppStoreState>((set, get) => ({
  theme: "dark",
  sidebarWidth: 290,
  workspaceView: "overview",
  connections: [],
  activeSessions: {},
  selectedConnectionId: null,
  loadingConnections: false,
  busyConnectionId: null,
  errorMessage: null,
  modalOpen: false,
  editingConnection: null,

  setTheme: (theme) => {
    document.documentElement.classList.toggle("dark", theme === "dark");
    set({ theme });
  },

  toggleTheme: () => {
    const next = get().theme === "dark" ? "light" : "dark";
    get().setTheme(next);
  },

  setSidebarWidth: (width) =>
    set({ sidebarWidth: Math.min(480, Math.max(220, width)) }),

  setWorkspaceView: (workspaceView) => set({ workspaceView }),

  clearError: () => set({ errorMessage: null }),

  openCreateModal: () => set({ modalOpen: true, editingConnection: null }),

  openEditModal: (connection) =>
    set({ modalOpen: true, editingConnection: connection }),

  closeModal: () => set({ modalOpen: false, editingConnection: null }),

  selectConnection: (connectionId) => set({ selectedConnectionId: connectionId }),

  fetchConnections: async () => {
    set({ loadingConnections: true, errorMessage: null });
    try {
      const [connections, sessions] = await Promise.all([
        connectionApi.list(),
        connectionApi.listActiveSessions(),
      ]);
      const activeSessions: Record<string, ConnectionSessionInfo> = {};
      for (const s of sessions) {
        activeSessions[s.connectionId] = s;
      }
      set({ connections, activeSessions, loadingConnections: false });
    } catch (err) {
      set({
        loadingConnections: false,
        errorMessage: err instanceof Error ? err.message : String(err),
      });
    }
  },

  saveConnection: async (input) => {
    const saved = await connectionApi.save(input);
    await get().fetchConnections();
    set({ selectedConnectionId: saved.id, modalOpen: false, editingConnection: null });
    return saved;
  },

  deleteConnection: async (connectionId) => {
    set({ busyConnectionId: connectionId, errorMessage: null });
    try {
      await connectionApi.delete(connectionId);
      const nextSelected =
        get().selectedConnectionId === connectionId
          ? null
          : get().selectedConnectionId;
      await get().fetchConnections();
      set({ selectedConnectionId: nextSelected, busyConnectionId: null });
    } catch (err) {
      set({
        busyConnectionId: null,
        errorMessage: err instanceof Error ? err.message : String(err),
      });
    }
  },

  connect: async (connectionId) => {
    set({ busyConnectionId: connectionId, errorMessage: null });
    try {
      const session = await connectionApi.connect(connectionId);
      set((state) => ({
        busyConnectionId: null,
        selectedConnectionId: connectionId,
        activeSessions: {
          ...state.activeSessions,
          [connectionId]: session,
        },
        connections: state.connections.map((c) =>
          c.id === connectionId ? { ...c, isConnected: true } : c,
        ),
      }));
      void useMetadataStore.getState().loadSchemas(connectionId);
      void useCanvasStore.getState().loadForConnection(connectionId);
    } catch (err) {
      set({
        busyConnectionId: null,
        errorMessage: err instanceof Error ? err.message : String(err),
      });
    }
  },

  disconnect: async (connectionId) => {
    set({ busyConnectionId: connectionId, errorMessage: null });
    try {
      await connectionApi.disconnect(connectionId);
      set((state) => {
        const nextSessions = { ...state.activeSessions };
        delete nextSessions[connectionId];
        return {
          busyConnectionId: null,
          activeSessions: nextSessions,
          connections: state.connections.map((c) =>
            c.id === connectionId ? { ...c, isConnected: false } : c,
          ),
        };
      });
      useMetadataStore.getState().clearConnection(connectionId);
      if (useCanvasStore.getState().connectionId === connectionId) {
        useCanvasStore.getState().clearCanvas();
      }
    } catch (err) {
      set({
        busyConnectionId: null,
        errorMessage: err instanceof Error ? err.message : String(err),
      });
    }
  },
}));
