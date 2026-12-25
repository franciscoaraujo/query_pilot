export type TableKind = "table" | "view" | "materializedView";

export interface SchemaInfo {
  name: string;
  isSystem: boolean;
}

export interface TableSummary {
  schema: string;
  name: string;
  kind: TableKind;
  estimatedRows: number | null;
}

export interface ColumnMetadata {
  name: string;
  dataType: string;
  udtName: string;
  isNullable: boolean;
  defaultValue: string | null;
  ordinalPosition: number;
  isPrimaryKey: boolean;
  isForeignKey: boolean;
}

export interface ForeignKeyMetadata {
  constraintName: string;
  columnName: string;
  referencedSchema: string;
  referencedTable: string;
  referencedColumn: string;
}

export interface IndexMetadata {
  name: string;
  isUnique: boolean;
  isPrimary: boolean;
  columns: string[];
  definition: string | null;
}

export interface TableMetadata {
  schema: string;
  name: string;
  kind: TableKind;
  estimatedRows: number | null;
  columns: ColumnMetadata[];
  primaryKeyColumns: string[];
  foreignKeys: ForeignKeyMetadata[];
  indexes: IndexMetadata[];
}
