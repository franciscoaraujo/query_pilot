import {
  BaseEdge,
  EdgeLabelRenderer,
  getSmoothStepPath,
  type Edge,
  type EdgeProps,
} from "@xyflow/react";
import { useCanvasStore } from "@/stores/useCanvasStore";
import type { JoinType } from "@/types/query";

export interface RelationEdgeData extends Record<string, unknown> {
  kind: "fk" | "manual";
  joinType: JoinType;
  labelText: string;
}

const JOIN_OPTIONS: { value: JoinType; label: string }[] = [
  { value: "inner", label: "INNER" },
  { value: "left", label: "LEFT" },
  { value: "right", label: "RIGHT" },
  { value: "fullOuter", label: "FULL" },
  { value: "cross", label: "CROSS" },
];

export function RelationEdge({
  id,
  sourceX,
  sourceY,
  targetX,
  targetY,
  sourcePosition,
  targetPosition,
  style,
  markerEnd,
  data,
}: EdgeProps<Edge<RelationEdgeData>>) {
  const setEdgeJoinType = useCanvasStore((s) => s.setEdgeJoinType);

  const [edgePath, labelX, labelY] = getSmoothStepPath({
    sourceX,
    sourceY,
    sourcePosition,
    targetX,
    targetY,
    targetPosition,
  });

  const joinType = data?.joinType ?? "inner";
  const labelText = data?.labelText ?? "";
  const isManual = data?.kind === "manual";

  return (
    <>
      <BaseEdge path={edgePath} markerEnd={markerEnd} style={style} />
      <EdgeLabelRenderer>
        <div
          style={{
            position: "absolute",
            transform: `translate(-50%, -50%) translate(${labelX}px,${labelY}px)`,
            pointerEvents: "all",
          }}
          className="nodrag nopan flex items-center gap-1 rounded-md border border-border-subtle bg-bg-secondary/95 px-1.5 py-0.5 shadow-md text-[10px]"
        >
          <select
            value={joinType}
            onChange={(e) => setEdgeJoinType(id, e.target.value as JoinType)}
            title="Select JOIN type"
            className={`rounded bg-bg-primary px-1 py-0.5 font-mono font-semibold focus:outline-none cursor-pointer ${
              isManual ? "text-warning" : "text-accent"
            }`}
          >
            {JOIN_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>
          {labelText && (
            <span className="font-mono text-text-secondary pr-0.5">
              {labelText}
            </span>
          )}
        </div>
      </EdgeLabelRenderer>
    </>
  );
}
