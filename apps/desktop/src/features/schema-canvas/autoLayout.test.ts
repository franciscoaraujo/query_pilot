import { describe, expect, it } from "vitest";
import type { Edge, Node } from "@xyflow/react";
import { applyDagreLayout } from "@/features/schema-canvas/autoLayout";
import type { TableNodeData } from "@/types/canvas";

function makeNode(id: string, colCount: number): Node<TableNodeData> {
  return {
    id,
    type: "tableNode",
    position: { x: 0, y: 0 },
    data: {
      collapsed: false,
      metadata: {
        schema: "public",
        name: id.split(".")[1] ?? id,
        kind: "table",
        estimatedRows: null,
        primaryKeyColumns: ["id"],
        foreignKeys: [],
        indexes: [],
        columns: Array.from({ length: colCount }, (_, i) => ({
          name: `col_${i}`,
          dataType: "integer",
          udtName: "int4",
          isNullable: false,
          defaultValue: null,
          ordinalPosition: i + 1,
          isPrimaryKey: i === 0,
          isForeignKey: false,
        })),
      },
    },
  };
}

describe("applyDagreLayout", () => {
  it("positions connected nodes from left to right without overlap", () => {
    const nodes = [makeNode("public.orders", 3), makeNode("public.customers", 3)];
    const edges: Edge[] = [
      {
        id: "e1",
        source: "public.orders",
        target: "public.customers",
      },
    ];

    const laidOut = applyDagreLayout(nodes, edges, "LR");
    expect(laidOut).toHaveLength(2);
    expect(laidOut[0].position.x).toBeLessThan(laidOut[1].position.x);
  });
});
