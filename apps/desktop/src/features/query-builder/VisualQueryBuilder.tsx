import { useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowLeftRight,
  Check,
  CheckCircle2,
  Copy,
  Layers,
  Play,
  Plus,
  RotateCcw,
  Trash2,
  XCircle,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { useAppStore } from "@/stores/useAppStore";
import { useCanvasStore } from "@/stores/useCanvasStore";
import { tableKey, useMetadataStore } from "@/stores/useMetadataStore";
import { useQueryBuilderStore } from "@/stores/useQueryBuilderStore";
import { useSqlEditorStore } from "@/stores/useSqlEditorStore";
import type {
  AggregateFn,
  ComparisonOp,
  JoinType,
  LogicalOp,
  SortDirection,
} from "@/types/query";

const AGGREGATES: AggregateFn[] = ["COUNT", "SUM", "AVG", "MIN", "MAX"];
const JOIN_TYPES: { value: JoinType; label: string }[] = [
  { value: "inner", label: "INNER JOIN" },
  { value: "left", label: "LEFT JOIN" },
  { value: "right", label: "RIGHT JOIN" },
  { value: "fullOuter", label: "FULL OUTER JOIN" },
  { value: "cross", label: "CROSS JOIN" },
];
const OPERATORS: { value: ComparisonOp; label: string }[] = [
  { value: "eq", label: "=" },
  { value: "neq", label: "<>" },
  { value: "gt", label: ">" },
  { value: "gte", label: ">=" },
  { value: "lt", label: "<" },
  { value: "lte", label: "<=" },
  { value: "like", label: "LIKE" },
  { value: "iLike", label: "ILIKE" },
  { value: "in", label: "IN" },
  { value: "isNull", label: "IS NULL" },
  { value: "isNotNull", label: "IS NOT NULL" },
];

export function VisualQueryBuilder() {
  const { selectedConnectionId } = useAppStore();
  const { nodes: canvasNodes } = useCanvasStore();
  const { tablesBySchema, tableDetails } = useMetadataStore();
  const {
    model,
    generatedSql,
    validation,
    buildError,
    setFromTable,
    importFromCanvas,
    toggleDistinct,
    addSelectItem,
    updateSelectItem,
    removeSelectItem,
    addJoin,
    updateJoin,
    removeJoin,
    addFilter,
    updateFilter,
    removeFilter,
    toggleGroupBy,
    addOrderBy,
    removeOrderBy,
    setLimit,
    setOffset,
    reset,
  } = useQueryBuilderStore();

  const [copied, setCopied] = useState(false);

  // Collect all loaded tables for the selected connection.
  const availableTables = useMemo(() => {
    const map = new Map<string, { schema: string; table: string }>();
    for (const n of canvasNodes) {
      const m = n.data.metadata;
      map.set(`${m.schema}.${m.name}`, { schema: m.schema, table: m.name });
    }
    if (selectedConnectionId) {
      for (const [k, list] of Object.entries(tablesBySchema)) {
        if (!k.startsWith(`${selectedConnectionId}::`)) continue;
        for (const t of list) {
          map.set(`${t.schema}.${t.name}`, { schema: t.schema, table: t.name });
        }
      }
    }
    return Array.from(map.values());
  }, [canvasNodes, selectedConnectionId, tablesBySchema]);

  // Columns available from FROM + JOINed tables.
  const activeColumns = useMemo(() => {
    const cols: { table: string; column: string; type: string }[] = [];
    const activeRefs = [
      ...(model.from ? [model.from] : []),
      ...model.joins.map((j) => j.table),
    ];

    for (const tref of activeRefs) {
      const schema = tref.schema ?? "public";
      const canvasMatch = canvasNodes.find(
        (n) =>
          n.data.metadata.schema === schema &&
          n.data.metadata.name === tref.table,
      )?.data.metadata;
      const detailMatch = selectedConnectionId
        ? tableDetails[tableKey(selectedConnectionId, schema, tref.table)]
        : undefined;
      const meta = canvasMatch ?? detailMatch;
      if (!meta) continue;
      for (const c of meta.columns) {
        cols.push({ table: tref.table, column: c.name, type: c.udtName });
      }
    }
    return cols;
  }, [model.from, model.joins, canvasNodes, selectedConnectionId, tableDetails]);

  const handleCopySql = async () => {
    if (!generatedSql) return;
    await navigator.clipboard.writeText(generatedSql);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle bg-bg-secondary/60 px-4 py-2.5">
        <div className="flex items-center gap-3">
          <span className="text-xs font-semibold text-text-primary">
            Visual Query Builder
          </span>
          <Button
            variant="secondary"
            size="sm"
            onClick={importFromCanvas}
            disabled={canvasNodes.length === 0}
            title="Import tables and relationships from Schema Canvas"
          >
            <Layers className="h-3.5 w-3.5" />
            Import from Canvas ({canvasNodes.length})
          </Button>

          <Button
            variant="secondary"
            size="sm"
            onClick={() => {
              const editor = useSqlEditorStore.getState();
              void editor.syncTabToBuilder(editor.activeTabId);
            }}
            title="Import active SQL Editor query into Visual Query Builder"
          >
            <ArrowLeftRight className="h-3.5 w-3.5" />
            Sync from SQL Editor
          </Button>

          <label className="flex items-center gap-1.5 text-xs text-text-secondary cursor-pointer">
            <input
              type="checkbox"
              checked={model.distinct}
              onChange={toggleDistinct}
              className="accent-accent"
            />
            DISTINCT
          </label>
        </div>

        <div className="flex items-center gap-2 text-xs">
          <label className="flex items-center gap-1 text-text-muted">
            LIMIT
            <input
              type="number"
              min={1}
              value={model.limit ?? ""}
              onChange={(e) =>
                setLimit(e.target.value ? Number(e.target.value) : null)
              }
              className="h-7 w-18 rounded border border-border-subtle bg-bg-primary px-2 text-xs text-text-primary"
            />
          </label>
          <label className="flex items-center gap-1 text-text-muted">
            OFFSET
            <input
              type="number"
              min={0}
              value={model.offset ?? ""}
              onChange={(e) =>
                setOffset(e.target.value ? Number(e.target.value) : null)
              }
              className="h-7 w-18 rounded border border-border-subtle bg-bg-primary px-2 text-xs text-text-primary"
            />
          </label>
          <Button variant="ghost" size="sm" onClick={reset} title="Reset query">
            <RotateCcw className="h-3.5 w-3.5" />
            Reset
          </Button>
        </div>
      </div>

      {/* Builder Sections */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4">
        {/* FROM & JOINs */}
        <section className="rounded-lg border border-border-subtle bg-bg-secondary/40 p-3.5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-text-secondary">
              Tables & JOINs
            </h3>
            {model.from && (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => {
                  const nextTbl = availableTables.find(
                    (t) => t.table !== model.from?.table,
                  );
                  addJoin({
                    joinType: "inner",
                    table: {
                      schema: nextTbl?.schema ?? "public",
                      table: nextTbl?.table ?? model.from!.table,
                      alias: null,
                    },
                    conditions: [],
                  });
                }}
                disabled={availableTables.length === 0}
              >
                <Plus className="h-3.5 w-3.5" />
                Add JOIN
              </Button>
            )}
          </div>

          <div className="flex items-center gap-2 text-xs">
            <span className="w-16 font-mono font-semibold text-accent">
              FROM
            </span>
            <select
              value={
                model.from
                  ? `${model.from.schema ?? "public"}.${model.from.table}`
                  : ""
              }
              onChange={(e) => {
                if (!e.target.value) return;
                const [schema, table] = e.target.value.split(".");
                setFromTable(schema, table);
              }}
              className="h-8 flex-1 max-w-sm rounded border border-border-subtle bg-bg-primary px-2.5 text-xs text-text-primary"
            >
              <option value="">Select base table...</option>
              {availableTables.map((t) => (
                <option
                  key={`${t.schema}.${t.table}`}
                  value={`${t.schema}.${t.table}`}
                >
                  {t.schema}.{t.table}
                </option>
              ))}
            </select>
          </div>

          {model.joins.map((join, jIdx) => (
            <div
              key={jIdx}
              className="rounded-md border border-border-subtle bg-bg-primary/60 p-2.5 space-y-2 text-xs"
            >
              <div className="flex flex-wrap items-center gap-2">
                <select
                  value={join.joinType}
                  onChange={(e) =>
                    updateJoin(jIdx, {
                      ...join,
                      joinType: e.target.value as JoinType,
                    })
                  }
                  className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs text-accent"
                >
                  {JOIN_TYPES.map((jt) => (
                    <option key={jt.value} value={jt.value}>
                      {jt.label}
                    </option>
                  ))}
                </select>

                <select
                  value={`${join.table.schema ?? "public"}.${join.table.table}`}
                  onChange={(e) => {
                    const [schema, table] = e.target.value.split(".");
                    updateJoin(jIdx, {
                      ...join,
                      table: { schema, table, alias: null },
                    });
                  }}
                  className="h-7 rounded border border-border-subtle bg-bg-primary px-2 text-xs text-text-primary"
                >
                  {availableTables.map((t) => (
                    <option
                      key={`${t.schema}.${t.table}`}
                      value={`${t.schema}.${t.table}`}
                    >
                      {t.schema}.{t.table}
                    </option>
                  ))}
                </select>

                {join.joinType !== "cross" && (
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                      updateJoin(jIdx, {
                        ...join,
                        conditions: [
                          ...join.conditions,
                          {
                            left: {
                              tableOrAlias: model.from?.table ?? null,
                              column: activeColumns[0]?.column ?? "id",
                            },
                            op: "eq",
                            right: {
                              tableOrAlias: join.table.table,
                              column: "id",
                            },
                          },
                        ],
                      })
                    }
                  >
                    <Plus className="h-3 w-3" />
                    Condition
                  </Button>
                )}

                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => removeJoin(jIdx)}
                  className="ml-auto"
                >
                  <Trash2 className="h-3.5 w-3.5 text-danger" />
                </Button>
              </div>

              {join.conditions.map((cond, cIdx) => (
                <div key={cIdx} className="flex flex-wrap items-center gap-2 pl-4">
                  <span className="font-mono text-[11px] text-text-muted">
                    {cIdx === 0 ? "ON" : "AND"}
                  </span>
                  <select
                    value={`${cond.left.tableOrAlias ?? ""}.${cond.left.column}`}
                    onChange={(e) => {
                      const [t, c] = e.target.value.split(".");
                      const nextConds = join.conditions.map((cur, idx) =>
                        idx === cIdx
                          ? { ...cur, left: { tableOrAlias: t || null, column: c } }
                          : cur,
                      );
                      updateJoin(jIdx, { ...join, conditions: nextConds });
                    }}
                    className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-[11px]"
                  >
                    {activeColumns.map((col) => (
                      <option
                        key={`l-${col.table}.${col.column}`}
                        value={`${col.table}.${col.column}`}
                      >
                        {col.table}.{col.column}
                      </option>
                    ))}
                  </select>

                  <select
                    value={cond.op}
                    onChange={(e) => {
                      const nextConds = join.conditions.map((cur, idx) =>
                        idx === cIdx
                          ? { ...cur, op: e.target.value as ComparisonOp }
                          : cur,
                      );
                      updateJoin(jIdx, { ...join, conditions: nextConds });
                    }}
                    className="h-7 rounded border border-border-subtle bg-bg-primary px-1.5 font-mono text-[11px]"
                  >
                    {OPERATORS.slice(0, 6).map((op) => (
                      <option key={op.value} value={op.value}>
                        {op.label}
                      </option>
                    ))}
                  </select>

                  <select
                    value={`${cond.right.tableOrAlias ?? ""}.${cond.right.column}`}
                    onChange={(e) => {
                      const [t, c] = e.target.value.split(".");
                      const nextConds = join.conditions.map((cur, idx) =>
                        idx === cIdx
                          ? { ...cur, right: { tableOrAlias: t || null, column: c } }
                          : cur,
                      );
                      updateJoin(jIdx, { ...join, conditions: nextConds });
                    }}
                    className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-[11px]"
                  >
                    {activeColumns.map((col) => (
                      <option
                        key={`r-${col.table}.${col.column}`}
                        value={`${col.table}.${col.column}`}
                      >
                        {col.table}.{col.column}
                      </option>
                    ))}
                  </select>
                </div>
              ))}
            </div>
          ))}
        </section>

        {/* SELECT Columns & GROUP BY */}
        <section className="rounded-lg border border-border-subtle bg-bg-secondary/40 p-3.5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-text-secondary">
              Columns (SELECT & GROUP BY)
            </h3>
            <Button
              variant="secondary"
              size="sm"
              disabled={activeColumns.length === 0}
              onClick={() => {
                const first = activeColumns[0];
                if (!first) return;
                addSelectItem({
                  column: { tableOrAlias: first.table, column: first.column },
                  aggregate: null,
                  alias: null,
                });
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              Add Column
            </Button>
          </div>

          {model.select.length === 0 ? (
            <p className="text-xs text-text-muted">
              No columns added — generating <code className="font-mono">SELECT *</code>.
            </p>
          ) : (
            <div className="space-y-2">
              {model.select.map((item, idx) => {
                const isGrouped = model.groupBy.some(
                  (g) =>
                    g.tableOrAlias === item.column.tableOrAlias &&
                    g.column === item.column.column,
                );
                return (
                  <div
                    key={idx}
                    className="flex flex-wrap items-center gap-2 text-xs"
                  >
                    <select
                      value={`${item.column.tableOrAlias ?? ""}.${item.column.column}`}
                      onChange={(e) => {
                        const [t, c] = e.target.value.split(".");
                        updateSelectItem(idx, {
                          ...item,
                          column: { tableOrAlias: t || null, column: c },
                        });
                      }}
                      className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs"
                    >
                      {activeColumns.map((col) => (
                        <option
                          key={`s-${col.table}.${col.column}`}
                          value={`${col.table}.${col.column}`}
                        >
                          {col.table}.{col.column}
                        </option>
                      ))}
                    </select>

                    <select
                      value={item.aggregate ?? ""}
                      onChange={(e) =>
                        updateSelectItem(idx, {
                          ...item,
                          aggregate: e.target.value
                            ? (e.target.value as AggregateFn)
                            : null,
                        })
                      }
                      className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs"
                    >
                      <option value="">No aggregate</option>
                      {AGGREGATES.map((fn) => (
                        <option key={fn} value={fn}>
                          {fn}
                        </option>
                      ))}
                    </select>

                    <input
                      type="text"
                      placeholder="Alias (AS)"
                      value={item.alias ?? ""}
                      onChange={(e) =>
                        updateSelectItem(idx, {
                          ...item,
                          alias: e.target.value || null,
                        })
                      }
                      className="h-7 w-32 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs"
                    />

                    <label className="flex items-center gap-1 text-[11px] text-text-secondary cursor-pointer">
                      <input
                        type="checkbox"
                        checked={isGrouped}
                        onChange={() => toggleGroupBy(item.column)}
                        className="accent-accent"
                      />
                      GROUP BY
                    </label>

                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => removeSelectItem(idx)}
                    >
                      <Trash2 className="h-3.5 w-3.5 text-danger" />
                    </Button>
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* WHERE Filters */}
        <section className="rounded-lg border border-border-subtle bg-bg-secondary/40 p-3.5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-text-secondary">
              Filters (WHERE)
            </h3>
            <Button
              variant="secondary"
              size="sm"
              disabled={activeColumns.length === 0}
              onClick={() => {
                const first = activeColumns[0];
                if (!first) return;
                addFilter({
                  logicalOp: "AND",
                  column: { tableOrAlias: first.table, column: first.column },
                  op: "eq",
                  value: { kind: "string", value: "" },
                });
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              Add Filter
            </Button>
          </div>

          {model.filters.map((filter, idx) => (
            <div key={idx} className="flex flex-wrap items-center gap-2 text-xs">
              {idx > 0 ? (
                <select
                  value={filter.logicalOp}
                  onChange={(e) =>
                    updateFilter(idx, {
                      ...filter,
                      logicalOp: e.target.value as LogicalOp,
                    })
                  }
                  className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs text-accent"
                >
                  <option value="AND">AND</option>
                  <option value="OR">OR</option>
                </select>
              ) : (
                <span className="w-12 font-mono text-[11px] text-text-muted">
                  WHERE
                </span>
              )}

              <select
                value={`${filter.column.tableOrAlias ?? ""}.${filter.column.column}`}
                onChange={(e) => {
                  const [t, c] = e.target.value.split(".");
                  updateFilter(idx, {
                    ...filter,
                    column: { tableOrAlias: t || null, column: c },
                  });
                }}
                className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs"
              >
                {activeColumns.map((col) => (
                  <option
                    key={`f-${col.table}.${col.column}`}
                    value={`${col.table}.${col.column}`}
                  >
                    {col.table}.{col.column}
                  </option>
                ))}
              </select>

              <select
                value={filter.op}
                onChange={(e) => {
                  const op = e.target.value as ComparisonOp;
                  const needsValue = op !== "isNull" && op !== "isNotNull";
                  updateFilter(idx, {
                    ...filter,
                    op,
                    value: needsValue
                      ? filter.value ?? { kind: "string", value: "" }
                      : null,
                  });
                }}
                className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs"
              >
                {OPERATORS.map((op) => (
                  <option key={op.value} value={op.value}>
                    {op.label}
                  </option>
                ))}
              </select>

              {filter.op !== "isNull" && filter.op !== "isNotNull" && (
                <input
                  type="text"
                  placeholder="Value..."
                  value={
                    filter.value && "value" in filter.value
                      ? String(filter.value.value)
                      : ""
                  }
                  onChange={(e) =>
                    updateFilter(idx, {
                      ...filter,
                      value: { kind: "string", value: e.target.value },
                    })
                  }
                  className="h-7 w-40 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs"
                />
              )}

              <Button
                variant="ghost"
                size="sm"
                onClick={() => removeFilter(idx)}
              >
                <Trash2 className="h-3.5 w-3.5 text-danger" />
              </Button>
            </div>
          ))}
        </section>

        {/* ORDER BY */}
        <section className="rounded-lg border border-border-subtle bg-bg-secondary/40 p-3.5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-text-secondary">
              Sorting (ORDER BY)
            </h3>
            <Button
              variant="secondary"
              size="sm"
              disabled={activeColumns.length === 0}
              onClick={() => {
                const first = activeColumns[0];
                if (!first) return;
                addOrderBy({
                  column: { tableOrAlias: first.table, column: first.column },
                  direction: "ASC",
                });
              }}
            >
              <Plus className="h-3.5 w-3.5" />
              Add Sort
            </Button>
          </div>

          {model.orderBy.map((ord, idx) => (
            <div key={idx} className="flex items-center gap-2 text-xs">
              <span className="font-mono text-text-primary">
                {ord.column.tableOrAlias}.{ord.column.column}
              </span>
              <select
                value={ord.direction}
                onChange={(e) => {
                  const next = model.orderBy.map((cur, i) =>
                    i === idx
                      ? { ...cur, direction: e.target.value as SortDirection }
                      : cur,
                  );
                  useQueryBuilderStore.getState().setModel({
                    ...model,
                    orderBy: next,
                  });
                }}
                className="h-7 rounded border border-border-subtle bg-bg-primary px-2 font-mono text-xs"
              >
                <option value="ASC">ASC</option>
                <option value="DESC">DESC</option>
              </select>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => removeOrderBy(idx)}
              >
                <Trash2 className="h-3.5 w-3.5 text-danger" />
              </Button>
            </div>
          ))}
        </section>
      </div>

      {/* Live SQL Preview & Validation */}
      <div className="border-t border-border-subtle bg-bg-secondary p-3.5 space-y-2">
        <div className="flex items-center justify-between text-xs">
          <div className="flex items-center gap-2">
            <span className="font-semibold text-text-primary">
              Generated PostgreSQL
            </span>
            {validation && validation.valid && (
              <span className="inline-flex items-center gap-1 text-success">
                <CheckCircle2 className="h-3.5 w-3.5" />
                Valid
              </span>
            )}
            {validation && !validation.valid && (
              <span className="inline-flex items-center gap-1 text-danger">
                <XCircle className="h-3.5 w-3.5" />
                {validation.errors[0]}
              </span>
            )}
            {validation && validation.warnings.length > 0 && (
              <span className="inline-flex items-center gap-1 text-warning">
                <AlertTriangle className="h-3.5 w-3.5" />
                {validation.warnings[0]}
              </span>
            )}
            {buildError && <span className="text-danger">{buildError}</span>}
          </div>

          <div className="flex items-center gap-2">
            <Button
              variant="primary"
              size="sm"
              onClick={() =>
                useSqlEditorStore
                  .getState()
                  .openSqlInNewTab("From Builder", generatedSql)
              }
              disabled={!generatedSql}
            >
              <Play className="h-3.5 w-3.5" />
              Open in SQL Editor
            </Button>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => void handleCopySql()}
              disabled={!generatedSql}
            >
              {copied ? (
                <Check className="h-3.5 w-3.5 text-success" />
              ) : (
                <Copy className="h-3.5 w-3.5" />
              )}
              {copied ? "Copied" : "Copy SQL"}
            </Button>
          </div>
        </div>

        <pre className="max-h-36 overflow-auto rounded-md border border-border-subtle bg-bg-primary p-3 font-mono text-xs text-text-primary">
          {generatedSql || "-- Select a FROM table or import from Schema Canvas to generate SQL."}
        </pre>
      </div>
    </div>
  );
}
