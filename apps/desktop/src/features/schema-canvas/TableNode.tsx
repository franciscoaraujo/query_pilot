import { useMemo } from "react";
import {
  Handle,
  NodeResizer,
  Position,
  type Node,
  type NodeProps,
} from "@xyflow/react";
import {
  ChevronDown,
  ChevronRight,
  KeyRound,
  Link2,
  ListTree,
  Table2,
  X,
} from "lucide-react";
import { clsx } from "clsx";
import { useCanvasStore } from "@/stores/useCanvasStore";
import type { TableNodeData } from "@/types/canvas";

export function TableNode({ id, data, selected }: NodeProps<Node<TableNodeData>>) {
  const toggleNodeCollapse = useCanvasStore((s) => s.toggleNodeCollapse);
  const removeTableFromCanvas = useCanvasStore((s) => s.removeTableFromCanvas);

  const { metadata, collapsed } = data;

  const indexedColumnSet = useMemo(() => {
    const set = new Set<string>();
    for (const idx of metadata.indexes) {
      for (const col of idx.columns) {
        set.add(col);
      }
    }
    return set;
  }, [metadata.indexes]);

  return (
    <div
      className={clsx(
        "flex h-full w-full flex-col rounded-lg border bg-bg-secondary shadow-lg",
        selected ? "border-accent ring-1 ring-accent/50" : "border-border-subtle",
      )}
    >
      <NodeResizer
        minWidth={190}
        minHeight={40}
        isVisible={selected}
        lineClassName="border-accent"
        handleClassName="h-2 w-2 bg-accent border border-bg-primary rounded-xs"
      />

      {/* Node Header */}
      <div className="flex items-center justify-between gap-1.5 rounded-t-lg border-b border-border-subtle bg-bg-elevated px-2 py-1.5">
        <div className="flex items-center gap-1.5 min-w-0">
          <button
            onClick={() => toggleNodeCollapse(id)}
            className="text-text-muted hover:text-text-primary cursor-pointer"
            title={collapsed ? "Expand columns" : "Collapse columns"}
          >
            {collapsed ? (
              <ChevronRight className="h-3 w-3" />
            ) : (
              <ChevronDown className="h-3 w-3" />
            )}
          </button>
          <Table2 className="h-3 w-3 shrink-0 text-accent" />
          <div className="min-w-0">
            <div className="truncate font-mono text-[11px] font-semibold text-text-primary leading-tight">
              {metadata.name}
            </div>
            <div className="truncate text-[9.5px] text-text-muted leading-tight">
              {metadata.schema} · {metadata.columns.length} cols
            </div>
          </div>
        </div>

        <button
          onClick={() => removeTableFromCanvas(id)}
          className="rounded p-0.5 text-text-muted hover:bg-danger/15 hover:text-danger cursor-pointer"
          title="Remove from canvas"
          aria-label={`Remove ${metadata.name} from canvas`}
        >
          <X className="h-3 w-3" />
        </button>
      </div>

      {/* Column List */}
      {!collapsed && (
        <div className="flex-1 divide-y divide-border-subtle/40 rounded-b-lg">
          {metadata.columns.map((col) => {
            const isIndexed = indexedColumnSet.has(col.name);
            return (
              <div
                key={col.name}
                className="relative flex items-center justify-between gap-1.5 px-3.5 py-0.5 text-[10.5px] hover:bg-bg-primary/50"
              >
                <Handle
                  type="source"
                  position={Position.Left}
                  id={`target:${col.name}`}
                  className="!-left-1.5 !h-2.5 !w-2.5 !border-2 !border-bg-secondary !bg-accent/80 hover:!bg-accent hover:!scale-125 transition-transform"
                />

                <div className="flex items-center gap-1 min-w-0">
                  {col.isPrimaryKey ? (
                    <span title="Primary Key">
                      <KeyRound className="h-2.5 w-2.5 shrink-0 text-warning" />
                    </span>
                  ) : col.isForeignKey ? (
                    <span title="Foreign Key">
                      <Link2 className="h-2.5 w-2.5 shrink-0 text-accent" />
                    </span>
                  ) : isIndexed ? (
                    <span title="Indexed">
                      <ListTree className="h-2.5 w-2.5 shrink-0 text-text-muted" />
                    </span>
                  ) : (
                    <span className="w-2.5 shrink-0" />
                  )}

                  <span className="truncate font-mono text-text-primary">
                    {col.name}
                  </span>
                </div>

                <span className="shrink-0 font-mono text-[9.5px] text-text-muted">
                  {col.udtName}
                </span>

                <Handle
                  type="source"
                  position={Position.Right}
                  id={`source:${col.name}`}
                  className="!-right-1.5 !h-2.5 !w-2.5 !border-2 !border-bg-secondary !bg-accent/80 hover:!bg-accent hover:!scale-125 transition-transform"
                />
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
