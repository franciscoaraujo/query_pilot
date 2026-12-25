import { create } from "zustand";
import { queryApi } from "@/services/tauri";
import { useAppStore } from "@/stores/useAppStore";
import { useCanvasStore } from "@/stores/useCanvasStore";
import {
  createEmptyQueryModel,
  type ColumnRef,
  type FilterPredicate,
  type JoinClause,
  type JoinType,
  type OrderByItem,
  type QueryModel,
  type QueryValidationResult,
  type SelectItem,
} from "@/types/query";

interface QueryBuilderState {
  model: QueryModel;
  generatedSql: string;
  validation: QueryValidationResult | null;
  building: boolean;
  buildError: string | null;

  setModel: (model: QueryModel) => void;
  setFromTable: (schema: string | null, table: string) => void;
  importFromCanvas: () => void;
  toggleDistinct: () => void;
  addSelectItem: (item: SelectItem) => void;
  updateSelectItem: (index: number, item: SelectItem) => void;
  removeSelectItem: (index: number) => void;
  addJoin: (join: JoinClause) => void;
  updateJoin: (index: number, join: JoinClause) => void;
  removeJoin: (index: number) => void;
  addFilter: (filter: FilterPredicate) => void;
  updateFilter: (index: number, filter: FilterPredicate) => void;
  removeFilter: (index: number) => void;
  toggleGroupBy: (col: ColumnRef) => void;
  addOrderBy: (item: OrderByItem) => void;
  removeOrderBy: (index: number) => void;
  setLimit: (limit: number | null) => void;
  setOffset: (offset: number | null) => void;
  rebuildAndValidate: () => Promise<void>;
  reset: () => void;
}

export const useQueryBuilderStore = create<QueryBuilderState>((set, get) => ({
  model: createEmptyQueryModel(),
  generatedSql: "",
  validation: null,
  building: false,
  buildError: null,

  setModel: (model) => {
    set({ model });
    void get().rebuildAndValidate();
  },

  setFromTable: (schema, table) => {
    const next: QueryModel = {
      ...createEmptyQueryModel(),
      from: { schema, table, alias: null },
    };
    set({ model: next });
    void get().rebuildAndValidate();
  },

  importFromCanvas: () => {
    const { nodes, edges } = useCanvasStore.getState();
    if (nodes.length === 0) return;

    const first = nodes[0].data.metadata;
    const joins: JoinClause[] = [];

    for (let i = 1; i < nodes.length; i++) {
      const targetMeta = nodes[i].data.metadata;
      const targetNodeId = `${targetMeta.schema}.${targetMeta.name}`;

      // Look for any edge connecting an already-included node to this node.
      const matchingEdge = edges.find(
        (e) =>
          (e.source === targetNodeId &&
            nodes.slice(0, i).some((n) => n.id === e.target)) ||
          (e.target === targetNodeId &&
            nodes.slice(0, i).some((n) => n.id === e.source)),
      );

      let conditions = [];
      if (matchingEdge) {
        const srcCol =
          matchingEdge.sourceHandle?.replace(/^(source|target):/, "") ?? "id";
        const tgtCol =
          matchingEdge.targetHandle?.replace(/^(source|target):/, "") ?? "id";
        const srcTable = matchingEdge.source.split(".").pop() ?? "";
        const tgtTable = matchingEdge.target.split(".").pop() ?? "";
        conditions.push({
          left: { tableOrAlias: srcTable, column: srcCol },
          op: "eq" as const,
          right: { tableOrAlias: tgtTable, column: tgtCol },
        });
      }

      const joinType =
        (matchingEdge?.data?.joinType as JoinType | undefined) ?? "inner";

      joins.push({
        joinType,
        table: {
          schema: targetMeta.schema,
          table: targetMeta.name,
          alias: null,
        },
        conditions,
      });
    }

    const next: QueryModel = {
      ...createEmptyQueryModel(),
      from: { schema: first.schema, table: first.name, alias: null },
      joins,
    };

    set({ model: next });
    void get().rebuildAndValidate();
  },

  toggleDistinct: () => {
    set((s) => ({ model: { ...s.model, distinct: !s.model.distinct } }));
    void get().rebuildAndValidate();
  },

  addSelectItem: (item) => {
    set((s) => ({
      model: { ...s.model, select: [...s.model.select, item] },
    }));
    void get().rebuildAndValidate();
  },

  updateSelectItem: (index, item) => {
    set((s) => ({
      model: {
        ...s.model,
        select: s.model.select.map((cur, i) => (i === index ? item : cur)),
      },
    }));
    void get().rebuildAndValidate();
  },

  removeSelectItem: (index) => {
    set((s) => ({
      model: {
        ...s.model,
        select: s.model.select.filter((_, i) => i !== index),
      },
    }));
    void get().rebuildAndValidate();
  },

  addJoin: (join) => {
    set((s) => ({ model: { ...s.model, joins: [...s.model.joins, join] } }));
    void get().rebuildAndValidate();
  },

  updateJoin: (index, join) => {
    set((s) => ({
      model: {
        ...s.model,
        joins: s.model.joins.map((cur, i) => (i === index ? join : cur)),
      },
    }));
    void get().rebuildAndValidate();
  },

  removeJoin: (index) => {
    set((s) => ({
      model: {
        ...s.model,
        joins: s.model.joins.filter((_, i) => i !== index),
      },
    }));
    void get().rebuildAndValidate();
  },

  addFilter: (filter) => {
    set((s) => ({
      model: { ...s.model, filters: [...s.model.filters, filter] },
    }));
    void get().rebuildAndValidate();
  },

  updateFilter: (index, filter) => {
    set((s) => ({
      model: {
        ...s.model,
        filters: s.model.filters.map((cur, i) => (i === index ? filter : cur)),
      },
    }));
    void get().rebuildAndValidate();
  },

  removeFilter: (index) => {
    set((s) => ({
      model: {
        ...s.model,
        filters: s.model.filters.filter((_, i) => i !== index),
      },
    }));
    void get().rebuildAndValidate();
  },

  toggleGroupBy: (col) => {
    set((s) => {
      const exists = s.model.groupBy.some(
        (g) =>
          g.tableOrAlias === col.tableOrAlias && g.column === col.column,
      );
      const nextGroupBy = exists
        ? s.model.groupBy.filter(
            (g) =>
              !(g.tableOrAlias === col.tableOrAlias && g.column === col.column),
          )
        : [...s.model.groupBy, col];
      return { model: { ...s.model, groupBy: nextGroupBy } };
    });
    void get().rebuildAndValidate();
  },

  addOrderBy: (item) => {
    set((s) => ({
      model: { ...s.model, orderBy: [...s.model.orderBy, item] },
    }));
    void get().rebuildAndValidate();
  },

  removeOrderBy: (index) => {
    set((s) => ({
      model: {
        ...s.model,
        orderBy: s.model.orderBy.filter((_, i) => i !== index),
      },
    }));
    void get().rebuildAndValidate();
  },

  setLimit: (limit) => {
    set((s) => ({ model: { ...s.model, limit } }));
    void get().rebuildAndValidate();
  },

  setOffset: (offset) => {
    set((s) => ({ model: { ...s.model, offset } }));
    void get().rebuildAndValidate();
  },

  rebuildAndValidate: async () => {
    const { model } = get();
    if (!model.from) {
      set({ generatedSql: "", validation: null, buildError: null });
      return;
    }

    const connId = useAppStore.getState().selectedConnectionId;
    set({ building: true, buildError: null });
    try {
      const [gen, val] = await Promise.all([
        queryApi.buildSql("postgres", model),
        queryApi.validateModel(connId, model),
      ]);
      set({ generatedSql: gen.sql, validation: val, building: false });
    } catch (err) {
      set({
        building: false,
        buildError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  reset: () =>
    set({
      model: createEmptyQueryModel(),
      generatedSql: "",
      validation: null,
      buildError: null,
    }),
}));
