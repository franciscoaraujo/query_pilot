import { useState } from "react";
import {
  Columns3,
  Eye,
  KeyRound,
  Layers,
  Link2,
  ListTree,
  Loader2,
  RefreshCw,
  Table2,
} from "lucide-react";
import { clsx } from "clsx";
import { Button } from "@/components/ui/Button";
import { useCanvasStore } from "@/stores/useCanvasStore";
import {
  tableKey,
  useMetadataStore,
  type SelectedTableRef,
} from "@/stores/useMetadataStore";

type InspectorTab = "columns" | "foreignKeys" | "indexes";

interface TableInspectorProps {
  selected: SelectedTableRef;
}

export function TableInspector({ selected }: TableInspectorProps) {
  const { tableDetails, loadingKeys, selectTable, refreshConnection } =
    useMetadataStore();
  const addTableToCanvas = useCanvasStore((s) => s.addTableToCanvas);
  const [activeTab, setActiveTab] = useState<InspectorTab>("columns");

  const tKey = tableKey(selected.connectionId, selected.schema, selected.table);
  const metadata = tableDetails[tKey];
  const isLoading = Boolean(loadingKeys[tKey]);

  if (isLoading && !metadata) {
    return (
      <div className="flex h-full items-center justify-center text-sm text-text-muted gap-2">
        <Loader2 className="h-4 w-4 animate-spin text-accent" />
        Loading metadata for {selected.schema}.{selected.table}...
      </div>
    );
  }

  if (!metadata) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-3 text-sm text-text-muted">
        <p>Could not load metadata for {selected.schema}.{selected.table}.</p>
        <Button
          variant="secondary"
          size="sm"
          onClick={() =>
            void selectTable(
              selected.connectionId,
              selected.schema,
              selected.table,
            )
          }
        >
          Retry
        </Button>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Header */}
      <div className="flex items-center justify-between border-b border-border-subtle bg-bg-secondary/50 px-5 py-3.5">
        <div className="flex items-center gap-3 min-w-0">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-accent/15 text-accent shrink-0">
            {metadata.kind === "table" ? (
              <Table2 className="h-4 w-4" />
            ) : (
              <Eye className="h-4 w-4" />
            )}
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="truncate text-sm font-semibold text-text-primary">
                {metadata.schema}.{metadata.name}
              </h2>
              <span className="rounded bg-bg-elevated px-1.5 py-0.5 text-[10px] font-medium uppercase text-text-muted border border-border-subtle">
                {metadata.kind}
              </span>
            </div>
            <p className="text-xs text-text-muted mt-0.5">
              {metadata.columns.length} columns · {metadata.foreignKeys.length}{" "}
              foreign keys · {metadata.indexes.length} indexes
              {metadata.estimatedRows !== null &&
                ` · ~${metadata.estimatedRows.toLocaleString()} rows`}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <Button
            variant="primary"
            size="sm"
            onClick={() =>
              void addTableToCanvas(
                selected.connectionId,
                selected.schema,
                selected.table,
                metadata,
              )
            }
            title="Add table to Schema Canvas"
          >
            <Layers className="h-3.5 w-3.5" />
            Add to Canvas
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => void refreshConnection(selected.connectionId)}
            title="Refresh schema metadata"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Refresh
          </Button>
        </div>
      </div>

      {/* Tabs */}
      <div className="flex items-center gap-1 border-b border-border-subtle bg-bg-secondary/30 px-5">
        <button
          onClick={() => setActiveTab("columns")}
          className={clsx(
            "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
            activeTab === "columns"
              ? "border-accent text-text-primary"
              : "border-transparent text-text-muted hover:text-text-secondary",
          )}
        >
          <Columns3 className="h-3.5 w-3.5" />
          Columns ({metadata.columns.length})
        </button>

        <button
          onClick={() => setActiveTab("foreignKeys")}
          className={clsx(
            "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
            activeTab === "foreignKeys"
              ? "border-accent text-text-primary"
              : "border-transparent text-text-muted hover:text-text-secondary",
          )}
        >
          <Link2 className="h-3.5 w-3.5" />
          Foreign Keys ({metadata.foreignKeys.length})
        </button>

        <button
          onClick={() => setActiveTab("indexes")}
          className={clsx(
            "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
            activeTab === "indexes"
              ? "border-accent text-text-primary"
              : "border-transparent text-text-muted hover:text-text-secondary",
          )}
        >
          <ListTree className="h-3.5 w-3.5" />
          Indexes ({metadata.indexes.length})
        </button>
      </div>

      {/* Content */}
      <div className="flex-1 overflow-auto p-5">
        {activeTab === "columns" && (
          <div className="rounded-lg border border-border-subtle overflow-hidden">
            <table className="w-full text-left text-xs">
              <thead className="bg-bg-secondary text-text-secondary border-b border-border-subtle">
                <tr>
                  <th className="px-3 py-2 font-medium">#</th>
                  <th className="px-3 py-2 font-medium">Column</th>
                  <th className="px-3 py-2 font-medium">Type</th>
                  <th className="px-3 py-2 font-medium">Keys</th>
                  <th className="px-3 py-2 font-medium">Nullable</th>
                  <th className="px-3 py-2 font-medium">Default</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border-subtle">
                {metadata.columns.map((col) => (
                  <tr
                    key={col.name}
                    className="hover:bg-bg-secondary/40 transition-colors"
                  >
                    <td className="px-3 py-2 text-text-muted font-mono">
                      {col.ordinalPosition}
                    </td>
                    <td className="px-3 py-2 font-medium text-text-primary font-mono">
                      {col.name}
                    </td>
                    <td className="px-3 py-2 text-text-secondary font-mono">
                      {col.udtName}
                    </td>
                    <td className="px-3 py-2">
                      <div className="flex items-center gap-1">
                        {col.isPrimaryKey && (
                          <span className="inline-flex items-center gap-1 rounded bg-warning/15 px-1.5 py-0.5 text-[10px] font-semibold text-warning">
                            <KeyRound className="h-2.5 w-2.5" />
                            PK
                          </span>
                        )}
                        {col.isForeignKey && (
                          <span className="inline-flex items-center gap-1 rounded bg-accent/15 px-1.5 py-0.5 text-[10px] font-semibold text-accent">
                            <Link2 className="h-2.5 w-2.5" />
                            FK
                          </span>
                        )}
                      </div>
                    </td>
                    <td className="px-3 py-2 text-text-secondary">
                      {col.isNullable ? "YES" : "NOT NULL"}
                    </td>
                    <td className="px-3 py-2 text-text-muted font-mono truncate max-w-xs">
                      {col.defaultValue ?? "—"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}

        {activeTab === "foreignKeys" && (
          <div className="rounded-lg border border-border-subtle overflow-hidden">
            {metadata.foreignKeys.length === 0 ? (
              <div className="p-6 text-center text-xs text-text-muted">
                No foreign keys defined on this relation.
              </div>
            ) : (
              <table className="w-full text-left text-xs">
                <thead className="bg-bg-secondary text-text-secondary border-b border-border-subtle">
                  <tr>
                    <th className="px-3 py-2 font-medium">Constraint</th>
                    <th className="px-3 py-2 font-medium">Column</th>
                    <th className="px-3 py-2 font-medium">References</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border-subtle">
                  {metadata.foreignKeys.map((fk) => (
                    <tr
                      key={`${fk.constraintName}-${fk.columnName}`}
                      className="hover:bg-bg-secondary/40"
                    >
                      <td className="px-3 py-2 font-mono text-text-primary">
                        {fk.constraintName}
                      </td>
                      <td className="px-3 py-2 font-mono text-accent">
                        {fk.columnName}
                      </td>
                      <td className="px-3 py-2 font-mono text-text-secondary">
                        {fk.referencedSchema}.{fk.referencedTable}.
                        {fk.referencedColumn}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        )}

        {activeTab === "indexes" && (
          <div className="space-y-2.5">
            {metadata.indexes.length === 0 ? (
              <div className="rounded-lg border border-border-subtle p-6 text-center text-xs text-text-muted">
                No indexes defined on this relation.
              </div>
            ) : (
              metadata.indexes.map((idx) => (
                <div
                  key={idx.name}
                  className="rounded-lg border border-border-subtle bg-bg-secondary/40 p-3 text-xs"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono font-semibold text-text-primary">
                      {idx.name}
                    </span>
                    <div className="flex items-center gap-1.5">
                      {idx.isPrimary && (
                        <span className="rounded bg-warning/15 px-1.5 py-0.5 text-[10px] font-semibold text-warning">
                          PRIMARY
                        </span>
                      )}
                      {idx.isUnique && (
                        <span className="rounded bg-accent/15 px-1.5 py-0.5 text-[10px] font-semibold text-accent">
                          UNIQUE
                        </span>
                      )}
                    </div>
                  </div>
                  <div className="mt-1 text-text-secondary">
                    Columns:{" "}
                    <span className="font-mono text-text-primary">
                      {idx.columns.join(", ") || "—"}
                    </span>
                  </div>
                  {idx.definition && (
                    <pre className="mt-2 overflow-x-auto rounded bg-bg-primary p-2 font-mono text-[11px] text-text-muted">
                      {idx.definition}
                    </pre>
                  )}
                </div>
              ))
            )}
          </div>
        )}
      </div>
    </div>
  );
}
