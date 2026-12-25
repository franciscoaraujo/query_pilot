import { useEffect, useMemo, useState } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Clock,
  Gauge,
  Play,
  RefreshCw,
  Rows3,
  Zap,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { useAppStore } from "@/stores/useAppStore";
import { useSqlEditorStore } from "@/stores/useSqlEditorStore";

export function PerformanceDashboard() {
  const { history, loadingHistory, fetchHistory, openSqlInNewTab } =
    useSqlEditorStore();
  const { connections } = useAppStore();
  const [selectedConnFilter, setSelectedConnFilter] = useState<string>("all");

  useEffect(() => {
    void fetchHistory("");
  }, [fetchHistory]);

  const filtered = useMemo(() => {
    if (selectedConnFilter === "all") return history;
    return history.filter((h) => h.connectionId === selectedConnFilter);
  }, [history, selectedConnFilter]);

  const metrics = useMemo(() => {
    if (filtered.length === 0) {
      return {
        total: 0,
        successCount: 0,
        errorCount: 0,
        successRate: 0,
        avgMs: 0,
        p95Ms: 0,
        maxMs: 0,
        totalRows: 0,
      };
    }

    const durations = filtered.map((h) => h.durationMs).sort((a, b) => a - b);
    const totalMs = durations.reduce((acc, v) => acc + v, 0);
    const p95Idx = Math.min(
      durations.length - 1,
      Math.floor(durations.length * 0.95),
    );
    const successCount = filtered.filter((h) => h.status === "success").length;
    const errorCount = filtered.filter((h) => h.status === "error").length;
    const totalRows = filtered.reduce((acc, h) => acc + (h.rowCount ?? 0), 0);

    return {
      total: filtered.length,
      successCount,
      errorCount,
      successRate: Math.round((successCount / filtered.length) * 100),
      avgMs: Math.round(totalMs / filtered.length),
      p95Ms: durations[p95Idx],
      maxMs: durations[durations.length - 1],
      totalRows,
    };
  }, [filtered]);

  const timeline = useMemo(
    () => [...filtered].slice(0, 30).reverse(),
    [filtered],
  );

  const slowest = useMemo(
    () =>
      [...filtered]
        .sort((a, b) => b.durationMs - a.durationMs)
        .slice(0, 6),
    [filtered],
  );

  const chartMaxMs = Math.max(1, ...timeline.map((t) => t.durationMs));

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border-subtle bg-bg-secondary/60 px-4 py-2.5">
        <div className="flex items-center gap-2.5">
          <Activity className="h-4 w-4 text-accent" />
          <span className="text-xs font-semibold text-text-primary">
            Query Performance Dashboard
          </span>
        </div>

        <div className="flex items-center gap-2">
          <select
            value={selectedConnFilter}
            onChange={(e) => setSelectedConnFilter(e.target.value)}
            className="h-7.5 rounded-md border border-border-subtle bg-bg-primary px-2.5 text-xs text-text-primary"
          >
            <option value="all">All Connections</option>
            {connections.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name} ({c.databaseName})
              </option>
            ))}
          </select>

          <Button
            variant="secondary"
            size="sm"
            onClick={() => void fetchHistory("")}
            disabled={loadingHistory}
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${loadingHistory ? "animate-spin" : ""}`}
            />
            Refresh
          </Button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-5 space-y-5">
        {/* KPI Cards */}
        <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
          <div className="rounded-xl border border-border-subtle bg-bg-secondary/60 p-4">
            <div className="flex items-center justify-between text-xs text-text-muted">
              <span>Executions</span>
              <Zap className="h-3.5 w-3.5 text-accent" />
            </div>
            <div className="mt-1.5 text-2xl font-semibold text-text-primary font-mono">
              {metrics.total}
            </div>
            <div className="mt-1 text-[11px] text-text-secondary">
              {metrics.successRate}% success ({metrics.errorCount} error(s))
            </div>
          </div>

          <div className="rounded-xl border border-border-subtle bg-bg-secondary/60 p-4">
            <div className="flex items-center justify-between text-xs text-text-muted">
              <span>Avg Latency</span>
              <Clock className="h-3.5 w-3.5 text-success" />
            </div>
            <div className="mt-1.5 text-2xl font-semibold text-text-primary font-mono">
              {metrics.avgMs} ms
            </div>
            <div className="mt-1 text-[11px] text-text-secondary">
              P95: <span className="font-mono">{metrics.p95Ms} ms</span>
            </div>
          </div>

          <div className="rounded-xl border border-border-subtle bg-bg-secondary/60 p-4">
            <div className="flex items-center justify-between text-xs text-text-muted">
              <span>Peak Duration</span>
              <Gauge className="h-3.5 w-3.5 text-warning" />
            </div>
            <div className="mt-1.5 text-2xl font-semibold text-text-primary font-mono">
              {metrics.maxMs} ms
            </div>
            <div className="mt-1 text-[11px] text-text-secondary">
              Slowest recorded query
            </div>
          </div>

          <div className="rounded-xl border border-border-subtle bg-bg-secondary/60 p-4">
            <div className="flex items-center justify-between text-xs text-text-muted">
              <span>Rows Returned</span>
              <Rows3 className="h-3.5 w-3.5 text-accent" />
            </div>
            <div className="mt-1.5 text-2xl font-semibold text-text-primary font-mono">
              {metrics.totalRows.toLocaleString()}
            </div>
            <div className="mt-1 text-[11px] text-text-secondary">
              Across filtered runs
            </div>
          </div>
        </div>

        {/* Execution Duration Timeline */}
        <section className="rounded-xl border border-border-subtle bg-bg-secondary/40 p-4 space-y-3">
          <div className="flex items-center justify-between text-xs">
            <span className="font-semibold text-text-primary">
              Execution Latency Timeline (Last {timeline.length} Runs)
            </span>
            <div className="flex items-center gap-3 text-[11px] text-text-muted">
              <span className="flex items-center gap-1">
                <span className="h-2 w-2 rounded-xs bg-success" />
                Success
              </span>
              <span className="flex items-center gap-1">
                <span className="h-2 w-2 rounded-xs bg-danger" />
                Error
              </span>
              <span className="flex items-center gap-1">
                <span className="h-2 w-2 rounded-xs bg-warning" />
                Cancelled
              </span>
            </div>
          </div>

          {timeline.length === 0 ? (
            <div className="flex h-36 items-center justify-center rounded-lg border border-dashed border-border-subtle text-xs text-text-muted">
              Run queries in the SQL Editor to populate latency metrics.
            </div>
          ) : (
            <div className="flex h-40 items-end gap-1.5 rounded-lg border border-border-subtle bg-bg-primary/60 p-3">
              {timeline.map((item) => {
                const heightPct = Math.max(
                  6,
                  Math.round((item.durationMs / chartMaxMs) * 100),
                );
                const barColor =
                  item.status === "success"
                    ? "bg-success/80 hover:bg-success"
                    : item.status === "cancelled"
                      ? "bg-warning/80 hover:bg-warning"
                      : "bg-danger/80 hover:bg-danger";

                return (
                  <div
                    key={item.id}
                    onClick={() => openSqlInNewTab("From Dashboard", item.sql)}
                    title={`${item.durationMs} ms · ${item.connectionName}\n${item.sql.slice(0, 120)}`}
                    className="group relative flex-1 h-full flex items-end cursor-pointer"
                  >
                    <div
                      style={{ height: `${heightPct}%` }}
                      className={`w-full rounded-t-sm transition-all ${barColor}`}
                    />
                  </div>
                );
              })}
            </div>
          )}
        </section>

        {/* Slowest Queries Leaderboard */}
        <section className="rounded-xl border border-border-subtle bg-bg-secondary/40 p-4 space-y-3">
          <h3 className="text-xs font-semibold text-text-primary">
            Slowest Queries
          </h3>

          {slowest.length === 0 ? (
            <p className="text-xs text-text-muted">No queries recorded yet.</p>
          ) : (
            <div className="space-y-2">
              {slowest.map((item) => {
                const ratio = Math.max(
                  4,
                  Math.round((item.durationMs / Math.max(1, metrics.maxMs)) * 100),
                );
                return (
                  <div
                    key={item.id}
                    className="rounded-lg border border-border-subtle bg-bg-primary/60 p-3 text-xs space-y-2"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        {item.status === "success" ? (
                          <CheckCircle2 className="h-3.5 w-3.5 text-success" />
                        ) : (
                          <AlertTriangle className="h-3.5 w-3.5 text-danger" />
                        )}
                        <span className="font-semibold text-text-primary">
                          {item.connectionName}
                        </span>
                        <span className="font-mono font-semibold text-warning">
                          {item.durationMs} ms
                        </span>
                        {item.rowCount !== null && (
                          <span className="text-text-muted">
                            · {item.rowCount} row(s)
                          </span>
                        )}
                      </div>

                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() =>
                          openSqlInNewTab("Optimize Query", item.sql)
                        }
                      >
                        <Play className="h-3 w-3" />
                        Open in Editor
                      </Button>
                    </div>

                    <div className="h-1.5 w-full rounded-full bg-bg-secondary overflow-hidden">
                      <div
                        style={{ width: `${ratio}%` }}
                        className="h-full bg-accent rounded-full"
                      />
                    </div>

                    <pre className="overflow-x-auto font-mono text-[11px] text-text-secondary max-h-16">
                      {item.sql}
                    </pre>
                  </div>
                );
              })}
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
