import type { TableMetadata } from "@/types/metadata";
import type { JoinType } from "@/types/query";

export interface CanvasNodeLayout {
  id: string;
  schema: string;
  table: string;
  x: number;
  y: number;
  collapsed: boolean;
  width: number | null;
  height: number | null;
}

export interface ManualRelation {
  id: string;
  sourceSchema: string;
  sourceTable: string;
  sourceColumn: string;
  targetSchema: string;
  targetTable: string;
  targetColumn: string;
  joinType?: JoinType;
}

export interface CanvasLayout {
  connectionId: string;
  nodes: CanvasNodeLayout[];
  manualRelations: ManualRelation[];
}

export interface TableNodeData extends Record<string, unknown> {
  metadata: TableMetadata;
  collapsed: boolean;
}
