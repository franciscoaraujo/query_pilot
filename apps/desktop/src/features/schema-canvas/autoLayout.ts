import dagre from "@dagrejs/dagre";
import type { Edge, Node } from "@xyflow/react";
import type { TableNodeData } from "@/types/canvas";

const DEFAULT_NODE_WIDTH = 230;
const HEADER_HEIGHT = 38;
const ROW_HEIGHT = 21;

export function estimateNodeHeight(node: Node<TableNodeData>): number {
  if (node.data.collapsed) return HEADER_HEIGHT + 8;
  const cols = node.data.metadata.columns.length;
  return HEADER_HEIGHT + Math.max(1, cols) * ROW_HEIGHT + 12;
}

export function applyDagreLayout(
  nodes: Node<TableNodeData>[],
  edges: Edge[],
  direction: "LR" | "TB" = "LR",
): Node<TableNodeData>[] {
  if (nodes.length === 0) return nodes;

  const graph = new dagre.graphlib.Graph();
  graph.setDefaultEdgeLabel(() => ({}));
  graph.setGraph({
    rankdir: direction,
    nodesep: 60,
    ranksep: 110,
    marginx: 32,
    marginy: 32,
  });

  for (const node of nodes) {
    const width =
      typeof node.width === "number" ? node.width : DEFAULT_NODE_WIDTH;
    const height =
      typeof node.height === "number"
        ? node.height
        : estimateNodeHeight(node);
    graph.setNode(node.id, { width, height });
  }

  for (const edge of edges) {
    if (graph.hasNode(edge.source) && graph.hasNode(edge.target)) {
      graph.setEdge(edge.source, edge.target);
    }
  }

  dagre.layout(graph);

  return nodes.map((node) => {
    const pos = graph.node(node.id);
    const width =
      typeof node.width === "number" ? node.width : DEFAULT_NODE_WIDTH;
    const height =
      typeof node.height === "number"
        ? node.height
        : estimateNodeHeight(node);
    return {
      ...node,
      position: {
        x: Math.round(pos.x - width / 2),
        y: Math.round(pos.y - height / 2),
      },
    };
  });
}
