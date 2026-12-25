import { useCallback, useMemo, useState, type DragEvent } from "react";
import {
  Background,
  BackgroundVariant,
  ConnectionMode,
  Controls,
  MiniMap,
  ReactFlow,
  ReactFlowProvider,
  SelectionMode,
  useReactFlow,
  type EdgeTypes,
  type NodeTypes,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import {
  Hand,
  Layers,
  LayoutGrid,
  Maximize2,
  MousePointer2,
  TerminalSquare,
  Trash2,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { RelationEdge } from "@/features/schema-canvas/RelationEdge";
import { TableNode } from "@/features/schema-canvas/TableNode";
import { useAppStore } from "@/stores/useAppStore";
import { useCanvasStore } from "@/stores/useCanvasStore";
import { useQueryBuilderStore } from "@/stores/useQueryBuilderStore";

function SchemaCanvasInner() {
  const {
    connectionId,
    nodes,
    edges,
    onNodesChange,
    onEdgesChange,
    onConnect,
    addTableToCanvas,
    autoLayout,
    clearCanvas,
  } = useCanvasStore();

  const { fitView, screenToFlowPosition } = useReactFlow();
  const [pointerMode, setPointerMode] = useState<"select" | "pan">("select");

  const nodeTypes: NodeTypes = useMemo(() => ({ tableNode: TableNode }), []);
  const edgeTypes: EdgeTypes = useMemo(
    () => ({ relationEdge: RelationEdge }),
    [],
  );

  const handleAutoLayout = useCallback(() => {
    autoLayout();
    window.requestAnimationFrame(() => {
      void fitView({ padding: 0.2, maxZoom: 0.95, duration: 250 });
    });
  }, [autoLayout, fitView]);

  const handleDragOver = useCallback((e: DragEvent<HTMLDivElement>) => {
    if (e.dataTransfer.types.includes("application/qp-table")) {
      e.preventDefault();
      e.dataTransfer.dropEffect = "copy";
    }
  }, []);

  const handleDrop = useCallback(
    (e: DragEvent<HTMLDivElement>) => {
      const raw = e.dataTransfer.getData("application/qp-table");
      if (!raw) return;
      e.preventDefault();
      try {
        const payload = JSON.parse(raw) as {
          connectionId: string;
          schema: string;
          table: string;
        };
        const position = screenToFlowPosition({
          x: e.clientX,
          y: e.clientY,
        });
        void addTableToCanvas(
          payload.connectionId,
          payload.schema,
          payload.table,
          undefined,
          position,
          true,
        );
      } catch {
        // Ignore malformed drag payload.
      }
    },
    [addTableToCanvas, screenToFlowPosition],
  );

  return (
    <div className="flex h-full w-full flex-col">
      {/* Canvas Toolbar */}
      <div className="flex items-center justify-between border-b border-border-subtle bg-bg-secondary/60 px-4 py-2">
        <div className="flex items-center gap-3 text-xs">
          <span className="font-semibold text-text-primary">Schema Canvas</span>
          <span className="text-text-muted">
            {nodes.length} table(s) · {edges.length} relation(s)
          </span>
          <div className="hidden sm:flex items-center gap-3 text-[11px] text-text-muted border-l border-border-subtle pl-3">
            <span className="flex items-center gap-1">
              <span className="inline-block h-0.5 w-3 bg-accent" />
              Foreign Key
            </span>
            <span className="flex items-center gap-1">
              <span className="inline-block h-0.5 w-3 border-t border-dashed border-warning" />
              Manual Relation
            </span>
          </div>
        </div>

        <div className="flex items-center gap-1.5">
          <div className="flex items-center rounded-md border border-border-subtle bg-bg-primary p-0.5 mr-1">
            <Button
              variant={pointerMode === "select" ? "primary" : "ghost"}
              size="sm"
              onClick={() => setPointerMode("select")}
              title="Box-select tables with left mouse drag (right/middle drag to pan)"
            >
              <MousePointer2 className="h-3.5 w-3.5" />
              Select
            </Button>
            <Button
              variant={pointerMode === "pan" ? "primary" : "ghost"}
              size="sm"
              onClick={() => setPointerMode("pan")}
              title="Pan canvas with left mouse drag"
            >
              <Hand className="h-3.5 w-3.5" />
              Pan
            </Button>
          </div>
          <Button
            variant="primary"
            size="sm"
            onClick={() => {
              useQueryBuilderStore.getState().importFromCanvas();
              useAppStore.getState().setWorkspaceView("builder");
            }}
            disabled={nodes.length === 0}
            title="Send tables and relationships to Visual Query Builder"
          >
            <TerminalSquare className="h-3.5 w-3.5" />
            Build Query
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={handleAutoLayout}
            disabled={nodes.length === 0}
            title="Auto-arrange tables"
          >
            <LayoutGrid className="h-3.5 w-3.5" />
            Auto Layout
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => void fitView({ padding: 0.2, maxZoom: 0.95, duration: 250 })}
            disabled={nodes.length === 0}
            title="Fit view"
          >
            <Maximize2 className="h-3.5 w-3.5" />
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={clearCanvas}
            disabled={nodes.length === 0}
            title="Clear canvas"
          >
            <Trash2 className="h-3.5 w-3.5 text-danger" />
          </Button>
        </div>
      </div>

      {/* React Flow Surface */}
      <div
        className="relative flex-1 min-h-0"
        onDragOver={handleDragOver}
        onDrop={handleDrop}
      >
        {nodes.length === 0 && (
          <div className="pointer-events-none absolute inset-0 z-10 flex items-center justify-center p-6">
            <div className="max-w-sm rounded-xl border border-dashed border-border-subtle bg-bg-secondary/90 p-6 text-center shadow-lg">
              <Layers className="mx-auto h-7 w-7 text-accent mb-2" />
              <h3 className="text-sm font-semibold text-text-primary">
                {connectionId
                  ? "Your Schema Canvas is empty"
                  : "Connect to a database first"}
              </h3>
              <p className="mt-1 text-xs text-text-muted">
                {connectionId
                  ? "Click the canvas icon next to any table in the Database Explorer to visualize columns, keys, and relationships."
                  : "Open a PostgreSQL connection in the Database Explorer, then add tables to explore their relationships."}
              </p>
            </div>
          </div>
        )}

        <ReactFlow
          nodes={nodes}
          edges={edges}
          nodeTypes={nodeTypes}
          edgeTypes={edgeTypes}
          onNodesChange={onNodesChange}
          onEdgesChange={onEdgesChange}
          onConnect={onConnect}
          connectionMode={ConnectionMode.Loose}
          selectionOnDrag={pointerMode === "select"}
          selectionMode={SelectionMode.Partial}
          panOnDrag={pointerMode === "pan" ? true : [1, 2]}
          fitView
          fitViewOptions={{ padding: 0.25, maxZoom: 0.9 }}
          minZoom={0.2}
          maxZoom={2}
          deleteKeyCode={["Backspace", "Delete"]}
        >
          <Background
            variant={BackgroundVariant.Dots}
            gap={18}
            size={1}
          />
          <Controls showInteractive={false} />
          <MiniMap
            pannable
            zoomable
            className="!bg-bg-secondary !border !border-border-subtle"
          />
        </ReactFlow>
      </div>
    </div>
  );
}

export function SchemaCanvas() {
  return (
    <ReactFlowProvider>
      <SchemaCanvasInner />
    </ReactFlowProvider>
  );
}
