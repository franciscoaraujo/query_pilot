import { useRef, type MouseEvent } from "react";
import {
  Activity,
  AlertCircle,
  Code2,
  Database,
  History,
  Layers,
  Moon,
  Plus,
  ShieldCheck,
  Sparkles,
  Sun,
  Table2,
  TerminalSquare,
  X,
} from "lucide-react";
import { clsx } from "clsx";
import { Button } from "@/components/ui/Button";
import { AiAssistantPanel } from "@/features/ai-assistant/AiAssistantPanel";
import { DatabaseExplorerSidebar } from "@/features/database-explorer/DatabaseExplorerSidebar";
import { TableInspector } from "@/features/database-explorer/TableInspector";
import { VisualQueryBuilder } from "@/features/query-builder/VisualQueryBuilder";
import { PerformanceDashboard } from "@/features/performance-dashboard/PerformanceDashboard";
import { QueryHistoryPanel } from "@/features/query-history/QueryHistoryPanel";
import { SchemaCanvas } from "@/features/schema-canvas/SchemaCanvas";
import { SqlEditorWorkspace } from "@/features/sql-editor/SqlEditorWorkspace";
import { useAppStore } from "@/stores/useAppStore";
import { useCanvasStore } from "@/stores/useCanvasStore";
import { useMetadataStore } from "@/stores/useMetadataStore";

export function AppShell() {
  const {
    theme,
    toggleTheme,
    sidebarWidth,
    setSidebarWidth,
    workspaceView,
    setWorkspaceView,
    connections,
    activeSessions,
    selectedConnectionId,
    errorMessage,
    clearError,
    openCreateModal,
  } = useAppStore();

  const { selectedTable, metadataError, clearError: clearMetadataError } =
    useMetadataStore();
  const { nodes: canvasNodes, canvasError } = useCanvasStore();

  const activeError = errorMessage ?? metadataError ?? canvasError;
  const dismissError = () => {
    clearError();
    clearMetadataError();
  };

  const draggingRef = useRef(false);

  const selectedConnection = connections.find(
    (c) => c.id === selectedConnectionId,
  );
  const activeSession = selectedConnectionId
    ? activeSessions[selectedConnectionId]
    : undefined;

  const handleResizeStart = (e: MouseEvent) => {
    e.preventDefault();
    draggingRef.current = true;
    const startX = e.clientX;
    const startWidth = sidebarWidth;

    const onMove = (moveEvent: globalThis.MouseEvent) => {
      if (!draggingRef.current) return;
      setSidebarWidth(startWidth + (moveEvent.clientX - startX));
    };

    const onUp = () => {
      draggingRef.current = false;
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  return (
    <div className="flex h-screen w-screen flex-col bg-bg-primary text-text-primary overflow-hidden">
      {/* Top Bar */}
      <header className="flex h-11 shrink-0 items-center justify-between border-b border-border-subtle bg-bg-secondary px-4">
        <div className="flex items-center gap-3">
          <div className="flex items-center gap-2">
            <Database className="h-4 w-4 text-accent" />
            <span className="text-sm font-semibold tracking-tight">
              Query Pilot
            </span>
          </div>
          <span className="rounded bg-bg-elevated px-1.5 py-0.5 text-[10px] font-medium text-text-muted border border-border-subtle">
            Phase 7 · Multi-Engine & Advisor
          </span>
        </div>

        <div className="flex items-center gap-3">
          {selectedConnection ? (
            <div className="flex items-center gap-2 rounded-md border border-border-subtle bg-bg-elevated px-2.5 py-1 text-xs">
              <span
                className={`h-2 w-2 rounded-full ${
                  selectedConnection.isConnected ? "bg-success" : "bg-text-muted"
                }`}
              />
              <span className="font-medium text-text-primary">
                {selectedConnection.name}
              </span>
              <span className="text-text-muted">
                ({selectedConnection.databaseName})
              </span>
              {selectedConnection.readOnly && (
                <ShieldCheck className="h-3.5 w-3.5 text-success" />
              )}
            </div>
          ) : (
            <span className="text-xs text-text-muted">
              No active connection selected
            </span>
          )}

          <Button
            variant="ghost"
            size="sm"
            onClick={toggleTheme}
            title={`Switch to ${theme === "dark" ? "light" : "dark"} theme`}
            aria-label="Toggle theme"
          >
            {theme === "dark" ? (
              <Sun className="h-4 w-4" />
            ) : (
              <Moon className="h-4 w-4" />
            )}
          </Button>
        </div>
      </header>

      {/* Error Banner */}
      {activeError && (
        <div className="flex items-center justify-between border-b border-danger/30 bg-danger/10 px-4 py-2 text-xs text-danger">
          <div className="flex items-center gap-2">
            <AlertCircle className="h-4 w-4 shrink-0" />
            <span>{activeError}</span>
          </div>
          <button
            onClick={dismissError}
            className="hover:opacity-75 cursor-pointer"
            aria-label="Dismiss error"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Main Resizable Split Workspace */}
      <div className="flex flex-1 min-h-0">
        <div style={{ width: sidebarWidth }} className="shrink-0 h-full">
          <DatabaseExplorerSidebar />
        </div>

        {/* Resize Handle */}
        <div
          onMouseDown={handleResizeStart}
          className="w-1 shrink-0 cursor-col-resize bg-transparent hover:bg-accent/50 transition-colors"
          title="Drag to resize sidebar"
        />

        {/* Central Workspace */}
        <main className="flex-1 flex flex-col min-w-0 bg-bg-primary overflow-hidden">
          {/* Workspace Tabs */}
          <div className="flex items-center gap-1 border-b border-border-subtle bg-bg-secondary/40 px-4">
            <button
              onClick={() => setWorkspaceView("overview")}
              className={clsx(
                "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                workspaceView === "overview"
                  ? "border-accent text-text-primary"
                  : "border-transparent text-text-muted hover:text-text-secondary",
              )}
            >
              <Database className="h-3.5 w-3.5" />
              Overview
            </button>
            <button
              onClick={() => setWorkspaceView("canvas")}
              className={clsx(
                "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                workspaceView === "canvas"
                  ? "border-accent text-text-primary"
                  : "border-transparent text-text-muted hover:text-text-secondary",
              )}
            >
              <Layers className="h-3.5 w-3.5" />
              Schema Canvas
              {canvasNodes.length > 0 && (
                <span className="rounded-full bg-accent/20 px-1.5 py-0.2 text-[10px] text-accent">
                  {canvasNodes.length}
                </span>
              )}
            </button>
            <button
              onClick={() => setWorkspaceView("builder")}
              className={clsx(
                "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                workspaceView === "builder"
                  ? "border-accent text-text-primary"
                  : "border-transparent text-text-muted hover:text-text-secondary",
              )}
            >
              <TerminalSquare className="h-3.5 w-3.5" />
              Query Builder
            </button>
            <button
              onClick={() => setWorkspaceView("editor")}
              className={clsx(
                "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                workspaceView === "editor"
                  ? "border-accent text-text-primary"
                  : "border-transparent text-text-muted hover:text-text-secondary",
              )}
            >
              <Code2 className="h-3.5 w-3.5" />
              SQL Editor
            </button>
            <button
              onClick={() => setWorkspaceView("history")}
              className={clsx(
                "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                workspaceView === "history"
                  ? "border-accent text-text-primary"
                  : "border-transparent text-text-muted hover:text-text-secondary",
              )}
            >
              <History className="h-3.5 w-3.5" />
              History
            </button>
            <button
              onClick={() => setWorkspaceView("performance")}
              className={clsx(
                "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                workspaceView === "performance"
                  ? "border-accent text-text-primary"
                  : "border-transparent text-text-muted hover:text-text-secondary",
              )}
            >
              <Activity className="h-3.5 w-3.5" />
              Performance
            </button>
            <button
              onClick={() => setWorkspaceView("ai")}
              className={clsx(
                "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                workspaceView === "ai"
                  ? "border-accent text-text-primary"
                  : "border-transparent text-text-muted hover:text-text-secondary",
              )}
            >
              <Sparkles className="h-3.5 w-3.5" />
              AI Assistant
            </button>
            {selectedTable && (
              <button
                onClick={() => setWorkspaceView("inspector")}
                className={clsx(
                  "flex items-center gap-1.5 border-b-2 px-3 py-2 text-xs font-medium transition-colors cursor-pointer",
                  workspaceView === "inspector"
                    ? "border-accent text-text-primary"
                    : "border-transparent text-text-muted hover:text-text-secondary",
                )}
              >
                <Table2 className="h-3.5 w-3.5" />
                {selectedTable.schema}.{selectedTable.table}
              </button>
            )}
          </div>

          {workspaceView === "canvas" ? (
            <div className="flex-1 min-h-0">
              <SchemaCanvas />
            </div>
          ) : workspaceView === "builder" ? (
            <div className="flex-1 min-h-0">
              <VisualQueryBuilder />
            </div>
          ) : workspaceView === "editor" ? (
            <div className="flex-1 min-h-0">
              <SqlEditorWorkspace />
            </div>
          ) : workspaceView === "history" ? (
            <div className="flex-1 min-h-0">
              <QueryHistoryPanel />
            </div>
          ) : workspaceView === "performance" ? (
            <div className="flex-1 min-h-0">
              <PerformanceDashboard />
            </div>
          ) : workspaceView === "ai" ? (
            <div className="flex-1 min-h-0">
              <AiAssistantPanel />
            </div>
          ) : workspaceView === "inspector" && selectedTable ? (
            <div className="flex-1 min-h-0">
              <TableInspector selected={selectedTable} />
            </div>
          ) : (
            <div className="flex-1 flex flex-col p-6 overflow-y-auto">
              <div className="mx-auto my-auto max-w-2xl w-full space-y-6">
            <div className="rounded-xl border border-border-subtle bg-bg-secondary p-6">
              <div className="flex items-start justify-between gap-4">
                <div>
                  <h1 className="text-lg font-semibold text-text-primary">
                    {activeSession
                      ? `Connected to ${activeSession.name}`
                      : "Welcome to Query Pilot"}
                  </h1>
                  <p className="mt-1 text-sm text-text-secondary">
                    {activeSession
                      ? `PostgreSQL session active on database "${activeSession.databaseName}" (${
                          activeSession.readOnly ? "Read-Only" : "Read/Write"
                        }).`
                      : "Create and test a PostgreSQL connection in the Database Explorer to begin."}
                  </p>
                </div>

                <Button variant="primary" onClick={openCreateModal}>
                  <Plus className="h-4 w-4" />
                  New Connection
                </Button>
              </div>

              {activeSession?.serverVersion && (
                <div className="mt-4 rounded-lg border border-border-subtle bg-bg-primary p-3 font-mono text-xs text-text-secondary">
                  {activeSession.serverVersion}
                </div>
              )}
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
              <div className="rounded-lg border border-border-subtle bg-bg-secondary/60 p-4">
                <Layers className="h-4 w-4 text-accent mb-2" />
                <h3 className="text-xs font-semibold text-text-primary">
                  Schema Canvas
                </h3>
                <p className="text-[11px] text-text-muted mt-1">
                  Planned for Phase 3: interactive ER diagrams with React Flow.
                </p>
              </div>

              <div className="rounded-lg border border-border-subtle bg-bg-secondary/60 p-4">
                <TerminalSquare className="h-4 w-4 text-accent mb-2" />
                <h3 className="text-xs font-semibold text-text-primary">
                  Visual Query & SQL
                </h3>
                <p className="text-[11px] text-text-muted mt-1">
                  Planned for Phases 4–5: bidirectional Query Builder & Monaco Editor.
                </p>
              </div>

              <div className="rounded-lg border border-border-subtle bg-bg-secondary/60 p-4">
                <Sparkles className="h-4 w-4 text-accent mb-2" />
                <h3 className="text-xs font-semibold text-text-primary">
                  AI SQL Assistant
                </h3>
                <p className="text-[11px] text-text-muted mt-1">
                  Planned for Phase 6: local Ollama & cloud LLMs via Query Model.
                </p>
              </div>
            </div>
              </div>
            </div>
          )}
        </main>
      </div>

      {/* Bottom Status Bar */}
      <footer className="flex h-6 shrink-0 items-center justify-between border-t border-border-subtle bg-bg-secondary px-4 text-[11px] text-text-muted">
        <span>
          {Object.keys(activeSessions).length} active session(s) ·{" "}
          {connections.length} saved connection(s)
        </span>
        <span>PostgreSQL Driver Ready</span>
      </footer>
    </div>
  );
}
