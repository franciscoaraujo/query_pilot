import {
  MarkerType,
  type Connection,
  type Edge,
  type Node,
  type OnEdgesChange,
  type OnNodesChange,
} from "@xyflow/react";
import { create } from "zustand";
import { applyDagreLayout } from "@/features/schema-canvas/autoLayout";
import { canvasApi, metadataApi } from "@/services/tauri";
import { useAppStore } from "@/stores/useAppStore";
import type {
  CanvasLayout,
  ManualRelation,
  TableNodeData,
} from "@/types/canvas";
import type { TableMetadata } from "@/types/metadata";
import type { DiagramFromSql, JoinType, QueryModel } from "@/types/query";

export function canvasNodeId(schema: string, table: string): string {
  return `${schema}.${table}`;
}

function buildFkEdges(nodes: Node<TableNodeData>[]): Edge[] {
  const presentIds = new Set(nodes.map((n) => n.id));
  const edges: Edge[] = [];

  for (const node of nodes) {
    const meta = node.data.metadata;
    for (const fk of meta.foreignKeys) {
      const targetId = canvasNodeId(fk.referencedSchema, fk.referencedTable);
      if (!presentIds.has(targetId)) continue;

      edges.push({
        id: `fk:${node.id}.${fk.columnName}->${targetId}.${fk.referencedColumn}`,
        source: node.id,
        sourceHandle: `source:${fk.columnName}`,
        target: targetId,
        targetHandle: `target:${fk.referencedColumn}`,
        type: "relationEdge",
        animated: false,
        markerEnd: { type: MarkerType.ArrowClosed },
        style: { stroke: "#3b82f6", strokeWidth: 1.8 },
        data: {
          kind: "fk",
          joinType: "inner",
          labelText: `${fk.columnName} = ${fk.referencedColumn}`,
        },
      });
    }
  }

  return edges;
}

function buildManualEdges(
  manualRelations: ManualRelation[],
  nodes: Node<TableNodeData>[],
): Edge[] {
  const presentIds = new Set(nodes.map((n) => n.id));
  return manualRelations
    .filter((rel) => {
      const src = canvasNodeId(rel.sourceSchema, rel.sourceTable);
      const tgt = canvasNodeId(rel.targetSchema, rel.targetTable);
      return presentIds.has(src) && presentIds.has(tgt);
    })
    .map((rel) => ({
      id: rel.id,
      source: canvasNodeId(rel.sourceSchema, rel.sourceTable),
      sourceHandle: `source:${rel.sourceColumn}`,
      target: canvasNodeId(rel.targetSchema, rel.targetTable),
      targetHandle: `target:${rel.targetColumn}`,
      type: "relationEdge",
      animated: true,
      markerEnd: { type: MarkerType.ArrowClosed },
      style: { stroke: "#f59e0b", strokeWidth: 1.8, strokeDasharray: "5 3" },
      data: {
        kind: "manual",
        joinType: rel.joinType ?? "inner",
        labelText: `${rel.sourceColumn} = ${rel.targetColumn}`,
      },
    }));
}

function rebuildAllEdges(
  nodes: Node<TableNodeData>[],
  manualRelations: ManualRelation[],
): Edge[] {
  return [...buildFkEdges(nodes), ...buildManualEdges(manualRelations, nodes)];
}

interface CanvasStoreState {
  connectionId: string | null;
  nodes: Node<TableNodeData>[];
  edges: Edge[];
  manualRelations: ManualRelation[];
  loading: boolean;
  canvasError: string | null;

  loadForConnection: (connectionId: string) => Promise<void>;
  addTableToCanvas: (
    connectionId: string,
    schema: string,
    table: string,
    cachedMeta?: TableMetadata,
    dropPosition?: { x: number; y: number },
    includeRelated?: boolean,
  ) => Promise<void>;
  removeTableFromCanvas: (nodeId: string) => void;
  toggleNodeCollapse: (nodeId: string) => void;
  onNodesChange: OnNodesChange<Node<TableNodeData>>;
  onEdgesChange: OnEdgesChange<Edge>;
  onConnect: (connection: Connection) => void;
  setEdgeJoinType: (edgeId: string, joinType: JoinType) => void;
  buildFromQueryModel: (connectionId: string, model: QueryModel) => Promise<void>;
  buildFromSqlDiagram: (
    connectionId: string,
    diagram: DiagramFromSql,
  ) => Promise<void>;
  autoLayout: () => void;
  persistLayout: () => Promise<void>;
  clearCanvas: () => void;
}

export const useCanvasStore = create<CanvasStoreState>((set, get) => ({
  connectionId: null,
  nodes: [],
  edges: [],
  manualRelations: [],
  loading: false,
  canvasError: null,

  loadForConnection: async (connectionId) => {
    set({ loading: true, canvasError: null, connectionId });
    try {
      const saved = await canvasApi.loadLayout(connectionId);
      if (!saved || saved.nodes.length === 0) {
        set({
          nodes: [],
          edges: [],
          manualRelations: saved?.manualRelations ?? [],
          loading: false,
        });
        return;
      }

      const loadedNodes: Node<TableNodeData>[] = [];
      for (const n of saved.nodes) {
        try {
          const meta = await metadataApi.getTableMetadata(
            connectionId,
            n.schema,
            n.table,
          );
          loadedNodes.push({
            id: n.id,
            type: "tableNode",
            position: { x: n.x, y: n.y },
            width: n.width ?? 230,
            height: n.height ?? undefined,
            data: { metadata: meta, collapsed: n.collapsed },
          });
        } catch {
          // Table may have been dropped since layout was saved; skip gracefully.
        }
      }

      const manualRelations = saved.manualRelations ?? [];
      set({
        nodes: loadedNodes,
        manualRelations,
        edges: rebuildAllEdges(loadedNodes, manualRelations),
        loading: false,
      });
    } catch (err) {
      set({
        loading: false,
        canvasError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  addTableToCanvas: async (
    connectionId,
    schema,
    table,
    cachedMeta,
    dropPosition,
    includeRelated = true,
  ) => {
    const id = canvasNodeId(schema, table);
    useAppStore.getState().setWorkspaceView("canvas");

    set({ canvasError: null });
    try {
      const meta =
        cachedMeta ??
        (await metadataApi.getTableMetadata(connectionId, schema, table));

      let nextNodes = [...get().nodes];
      const basePos = dropPosition ?? {
        x: 60 + (nextNodes.length % 3) * 280,
        y: 60 + Math.floor(nextNodes.length / 3) * 240,
      };

      if (!nextNodes.some((n) => n.id === id)) {
        nextNodes.push({
          id,
          type: "tableNode",
          position: basePos,
          width: 230,
          data: { metadata: meta, collapsed: false },
        });
      }

      if (includeRelated) {
        const seenRelated = new Set<string>([id]);
        let relIndex = 0;

        for (const fk of meta.foreignKeys) {
          const relId = canvasNodeId(fk.referencedSchema, fk.referencedTable);
          if (seenRelated.has(relId) || nextNodes.some((n) => n.id === relId)) {
            seenRelated.add(relId);
            continue;
          }
          seenRelated.add(relId);

          try {
            const relMeta = await metadataApi.getTableMetadata(
              connectionId,
              fk.referencedSchema,
              fk.referencedTable,
            );
            nextNodes.push({
              id: relId,
              type: "tableNode",
              position: {
                x: basePos.x + 310,
                y: basePos.y + relIndex * 230,
              },
              width: 230,
              data: { metadata: relMeta, collapsed: false },
            });
            relIndex++;
          } catch {
            // Skip related table if inaccessible.
          }
        }
      }

      const nextEdges = rebuildAllEdges(nextNodes, get().manualRelations);
      set({ connectionId, nodes: nextNodes, edges: nextEdges });
      void get().persistLayout();
    } catch (err) {
      set({
        canvasError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  removeTableFromCanvas: (nodeId) => {
    const nextNodes = get().nodes.filter((n) => n.id !== nodeId);
    const nextManual = get().manualRelations.filter(
      (r) =>
        canvasNodeId(r.sourceSchema, r.sourceTable) !== nodeId &&
        canvasNodeId(r.targetSchema, r.targetTable) !== nodeId,
    );
    set({
      nodes: nextNodes,
      manualRelations: nextManual,
      edges: rebuildAllEdges(nextNodes, nextManual),
    });
    void get().persistLayout();
  },

  toggleNodeCollapse: (nodeId) => {
    const nextNodes = get().nodes.map((n) =>
      n.id === nodeId
        ? { ...n, data: { ...n.data, collapsed: !n.data.collapsed } }
        : n,
    );
    set({ nodes: nextNodes });
    void get().persistLayout();
  },

  onNodesChange: (changes) => {
    const prevNodes = get().nodes;
    const nextNodes = changes.applyTo(prevNodes);
    set({ nodes: nextNodes });
    const finishedDragOrResize = nextNodes.some((n, i) => {
      const prev = prevNodes[i];
      return (
        prev &&
        ((prev.dragging && !n.dragging) || (prev.resizing && !n.resizing))
      );
    });
    if (finishedDragOrResize) {
      void get().persistLayout();
    }
  },

  onEdgesChange: (changes) => {
    const nextEdges = changes.applyTo(get().edges);
    const remainingIds = new Set(nextEdges.map((e) => e.id));
    const prevManual = get().manualRelations;
    const nextManual = prevManual.filter((r) => remainingIds.has(r.id));
    if (nextManual.length !== prevManual.length) {
      set({ edges: nextEdges, manualRelations: nextManual });
      void get().persistLayout();
    } else {
      set({ edges: nextEdges });
    }
  },

  onConnect: (connection) => {
    if (!connection.source || !connection.target) return;
    const srcNode = get().nodes.find((n) => n.id === connection.source);
    const tgtNode = get().nodes.find((n) => n.id === connection.target);
    if (!srcNode || !tgtNode) return;

    const sourceColumn =
      connection.sourceHandle?.replace(/^(source|target):/, "") ??
      srcNode.data.metadata.columns[0]?.name ??
      "id";
    const targetColumn =
      connection.targetHandle?.replace(/^(source|target):/, "") ??
      tgtNode.data.metadata.columns[0]?.name ??
      "id";

    const id = `manual:${srcNode.id}.${sourceColumn}->${tgtNode.id}.${targetColumn}`;
    if (get().manualRelations.some((r) => r.id === id)) return;

    const relation: ManualRelation = {
      id,
      sourceSchema: srcNode.data.metadata.schema,
      sourceTable: srcNode.data.metadata.name,
      sourceColumn,
      targetSchema: tgtNode.data.metadata.schema,
      targetTable: tgtNode.data.metadata.name,
      targetColumn,
      joinType: "inner",
    };

    const nextManual = [...get().manualRelations, relation];
    set({
      manualRelations: nextManual,
      edges: rebuildAllEdges(get().nodes, nextManual),
    });
    void get().persistLayout();
  },

  setEdgeJoinType: (edgeId, joinType) => {
    const nextEdges = get().edges.map((e) =>
      e.id === edgeId
        ? { ...e, data: { ...(e.data ?? {}), joinType } }
        : e,
    );
    const nextManual = get().manualRelations.map((r) =>
      r.id === edgeId ? { ...r, joinType } : r,
    );
    set({ edges: nextEdges, manualRelations: nextManual });
    void get().persistLayout();
  },

  buildFromQueryModel: async (connectionId, model) => {
    const tableRefs = [
      ...(model.from ? [model.from] : []),
      ...model.joins.map((j) => j.table),
    ];
    if (tableRefs.length === 0) return;

    set({ loading: true, canvasError: null, connectionId });
    try {
      const uniqueRefs = new Map<
        string,
        { schema: string; table: string; alias: string | null }
      >();
      const aliasToNodeId = new Map<string, string>();

      for (const tref of tableRefs) {
        const schema = tref.schema ?? "public";
        const id = canvasNodeId(schema, tref.table);
        if (!uniqueRefs.has(id)) {
          uniqueRefs.set(id, { schema, table: tref.table, alias: tref.alias });
        }
        aliasToNodeId.set(tref.table.toLowerCase(), id);
        if (tref.alias) {
          aliasToNodeId.set(tref.alias.toLowerCase(), id);
        }
      }

      const nodes: Node<TableNodeData>[] = [];
      let idx = 0;
      for (const [id, tref] of uniqueRefs.entries()) {
        const meta = await metadataApi.getTableMetadata(
          connectionId,
          tref.schema,
          tref.table,
        );
        nodes.push({
          id,
          type: "tableNode",
          position: { x: 60 + idx * 280, y: 80 },
          width: 230,
          data: { metadata: meta, collapsed: false },
        });
        idx++;
      }

      const fkEdges = buildFkEdges(nodes);
      const manualRelations: ManualRelation[] = [];

      for (const join of model.joins) {
        const targetSchema = join.table.schema ?? "public";
        const targetId = canvasNodeId(targetSchema, join.table.table);

        for (const cond of join.conditions) {
          const leftId = cond.left.tableOrAlias
            ? aliasToNodeId.get(cond.left.tableOrAlias.toLowerCase())
            : nodes[0]?.id;
          const rightId = cond.right.tableOrAlias
            ? aliasToNodeId.get(cond.right.tableOrAlias.toLowerCase())
            : targetId;

          if (!leftId || !rightId) continue;
          const [srcSchema, srcTable] = leftId.split(".");
          const [tgtSchema, tgtTable] = rightId.split(".");

          const relId = `manual:${leftId}.${cond.left.column}->${rightId}.${cond.right.column}`;
          const alreadyFk = fkEdges.some(
            (e) =>
              (e.source === leftId && e.target === rightId) ||
              (e.source === rightId && e.target === leftId),
          );

          if (!alreadyFk && !manualRelations.some((r) => r.id === relId)) {
            manualRelations.push({
              id: relId,
              sourceSchema: srcSchema,
              sourceTable: srcTable,
              sourceColumn: cond.left.column,
              targetSchema: tgtSchema,
              targetTable: tgtTable,
              targetColumn: cond.right.column,
              joinType: join.joinType,
            });
          }
        }
      }

      const allEdges = [
        ...fkEdges.map((edge) => {
          const matchingJoin = model.joins.find((j) => {
            const jId = canvasNodeId(j.table.schema ?? "public", j.table.table);
            return edge.source === jId || edge.target === jId;
          });
          if (matchingJoin) {
            return {
              ...edge,
              data: { ...(edge.data ?? {}), joinType: matchingJoin.joinType },
            };
          }
          return edge;
        }),
        ...buildManualEdges(manualRelations, nodes),
      ];

      const layoutedNodes = applyDagreLayout(nodes, allEdges, "LR");
      set({
        connectionId,
        nodes: layoutedNodes,
        edges: allEdges,
        manualRelations,
        loading: false,
      });
      useAppStore.getState().setWorkspaceView("canvas");
      void get().persistLayout();
    } catch (err) {
      set({
        loading: false,
        canvasError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  buildFromSqlDiagram: async (connectionId, diagram) => {
    if (diagram.tables.length === 0) return;

    set({ loading: true, canvasError: null, connectionId });
    try {
      const nodes: Node<TableNodeData>[] = [];
      for (let i = 0; i < diagram.tables.length; i++) {
        const tref = diagram.tables[i];
        const schema = tref.schema ?? "public";
        const id = canvasNodeId(schema, tref.table);
        if (nodes.some((n) => n.id === id)) continue;

        try {
          const meta = await metadataApi.getTableMetadata(
            connectionId,
            schema,
            tref.table,
          );
          nodes.push({
            id,
            type: "tableNode",
            position: { x: 60 + i * 280, y: 80 },
            width: 230,
            data: { metadata: meta, collapsed: false },
          });
        } catch {
          // Skip unknown/CTE tables if any.
        }
      }

      const fkEdges = buildFkEdges(nodes);
      const manualRelations: ManualRelation[] = [];

      for (const rel of diagram.relations) {
        const srcSchema = rel.sourceSchema ?? "public";
        const tgtSchema = rel.targetSchema ?? "public";
        const leftId = canvasNodeId(srcSchema, rel.sourceTable);
        const rightId = canvasNodeId(tgtSchema, rel.targetTable);

        if (!nodes.some((n) => n.id === leftId) || !nodes.some((n) => n.id === rightId)) {
          continue;
        }

        const alreadyFk = fkEdges.some(
          (e) =>
            (e.source === leftId && e.target === rightId) ||
            (e.source === rightId && e.target === leftId),
        );

        const relId = `manual:${leftId}.${rel.sourceColumn}->${rightId}.${rel.targetColumn}`;
        if (!alreadyFk && !manualRelations.some((r) => r.id === relId)) {
          manualRelations.push({
            id: relId,
            sourceSchema: srcSchema,
            sourceTable: rel.sourceTable,
            sourceColumn: rel.sourceColumn,
            targetSchema: tgtSchema,
            targetTable: rel.targetTable,
            targetColumn: rel.targetColumn,
            joinType: rel.joinType,
          });
        }
      }

      const allEdges = [
        ...fkEdges,
        ...buildManualEdges(manualRelations, nodes),
      ];
      const layoutedNodes = applyDagreLayout(nodes, allEdges, "LR");
      set({
        connectionId,
        nodes: layoutedNodes,
        edges: allEdges,
        manualRelations,
        loading: false,
      });
      useAppStore.getState().setWorkspaceView("canvas");
      void get().persistLayout();
    } catch (err) {
      set({
        loading: false,
        canvasError: err instanceof Error ? err.message : String(err),
      });
    }
  },

  autoLayout: () => {
    const layouted = applyDagreLayout(get().nodes, get().edges, "LR");
    set({ nodes: layouted });
    void get().persistLayout();
  },

  persistLayout: async () => {
    const { connectionId, nodes, manualRelations } = get();
    if (!connectionId) return;

    const payload: CanvasLayout = {
      connectionId,
      nodes: nodes.map((n) => ({
        id: n.id,
        schema: n.data.metadata.schema,
        table: n.data.metadata.name,
        x: n.position.x,
        y: n.position.y,
        collapsed: n.data.collapsed,
        width: typeof n.width === "number" ? n.width : null,
        height: typeof n.height === "number" ? n.height : null,
      })),
      manualRelations,
    };

    try {
      await canvasApi.saveLayout(payload);
    } catch {
      // Non-fatal persistence error; keep UI responsive.
    }
  },

  clearCanvas: () => {
    set({
      connectionId: null,
      nodes: [],
      edges: [],
      manualRelations: [],
      canvasError: null,
    });
  },
}));
