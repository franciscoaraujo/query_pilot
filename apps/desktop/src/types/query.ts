export type AggregateFn = "COUNT" | "SUM" | "AVG" | "MIN" | "MAX";

export type JoinType = "inner" | "left" | "right" | "fullOuter" | "cross";

export type ComparisonOp =
  | "eq"
  | "neq"
  | "lt"
  | "lte"
  | "gt"
  | "gte"
  | "like"
  | "iLike"
  | "in"
  | "isNull"
  | "isNotNull";

export type LogicalOp = "AND" | "OR";

export type SortDirection = "ASC" | "DESC";

export interface TableRef {
  schema: string | null;
  table: string;
  alias: string | null;
}

export interface ColumnRef {
  tableOrAlias: string | null;
  column: string;
}

export interface SelectItem {
  column: ColumnRef;
  aggregate: AggregateFn | null;
  alias: string | null;
}

export interface JoinCondition {
  left: ColumnRef;
  op: ComparisonOp;
  right: ColumnRef;
}

export interface JoinClause {
  joinType: JoinType;
  table: TableRef;
  conditions: JoinCondition[];
}

export type FilterValue =
  | { kind: "string"; value: string }
  | { kind: "number"; value: number }
  | { kind: "boolean"; value: boolean }
  | { kind: "list"; value: string[] };

export interface FilterPredicate {
  logicalOp: LogicalOp;
  column: ColumnRef;
  op: ComparisonOp;
  value: FilterValue | null;
}

export interface OrderByItem {
  column: ColumnRef;
  direction: SortDirection;
}

export interface CteClause {
  name: string;
  query: QueryModel;
}

export interface QueryModel {
  ctes?: CteClause[];
  distinct: boolean;
  from: TableRef | null;
  fromSubquery?: QueryModel | null;
  joins: JoinClause[];
  select: SelectItem[];
  filters: FilterPredicate[];
  groupBy: ColumnRef[];
  having: FilterPredicate[];
  orderBy: OrderByItem[];
  limit: number | null;
  offset: number | null;
}

export interface GeneratedSql {
  sql: string;
  parameterizedSql: string;
  params: unknown[];
}

export type ParseStatus = "full" | "partial";

export interface ParseSqlResult {
  status: ParseStatus;
  model: QueryModel | null;
  warnings: string[];
}

export interface QueryValidationResult {
  valid: boolean;
  errors: string[];
  warnings: string[];
}

export interface DiagramTableRef {
  schema: string | null;
  table: string;
}

export interface DiagramRelation {
  sourceSchema: string | null;
  sourceTable: string;
  sourceColumn: string;
  targetSchema: string | null;
  targetTable: string;
  targetColumn: string;
  joinType: JoinType;
}

export interface DiagramFromSql {
  tables: DiagramTableRef[];
  relations: DiagramRelation[];
  warnings: string[];
}

export function createEmptyQueryModel(): QueryModel {
  return {
    distinct: false,
    from: null,
    joins: [],
    select: [],
    filters: [],
    groupBy: [],
    having: [],
    orderBy: [],
    limit: 100,
    offset: null,
  };
}
