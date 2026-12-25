import { useEffect, useRef, useState } from "react";
import Editor, { type OnMount } from "@monaco-editor/react";
import {
  AlertTriangle,
  ArrowLeftRight,
  CheckCircle2,
  Clock,
  Layers,
  Loader2,
  Play,
  Plus,
  ShieldCheck,
  Square,
  X,
} from "lucide-react";
import { clsx } from "clsx";
import { Button } from "@/components/ui/Button";
import { QueryResultsGrid } from "@/features/query-results/QueryResultsGrid";
import { useAppStore } from "@/stores/useAppStore";
import { useMetadataStore } from "@/stores/useMetadataStore";
import { useSqlEditorStore } from "@/stores/useSqlEditorStore";

export function SqlEditorWorkspace() {
  const { theme, connections, selectedConnectionId } = useAppStore();
  const { tablesBySchema, tableDetails } = useMetadataStore();
  const {
    tabs,
    activeTabId,
    maxRows,
    createTab,
    closeTab,
    setActiveTab,
    updateTabSql,
    setMaxRows,
    syncTabToBuilder,
    generateDiagramFromTab,
    executeTab,
    cancelTab,
    fetchPage,
    exportTabResults,
  } = useSqlEditorStore();

  const activeTab = tabs.find((t) => t.id === activeTabId) ?? tabs[0];
  const selectedConnection = connections.find(
    (c) => c.id === selectedConnectionId,
  );
  const completionDisposableRef = useRef<{ dispose: () => void } | null>(null);
  const [elapsedMs, setElapsedMs] = useState(0);

  useEffect(() => {
    if (!activeTab.executing || !activeTab.startedAt) {
      setElapsedMs(0);
      return;
    }
    const start = activeTab.startedAt;
    setElapsedMs(Date.now() - start);
    const timer = window.setInterval(() => {
      setElapsedMs(Date.now() - start);
    }, 100);
    return () => window.clearInterval(timer);
  }, [activeTab.executing, activeTab.startedAt]);

  useEffect(() => {
    return () => {
      completionDisposableRef.current?.dispose();
    };
  }, []);

  const handleRun = () => {
    if (!selectedConnection?.isConnected || activeTab.executing) return;
    void executeTab(activeTab.id, selectedConnection.id);
  };

  const handleEditorMount: OnMount = (editor, monaco) => {
    // Register Ctrl+Enter / Cmd+Enter shortcut to execute the current tab.
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.Enter, () => {
      const store = useSqlEditorStore.getState();
      const connId = useAppStore.getState().selectedConnectionId;
      const conn = useAppStore
        .getState()
        .connections.find((c) => c.id === connId);
      if (conn?.isConnected) {
        void store.executeTab(store.activeTabId, conn.id);
      }
    });

    completionDisposableRef.current?.dispose();
    completionDisposableRef.current =
      monaco.languages.registerCompletionItemProvider("sql", {
        provideCompletionItems: (model: any, position: any) => {
          const word = model.getWordUntilPosition(position);
          const range = {
            startLineNumber: position.lineNumber,
            endLineNumber: position.lineNumber,
            startColumn: word.startColumn,
            endColumn: word.endColumn,
          };

          const suggestions: Array<{
            label: string;
            kind: number;
            insertText: string;
            detail?: string;
            range: typeof range;
          }> = [];

          const seen = new Set<string>();
          for (const tblList of Object.values(tablesBySchema)) {
            for (const t of tblList) {
              if (!seen.has(t.name)) {
                seen.add(t.name);
                suggestions.push({
                  label: t.name,
                  kind: monaco.languages.CompletionItemKind.Struct,
                  insertText: t.name,
                  detail: `${t.schema} (${t.kind})`,
                  range,
                });
              }
            }
          }

          for (const detail of Object.values(tableDetails)) {
            for (const col of detail.columns) {
              const key = `${detail.name}.${col.name}`;
              if (!seen.has(key)) {
                seen.add(key);
                suggestions.push({
                  label: col.name,
                  kind: monaco.languages.CompletionItemKind.Field,
                  insertText: col.name,
                  detail: `${detail.name} (${col.udtName})`,
                  range,
                });
              }
            }
          }

          return { suggestions };
        },
      });
  };

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Query Tabs Bar */}
      <div className="flex items-center gap-1 border-b border-border-subtle bg-bg-secondary/60 px-2 pt-1.5 overflow-x-auto">
        {tabs.map((tab) => {
          const isActive = tab.id === activeTab.id;
          return (
            <div
              key={tab.id}
              onClick={() => setActiveTab(tab.id)}
              className={clsx(
                "group flex items-center gap-2 rounded-t-md border border-b-0 px-3 py-1.5 text-xs cursor-pointer",
                isActive
                  ? "border-border-subtle bg-bg-primary text-text-primary font-medium"
                  : "border-transparent text-text-muted hover:text-text-secondary",
              )}
            >
              <span>{tab.title}</span>
              {tabs.length > 1 && (
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    closeTab(tab.id);
                  }}
                  className="rounded p-0.5 opacity-60 hover:bg-bg-elevated hover:opacity-100 cursor-pointer"
                  aria-label={`Close ${tab.title}`}
                >
                  <X className="h-3 w-3" />
                </button>
              )}
            </div>
          );
        })}

        <Button
          variant="ghost"
          size="sm"
          onClick={() => createTab()}
          title="New query tab"
        >
          <Plus className="h-3.5 w-3.5" />
        </Button>
      </div>

      {/* Execution Toolbar */}
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border-subtle bg-bg-secondary/40 px-4 py-2 text-xs">
        <div className="flex items-center gap-2">
          {activeTab.executing ? (
            <Button
              variant="danger"
              size="sm"
              onClick={() => void cancelTab(activeTab.id)}
            >
              <Square className="h-3 w-3" />
              Cancel
            </Button>
          ) : (
            <Button
              variant="primary"
              size="sm"
              disabled={!selectedConnection?.isConnected}
              onClick={handleRun}
              title="Run query (Ctrl+Enter)"
            >
              <Play className="h-3.5 w-3.5" />
              Run
            </Button>
          )}

          <Button
            variant="secondary"
            size="sm"
            onClick={() => void syncTabToBuilder(activeTab.id)}
            title="Parse SQL into Visual Query Builder"
          >
            <ArrowLeftRight className="h-3.5 w-3.5" />
            Sync to Builder
          </Button>

          <Button
            variant="secondary"
            size="sm"
            disabled={!selectedConnection?.isConnected}
            onClick={() => void generateDiagramFromTab(activeTab.id)}
            title="Generate Schema Canvas diagram from this SQL query"
          >
            <Layers className="h-3.5 w-3.5" />
            Generate Diagram
          </Button>

          <label className="flex items-center gap-1 text-text-muted ml-2">
            Max Rows
            <input
              type="number"
              min={1}
              max={10000}
              value={maxRows}
              onChange={(e) => setMaxRows(Number(e.target.value) || 1000)}
              className="h-7 w-20 rounded border border-border-subtle bg-bg-primary px-2 text-xs text-text-primary"
            />
          </label>
        </div>

        {/* Clear Target Connection Banner */}
        <div className="flex items-center gap-2">
          {activeTab.executing && (
            <span className="inline-flex items-center gap-1.5 rounded bg-accent/15 px-2 py-0.5 font-mono text-[11px] font-semibold text-accent">
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
              Running · {(elapsedMs / 1000).toFixed(1)}s
            </span>
          )}
          {!activeTab.executing && activeTab.summary && (
            <span
              className="inline-flex items-center gap-1 rounded bg-bg-elevated px-2 py-0.5 font-mono text-[11px] text-text-secondary border border-border-subtle"
              title="Last execution time"
            >
              <Clock className="h-3 w-3 text-success" />
              {activeTab.summary.durationMs} ms
            </span>
          )}
          {selectedConnection?.isConnected ? (
            <div className="flex items-center gap-1.5 rounded border border-border-subtle bg-bg-elevated px-2.5 py-1 text-[11px]">
              <span className="h-2 w-2 rounded-full bg-success" />
              <span className="font-medium text-text-primary">
                {selectedConnection.name}
              </span>
              <span className="text-text-muted">
                · {selectedConnection.databaseName}
              </span>
              {selectedConnection.readOnly && (
                <ShieldCheck className="h-3.5 w-3.5 text-success" />
              )}
            </div>
          ) : (
            <span className="text-warning text-[11px]">
              Connect to a PostgreSQL database to run queries
            </span>
          )}
        </div>
      </div>

      {/* Sync Status Banner */}
      {activeTab.syncStatus === "partial" && (
        <div className="flex items-center gap-2 border-b border-warning/30 bg-warning/10 px-4 py-1.5 text-xs text-warning">
          <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
          <span>
            Partial visual sync: {activeTab.syncWarnings.join(" ")} Original SQL
            is preserved.
          </span>
        </div>
      )}
      {activeTab.syncStatus === "full" && (
        <div className="flex items-center gap-2 border-b border-success/30 bg-success/10 px-4 py-1.5 text-xs text-success">
          <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
          <span>Synchronized with Visual Query Builder.</span>
        </div>
      )}

      {/* Split Editor + Results */}
      <div className="flex flex-1 flex-col min-h-0">
        <div className="h-1/2 min-h-[180px] border-b border-border-subtle">
          <Editor
            height="100%"
            language="sql"
            theme={theme === "dark" ? "vs-dark" : "light"}
            value={activeTab.sql}
            onChange={(val) => updateTabSql(activeTab.id, val ?? "")}
            onMount={handleEditorMount}
            options={{
              minimap: { enabled: false },
              fontSize: 13,
              lineNumbers: "on",
              automaticLayout: true,
              scrollBeyondLastLine: false,
              wordWrap: "on",
            }}
          />
        </div>

        <div className="h-1/2 min-h-[180px]">
          <QueryResultsGrid
            summary={activeTab.summary}
            page={activeTab.currentPage}
            error={activeTab.error}
            onPageChange={(page, pageSize) =>
              void fetchPage(activeTab.id, page, pageSize)
            }
            onExport={(format) => void exportTabResults(activeTab.id, format)}
          />
        </div>
      </div>
    </div>
  );
}
