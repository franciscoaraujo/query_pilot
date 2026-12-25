import { useEffect } from "react";
import {
  CheckCircle2,
  Clock,
  Play,
  RefreshCw,
  Search,
  XCircle,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { useSqlEditorStore } from "@/stores/useSqlEditorStore";

export function QueryHistoryPanel() {
  const {
    history,
    historySearch,
    loadingHistory,
    setHistorySearch,
    fetchHistory,
    openSqlInNewTab,
  } = useSqlEditorStore();

  useEffect(() => {
    void fetchHistory();
  }, [fetchHistory]);

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="flex items-center justify-between gap-3 border-b border-border-subtle bg-bg-secondary/60 px-4 py-2.5">
        <div className="flex items-center gap-3">
          <span className="text-xs font-semibold text-text-primary">
            Query History
          </span>
          <div className="relative">
            <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-text-muted" />
            <input
              type="text"
              placeholder="Search SQL or connection..."
              value={historySearch}
              onChange={(e) => {
                setHistorySearch(e.target.value);
                void fetchHistory(e.target.value);
              }}
              className="h-7.5 w-64 rounded-md border border-border-subtle bg-bg-primary pl-8 pr-3 text-xs text-text-primary focus:border-accent focus:outline-none"
            />
          </div>
        </div>

        <Button
          variant="secondary"
          size="sm"
          onClick={() => void fetchHistory()}
          disabled={loadingHistory}
        >
          <RefreshCw
            className={`h-3.5 w-3.5 ${loadingHistory ? "animate-spin" : ""}`}
          />
          Refresh
        </Button>
      </div>

      <div className="flex-1 overflow-y-auto p-4 space-y-2.5">
        {history.length === 0 ? (
          <div className="rounded-lg border border-dashed border-border-subtle p-8 text-center text-xs text-text-muted">
            No query executions recorded yet.
          </div>
        ) : (
          history.map((entry) => (
            <div
              key={entry.id}
              className="rounded-lg border border-border-subtle bg-bg-secondary/40 p-3 text-xs space-y-2"
            >
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  {entry.status === "success" ? (
                    <CheckCircle2 className="h-3.5 w-3.5 text-success" />
                  ) : entry.status === "cancelled" ? (
                    <Clock className="h-3.5 w-3.5 text-warning" />
                  ) : (
                    <XCircle className="h-3.5 w-3.5 text-danger" />
                  )}
                  <span className="font-semibold text-text-primary">
                    {entry.connectionName}
                  </span>
                  <span className="text-text-muted">
                    {new Date(entry.executedAt).toLocaleString()}
                  </span>
                </div>

                <div className="flex items-center gap-3">
                  <span className="text-text-muted">{entry.durationMs} ms</span>
                  {entry.rowCount !== null && (
                    <span className="text-text-secondary">
                      {entry.rowCount} row(s)
                    </span>
                  )}
                  <Button
                    variant="secondary"
                    size="sm"
                    onClick={() =>
                      openSqlInNewTab("From History", entry.sql)
                    }
                  >
                    <Play className="h-3 w-3" />
                    Open in Editor
                  </Button>
                </div>
              </div>

              <pre className="overflow-x-auto rounded bg-bg-primary p-2 font-mono text-[11px] text-text-primary">
                {entry.sql}
              </pre>

              {entry.errorMessage && (
                <p className="text-[11px] text-danger font-mono">
                  {entry.errorMessage}
                </p>
              )}
            </div>
          ))
        )}
      </div>
    </div>
  );
}
