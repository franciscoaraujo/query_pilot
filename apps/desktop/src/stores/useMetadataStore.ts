import { create } from "zustand";
import { metadataApi } from "@/services/tauri";
import { useAppStore } from "@/stores/useAppStore";
import type {
  SchemaInfo,
  TableMetadata,
  TableSummary,
} from "@/types/metadata";

export interface SelectedTableRef {
  connectionId: string;
  schema: string;
  table: string;
}

function schemaKey(connectionId: string, schema: string): string {
  return `${connectionId}::${schema}`;
}

function tableKey(connectionId: string, schema: string, table: string): string {
  return `${connectionId}::${schema}.${table}`;
}

interface MetadataStoreState {
  schemasByConnection: Record<string, SchemaInfo[]>;
  tablesBySchema: Record<string, TableSummary[]>;
  tableDetails: Record<string, TableMetadata>;
  expandedSchemas: Record<string, boolean>;
  expandedTables: Record<string, boolean>;
  loadingKeys: Record<string, boolean>;
  showSystemSchemas: boolean;
  selectedTable: SelectedTableRef | null;
  metadataError: string | null;

  toggleSystemSchemas: () => void;
  clearError: () => void;
  loadSchemas: (connectionId: string) => Promise<void>;
  toggleSchema: (connectionId: string, schema: string) => Promise<void>;
  toggleTable: (connectionId: string, schema: string, table: string) => Promise<void>;
  selectTable: (connectionId: string, schema: string, table: string) => Promise<void>;
  refreshConnection: (connectionId: string) => Promise<void>;
  clearConnection: (connectionId: string) => void;
}

export const useMetadataStore = create<MetadataStoreState>((set, get) => ({
  schemasByConnection: {},
  tablesBySchema: {},
  tableDetails: {},
  expandedSchemas: {},
  expandedTables: {},
  loadingKeys: {},
  showSystemSchemas: false,
  selectedTable: null,
  metadataError: null,

  toggleSystemSchemas: () =>
    set((s) => ({ showSystemSchemas: !s.showSystemSchemas })),

  clearError: () => set({ metadataError: null }),

  loadSchemas: async (connectionId) => {
    const key = `schemas:${connectionId}`;
    set((s) => ({
      loadingKeys: { ...s.loadingKeys, [key]: true },
      metadataError: null,
    }));
    try {
      const schemas = await metadataApi.listSchemas(connectionId);
      set((s) => ({
        schemasByConnection: { ...s.schemasByConnection, [connectionId]: schemas },
        loadingKeys: { ...s.loadingKeys, [key]: false },
      }));
    } catch (err) {
      set((s) => ({
        loadingKeys: { ...s.loadingKeys, [key]: false },
        metadataError: err instanceof Error ? err.message : String(err),
      }));
    }
  },

  toggleSchema: async (connectionId, schema) => {
    const sKey = schemaKey(connectionId, schema);
    const isExpanded = Boolean(get().expandedSchemas[sKey]);

    if (isExpanded) {
      set((s) => ({
        expandedSchemas: { ...s.expandedSchemas, [sKey]: false },
      }));
      return;
    }

    set((s) => ({
      expandedSchemas: { ...s.expandedSchemas, [sKey]: true },
    }));

    if (get().tablesBySchema[sKey]) {
      return;
    }

    set((s) => ({
      loadingKeys: { ...s.loadingKeys, [sKey]: true },
      metadataError: null,
    }));
    try {
      const tables = await metadataApi.listTables(connectionId, schema);
      set((s) => ({
        tablesBySchema: { ...s.tablesBySchema, [sKey]: tables },
        loadingKeys: { ...s.loadingKeys, [sKey]: false },
      }));
    } catch (err) {
      set((s) => ({
        loadingKeys: { ...s.loadingKeys, [sKey]: false },
        metadataError: err instanceof Error ? err.message : String(err),
      }));
    }
  },

  toggleTable: async (connectionId, schema, table) => {
    const tKey = tableKey(connectionId, schema, table);
    const isExpanded = Boolean(get().expandedTables[tKey]);

    if (isExpanded) {
      set((s) => ({
        expandedTables: { ...s.expandedTables, [tKey]: false },
      }));
      return;
    }

    set((s) => ({
      expandedTables: { ...s.expandedTables, [tKey]: true },
    }));

    if (!get().tableDetails[tKey]) {
      await get().selectTable(connectionId, schema, table);
    }
  },

  selectTable: async (connectionId, schema, table) => {
    const tKey = tableKey(connectionId, schema, table);
    set({ selectedTable: { connectionId, schema, table }, metadataError: null });
    useAppStore.getState().setWorkspaceView("inspector");

    if (get().tableDetails[tKey]) {
      return;
    }

    set((s) => ({ loadingKeys: { ...s.loadingKeys, [tKey]: true } }));
    try {
      const detail = await metadataApi.getTableMetadata(
        connectionId,
        schema,
        table,
      );
      set((s) => ({
        tableDetails: { ...s.tableDetails, [tKey]: detail },
        loadingKeys: { ...s.loadingKeys, [tKey]: false },
      }));
    } catch (err) {
      set((s) => ({
        loadingKeys: { ...s.loadingKeys, [tKey]: false },
        metadataError: err instanceof Error ? err.message : String(err),
      }));
    }
  },

  refreshConnection: async (connectionId) => {
    await metadataApi.refreshMetadata(connectionId);
    get().clearConnection(connectionId);
    await get().loadSchemas(connectionId);
  },

  clearConnection: (connectionId) => {
    set((s) => {
      const nextSchemas = { ...s.schemasByConnection };
      delete nextSchemas[connectionId];

      const nextTables = { ...s.tablesBySchema };
      for (const k of Object.keys(nextTables)) {
        if (k.startsWith(`${connectionId}::`)) delete nextTables[k];
      }

      const nextDetails = { ...s.tableDetails };
      for (const k of Object.keys(nextDetails)) {
        if (k.startsWith(`${connectionId}::`)) delete nextDetails[k];
      }

      const nextExpandedSchemas = { ...s.expandedSchemas };
      for (const k of Object.keys(nextExpandedSchemas)) {
        if (k.startsWith(`${connectionId}::`)) delete nextExpandedSchemas[k];
      }

      const nextExpandedTables = { ...s.expandedTables };
      for (const k of Object.keys(nextExpandedTables)) {
        if (k.startsWith(`${connectionId}::`)) delete nextExpandedTables[k];
      }

      const selectedTable =
        s.selectedTable?.connectionId === connectionId ? null : s.selectedTable;

      return {
        schemasByConnection: nextSchemas,
        tablesBySchema: nextTables,
        tableDetails: nextDetails,
        expandedSchemas: nextExpandedSchemas,
        expandedTables: nextExpandedTables,
        selectedTable,
      };
    });
  },
}));

export { schemaKey, tableKey };
