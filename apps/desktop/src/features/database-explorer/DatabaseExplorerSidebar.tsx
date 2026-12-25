import {
  ChevronDown,
  ChevronRight,
  Database,
  Eye,
  FolderTree,
  KeyRound,
  Layers,
  Link2,
  Loader2,
  Pencil,
  Plug,
  PlugZap,
  Plus,
  RefreshCw,
  Shield,
  Table2,
  Trash2,
} from "lucide-react";
import { clsx } from "clsx";
import { Button } from "@/components/ui/Button";
import { useAppStore } from "@/stores/useAppStore";
import { useCanvasStore } from "@/stores/useCanvasStore";
import {
  schemaKey,
  tableKey,
  useMetadataStore,
} from "@/stores/useMetadataStore";

export function DatabaseExplorerSidebar() {
  const {
    connections,
    selectedConnectionId,
    loadingConnections,
    busyConnectionId,
    openCreateModal,
    openEditModal,
    selectConnection,
    fetchConnections,
    connect,
    disconnect,
    deleteConnection,
  } = useAppStore();

  const {
    schemasByConnection,
    tablesBySchema,
    tableDetails,
    expandedSchemas,
    expandedTables,
    loadingKeys,
    showSystemSchemas,
    selectedTable,
    toggleSystemSchemas,
    loadSchemas,
    toggleSchema,
    toggleTable,
    selectTable,
    refreshConnection,
  } = useMetadataStore();

  const addTableToCanvas = useCanvasStore((s) => s.addTableToCanvas);

  return (
    <aside className="flex h-full flex-col bg-bg-secondary border-r border-border-subtle select-none">
      <div className="flex items-center justify-between border-b border-border-subtle px-3 py-2.5">
        <span className="text-xs font-semibold uppercase tracking-wider text-text-secondary">
          Database Explorer
        </span>
        <div className="flex items-center gap-1">
          <Button
            variant="ghost"
            size="sm"
            onClick={toggleSystemSchemas}
            title={
              showSystemSchemas
                ? "Hide system schemas (pg_*, information_schema)"
                : "Show system schemas"
            }
            className={clsx(showSystemSchemas && "text-accent")}
          >
            <Eye className="h-3.5 w-3.5" />
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => void fetchConnections()}
            title="Refresh connections"
            aria-label="Refresh connections"
          >
            <RefreshCw
              className={clsx("h-3.5 w-3.5", loadingConnections && "animate-spin")}
            />
          </Button>
          <Button
            variant="primary"
            size="sm"
            onClick={openCreateModal}
            title="New PostgreSQL connection"
          >
            <Plus className="h-3.5 w-3.5" />
            New
          </Button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-2 space-y-1.5">
        {connections.length === 0 && !loadingConnections && (
          <div className="rounded-lg border border-dashed border-border-subtle p-4 text-center">
            <Database className="mx-auto h-6 w-6 text-text-muted mb-2" />
            <p className="text-xs font-medium text-text-secondary">
              No connections yet
            </p>
            <p className="text-[11px] text-text-muted mt-1 mb-3">
              Add a PostgreSQL database to get started.
            </p>
            <Button variant="secondary" size="sm" onClick={openCreateModal}>
              <Plus className="h-3.5 w-3.5" />
              Add Connection
            </Button>
          </div>
        )}

        {connections.map((conn) => {
          const isSelected = selectedConnectionId === conn.id;
          const isBusy = busyConnectionId === conn.id;
          const allSchemas = schemasByConnection[conn.id] ?? [];
          const visibleSchemas = showSystemSchemas
            ? allSchemas
            : allSchemas.filter((s) => !s.isSystem);
          const loadingSchemas = Boolean(loadingKeys[`schemas:${conn.id}`]);

          return (
            <div
              key={conn.id}
              onClick={() => selectConnection(conn.id)}
              className={clsx(
                "rounded-lg border p-2.5 transition-colors",
                isSelected
                  ? "border-accent/60 bg-bg-elevated"
                  : "border-transparent hover:border-border-subtle hover:bg-bg-elevated/60",
              )}
            >
              <div className="flex items-start justify-between gap-2 cursor-pointer">
                <div className="flex items-center gap-2 min-w-0">
                  <span
                    className={clsx(
                      "h-2 w-2 rounded-full shrink-0",
                      conn.isConnected ? "bg-success" : "bg-text-muted/50",
                    )}
                    title={conn.isConnected ? "Connected" : "Disconnected"}
                  />
                  <span className="truncate text-xs font-semibold text-text-primary">
                    {conn.name}
                  </span>
                </div>

                {conn.readOnly && (
                  <span
                    title="Read-only connection"
                    className="inline-flex items-center gap-0.5 rounded bg-success/10 px-1.5 py-0.5 text-[10px] font-medium text-success shrink-0"
                  >
                    <Shield className="h-2.5 w-2.5" />
                    RO
                  </span>
                )}
              </div>

              <div className="mt-1 pl-4 text-[11px] text-text-muted truncate">
                {conn.username}@{conn.host}:{conn.port}/{conn.databaseName}
              </div>

              <div className="mt-2 pl-4 flex items-center gap-1">
                {conn.isConnected ? (
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={isBusy}
                    onClick={(e) => {
                      e.stopPropagation();
                      void disconnect(conn.id);
                    }}
                  >
                    {isBusy ? (
                      <Loader2 className="h-3 w-3 animate-spin" />
                    ) : (
                      <PlugZap className="h-3 w-3 text-success" />
                    )}
                    Disconnect
                  </Button>
                ) : (
                  <Button
                    variant="secondary"
                    size="sm"
                    disabled={isBusy}
                    onClick={(e) => {
                      e.stopPropagation();
                      void connect(conn.id);
                    }}
                  >
                    {isBusy ? (
                      <Loader2 className="h-3 w-3 animate-spin" />
                    ) : (
                      <Plug className="h-3 w-3" />
                    )}
                    Connect
                  </Button>
                )}

                {conn.isConnected && (
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={loadingSchemas}
                    onClick={(e) => {
                      e.stopPropagation();
                      void refreshConnection(conn.id);
                    }}
                    title="Refresh metadata"
                  >
                    <RefreshCw
                      className={clsx("h-3 w-3", loadingSchemas && "animate-spin")}
                    />
                  </Button>
                )}

                <Button
                  variant="ghost"
                  size="sm"
                  disabled={isBusy}
                  onClick={(e) => {
                    e.stopPropagation();
                    openEditModal(conn);
                  }}
                  title="Edit connection"
                >
                  <Pencil className="h-3 w-3" />
                </Button>

                <Button
                  variant="ghost"
                  size="sm"
                  disabled={isBusy}
                  onClick={(e) => {
                    e.stopPropagation();
                    void deleteConnection(conn.id);
                  }}
                  title="Delete connection"
                >
                  <Trash2 className="h-3 w-3 text-danger" />
                </Button>
              </div>

              {/* Schema Tree */}
              {conn.isConnected && (
                <div className="mt-2.5 border-t border-border-subtle/70 pt-2 pl-1 space-y-0.5">
                  {loadingSchemas && visibleSchemas.length === 0 && (
                    <div className="flex items-center gap-1.5 px-2 py-1 text-[11px] text-text-muted">
                      <Loader2 className="h-3 w-3 animate-spin" />
                      Loading schemas...
                    </div>
                  )}

                  {!loadingSchemas &&
                    allSchemas.length === 0 && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          void loadSchemas(conn.id);
                        }}
                        className="text-[11px] text-accent hover:underline px-2 py-1 cursor-pointer"
                      >
                        Load schemas
                      </button>
                    )}

                  {visibleSchemas.map((schema) => {
                    const sKey = schemaKey(conn.id, schema.name);
                    const isSchemaExpanded = Boolean(expandedSchemas[sKey]);
                    const isLoadingTables = Boolean(loadingKeys[sKey]);
                    const tables = tablesBySchema[sKey] ?? [];

                    return (
                      <div key={schema.name}>
                        <button
                          onClick={(e) => {
                            e.stopPropagation();
                            void toggleSchema(conn.id, schema.name);
                          }}
                          className="flex w-full items-center gap-1.5 rounded px-1.5 py-1 text-left text-xs text-text-secondary hover:bg-bg-primary/70 hover:text-text-primary cursor-pointer"
                        >
                          {isSchemaExpanded ? (
                            <ChevronDown className="h-3.5 w-3.5 shrink-0 text-text-muted" />
                          ) : (
                            <ChevronRight className="h-3.5 w-3.5 shrink-0 text-text-muted" />
                          )}
                          <FolderTree className="h-3.5 w-3.5 shrink-0 text-accent/80" />
                          <span className="truncate font-medium">
                            {schema.name}
                          </span>
                          {schema.isSystem && (
                            <span className="ml-auto text-[9px] uppercase text-text-muted">
                              sys
                            </span>
                          )}
                        </button>

                        {isSchemaExpanded && (
                          <div className="ml-4 border-l border-border-subtle/60 pl-1.5 space-y-0.5 mt-0.5">
                            {isLoadingTables && (
                              <div className="flex items-center gap-1.5 px-2 py-1 text-[11px] text-text-muted">
                                <Loader2 className="h-3 w-3 animate-spin" />
                                Loading tables...
                              </div>
                            )}

                            {!isLoadingTables && tables.length === 0 && (
                              <div className="px-2 py-1 text-[11px] text-text-muted">
                                No tables or views
                              </div>
                            )}

                            {tables.map((tbl) => {
                              const tKey = tableKey(
                                conn.id,
                                schema.name,
                                tbl.name,
                              );
                              const isTableExpanded = Boolean(
                                expandedTables[tKey],
                              );
                              const isTableSelected =
                                selectedTable?.connectionId === conn.id &&
                                selectedTable.schema === schema.name &&
                                selectedTable.table === tbl.name;
                              const detail = tableDetails[tKey];
                              const isLoadingDetail = Boolean(loadingKeys[tKey]);

                              return (
                                <div key={tbl.name}>
                                  <div
                                    draggable
                                    onDragStart={(e) => {
                                      e.dataTransfer.setData(
                                        "application/qp-table",
                                        JSON.stringify({
                                          connectionId: conn.id,
                                          schema: schema.name,
                                          table: tbl.name,
                                        }),
                                      );
                                      e.dataTransfer.effectAllowed = "copy";
                                    }}
                                    className={clsx(
                                      "flex items-center gap-1 rounded px-1 py-1 text-xs cursor-grab active:cursor-grabbing",
                                      isTableSelected
                                        ? "bg-accent/15 text-text-primary font-medium"
                                        : "text-text-secondary hover:bg-bg-primary/60 hover:text-text-primary",
                                    )}
                                  >
                                    <button
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        void toggleTable(
                                          conn.id,
                                          schema.name,
                                          tbl.name,
                                        );
                                      }}
                                      className="p-0.5 hover:text-text-primary cursor-pointer"
                                      aria-label={`Expand ${tbl.name}`}
                                    >
                                      {isTableExpanded ? (
                                        <ChevronDown className="h-3 w-3 text-text-muted" />
                                      ) : (
                                        <ChevronRight className="h-3 w-3 text-text-muted" />
                                      )}
                                    </button>
                                    <div
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        void selectTable(
                                          conn.id,
                                          schema.name,
                                          tbl.name,
                                        );
                                      }}
                                      className="flex flex-1 items-center gap-1.5 min-w-0"
                                    >
                                      {tbl.kind === "table" ? (
                                        <Table2 className="h-3.5 w-3.5 shrink-0 text-accent" />
                                      ) : (
                                        <Eye className="h-3.5 w-3.5 shrink-0 text-warning" />
                                      )}
                                      <span className="truncate font-mono text-[11px]">
                                        {tbl.name}
                                      </span>
                                    </div>
                                    <button
                                      onClick={(e) => {
                                        e.stopPropagation();
                                        void addTableToCanvas(
                                          conn.id,
                                          schema.name,
                                          tbl.name,
                                          detail,
                                        );
                                      }}
                                      className="rounded p-0.5 text-text-muted opacity-70 hover:bg-accent/20 hover:text-accent hover:opacity-100 cursor-pointer"
                                      title="Add table to Schema Canvas"
                                      aria-label={`Add ${tbl.name} to Schema Canvas`}
                                    >
                                      <Layers className="h-3 w-3" />
                                    </button>
                                  </div>

                                  {isTableExpanded && (
                                    <div className="ml-5 border-l border-border-subtle/50 pl-2 py-0.5 space-y-0.5">
                                      {isLoadingDetail && !detail && (
                                        <div className="flex items-center gap-1 text-[10px] text-text-muted py-0.5">
                                          <Loader2 className="h-2.5 w-2.5 animate-spin" />
                                          Loading columns...
                                        </div>
                                      )}
                                      {detail?.columns.map((col) => (
                                        <div
                                          key={col.name}
                                          className="flex items-center justify-between gap-2 py-0.5 text-[11px]"
                                        >
                                          <div className="flex items-center gap-1 min-w-0">
                                            {col.isPrimaryKey ? (
                                              <KeyRound className="h-2.5 w-2.5 shrink-0 text-warning" />
                                            ) : col.isForeignKey ? (
                                              <Link2 className="h-2.5 w-2.5 shrink-0 text-accent" />
                                            ) : (
                                              <span className="w-2.5 shrink-0" />
                                            )}
                                            <span className="truncate font-mono text-text-secondary">
                                              {col.name}
                                            </span>
                                          </div>
                                          <span className="shrink-0 font-mono text-[10px] text-text-muted">
                                            {col.udtName}
                                          </span>
                                        </div>
                                      ))}
                                    </div>
                                  )}
                                </div>
                              );
                            })}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          );
        })}
      </div>
    </aside>
  );
}
