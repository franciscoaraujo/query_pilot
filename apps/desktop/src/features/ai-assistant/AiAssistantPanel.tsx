import { useEffect, useState } from "react";
import {
  Bug,
  Check,
  CheckCircle2,
  Gauge,
  GitMerge,
  Layers,
  Loader2,
  MessageSquareText,
  Settings,
  ShieldCheck,
  Sparkles,
  X,
  XCircle,
} from "lucide-react";
import { clsx } from "clsx";
import { Button } from "@/components/ui/Button";
import { useAiStore } from "@/stores/useAiStore";
import { useSqlEditorStore } from "@/stores/useSqlEditorStore";

type AiMode = "nl2sql" | "explain" | "debug" | "joins" | "canvas" | "perf";

export function AiAssistantPanel() {
  const {
    providers,
    running,
    aiError,
    nlProposal,
    explanationText,
    debugProposal,
    joinSuggestions,
    canvasProposal,
    performanceAdvice,
    openSettings,
    clearError,
    fetchProviders,
    generateFromNl,
    approveQueryProposal,
    discardQueryProposal,
    explainSql,
    debugSql,
    approveDebugProposal,
    suggestJoins,
    proposeCanvasChanges,
    approveCanvasProposal,
    discardCanvasProposal,
    analyzePerformance,
  } = useAiStore();

  const { tabs, activeTabId } = useSqlEditorStore();
  const activeSqlTab = tabs.find((t) => t.id === activeTabId) ?? tabs[0];

  const [mode, setMode] = useState<AiMode>("nl2sql");
  const [prompt, setPrompt] = useState("");
  const [sqlInput, setSqlInput] = useState("");
  const [errorInput, setErrorInput] = useState("");

  useEffect(() => {
    void fetchProviders();
  }, [fetchProviders]);

  const activeProvider = providers.find((p) => p.isActive);

  return (
    <div className="flex h-full flex-col overflow-hidden">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-border-subtle bg-bg-secondary/60 px-4 py-2.5">
        <div className="flex items-center gap-3">
          <Sparkles className="h-4 w-4 text-accent" />
          <span className="text-xs font-semibold text-text-primary">
            AI SQL Assistant
          </span>
          {activeProvider ? (
            <span className="rounded bg-bg-elevated px-2 py-0.5 text-[11px] font-mono text-text-secondary border border-border-subtle">
              {activeProvider.name} · {activeProvider.model}
            </span>
          ) : (
            <span className="text-xs text-warning">No active provider</span>
          )}
        </div>

        <div className="flex items-center gap-3">
          <span className="hidden md:inline-flex items-center gap-1 text-[11px] text-success">
            <ShieldCheck className="h-3.5 w-3.5" />
            Metadata-only (no table rows sent)
          </span>
          <Button variant="secondary" size="sm" onClick={openSettings}>
            <Settings className="h-3.5 w-3.5" />
            AI Settings
          </Button>
        </div>
      </div>

      {/* Mode Selector */}
      <div className="flex flex-wrap items-center gap-1 border-b border-border-subtle bg-bg-secondary/30 px-4 py-2">
        {(
          [
            { id: "nl2sql", label: "NL → SQL", icon: Sparkles },
            { id: "explain", label: "Explain SQL", icon: MessageSquareText },
            { id: "debug", label: "SQL Debugger", icon: Bug },
            { id: "joins", label: "Suggest JOINs", icon: GitMerge },
            { id: "canvas", label: "Canvas Assistant", icon: Layers },
            { id: "perf", label: "Performance Advisor", icon: Gauge },
          ] as const
        ).map(({ id, label, icon: Icon }) => (
          <button
            key={id}
            onClick={() => setMode(id)}
            className={clsx(
              "flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition-colors cursor-pointer",
              mode === id
                ? "bg-accent text-white"
                : "text-text-secondary hover:bg-bg-elevated hover:text-text-primary",
            )}
          >
            <Icon className="h-3.5 w-3.5" />
            {label}
          </button>
        ))}
      </div>

      {/* Error Banner */}
      {aiError && (
        <div className="flex items-center justify-between border-b border-danger/30 bg-danger/10 px-4 py-2 text-xs text-danger">
          <span>{aiError}</span>
          <button onClick={clearError} className="cursor-pointer">
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Main Content */}
      <div className="flex-1 overflow-y-auto p-5 space-y-5 max-w-4xl w-full mx-auto">
        {mode === "nl2sql" && (
          <div className="space-y-4">
            <div className="space-y-2">
              <label className="text-xs font-medium text-text-secondary">
                Describe the query you want in natural language:
              </label>
              <textarea
                rows={3}
                placeholder='e.g. "Liste os clientes que realizaram compras acima de R$ 1.000 nos últimos 30 dias."'
                value={prompt}
                onChange={(e) => setPrompt(e.target.value)}
                className="w-full rounded-lg border border-border-subtle bg-bg-secondary p-3 text-sm text-text-primary focus:border-accent focus:outline-none"
              />
              <Button
                variant="primary"
                disabled={running || !prompt.trim()}
                onClick={() => void generateFromNl(prompt)}
              >
                {running ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5" />
                )}
                Generate Structured Query Proposal
              </Button>
            </div>

            {nlProposal && (
              <div className="rounded-xl border border-accent/40 bg-bg-secondary p-4 space-y-3">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold text-text-primary">
                    Proposed Query (Requires Approval)
                  </span>
                  {nlProposal.validation.valid ? (
                    <span className="inline-flex items-center gap-1 text-xs text-success">
                      <CheckCircle2 className="h-3.5 w-3.5" />
                      Schema Validated
                    </span>
                  ) : (
                    <span className="inline-flex items-center gap-1 text-xs text-danger">
                      <XCircle className="h-3.5 w-3.5" />
                      {nlProposal.validation.errors[0]}
                    </span>
                  )}
                </div>

                <p className="text-xs text-text-secondary">
                  {nlProposal.explanation}
                </p>

                <pre className="overflow-x-auto rounded-lg border border-border-subtle bg-bg-primary p-3 font-mono text-xs text-text-primary">
                  {nlProposal.sql}
                </pre>

                <div className="flex items-center gap-2">
                  <Button variant="primary" size="sm" onClick={approveQueryProposal}>
                    <Check className="h-3.5 w-3.5" />
                    Approve & Open in Builder / Editor
                  </Button>
                  <Button variant="ghost" size="sm" onClick={discardQueryProposal}>
                    Discard
                  </Button>
                </div>
              </div>
            )}
          </div>
        )}

        {mode === "explain" && (
          <div className="space-y-4">
            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <label className="text-xs font-medium text-text-secondary">
                  SQL to explain:
                </label>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => setSqlInput(activeSqlTab.sql)}
                >
                  Use Active SQL Tab
                </Button>
              </div>
              <textarea
                rows={5}
                placeholder="Paste SQL query..."
                value={sqlInput}
                onChange={(e) => setSqlInput(e.target.value)}
                className="w-full rounded-lg border border-border-subtle bg-bg-secondary p-3 font-mono text-xs text-text-primary focus:border-accent focus:outline-none"
              />
              <Button
                variant="primary"
                disabled={running || !sqlInput.trim()}
                onClick={() => void explainSql(sqlInput)}
              >
                {running && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                Explain SQL
              </Button>
            </div>

            {explanationText && (
              <div className="rounded-xl border border-border-subtle bg-bg-secondary p-4 text-xs text-text-primary whitespace-pre-wrap leading-relaxed">
                {explanationText}
              </div>
            )}
          </div>
        )}

        {mode === "debug" && (
          <div className="space-y-4">
            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <label className="text-xs font-medium text-text-secondary">
                  Failing SQL & Error Message:
                </label>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => {
                    setSqlInput(activeSqlTab.sql);
                    setErrorInput(activeSqlTab.error ?? "");
                  }}
                >
                  Load from Active SQL Tab
                </Button>
              </div>
              <textarea
                rows={4}
                placeholder="Failing SQL..."
                value={sqlInput}
                onChange={(e) => setSqlInput(e.target.value)}
                className="w-full rounded-lg border border-border-subtle bg-bg-secondary p-3 font-mono text-xs text-text-primary"
              />
              <textarea
                rows={2}
                placeholder="Database error message..."
                value={errorInput}
                onChange={(e) => setErrorInput(e.target.value)}
                className="w-full rounded-lg border border-border-subtle bg-bg-secondary p-3 font-mono text-xs text-danger"
              />
              <Button
                variant="primary"
                disabled={running || !sqlInput.trim()}
                onClick={() => void debugSql(sqlInput, errorInput)}
              >
                {running && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                Diagnose & Suggest Fix
              </Button>
            </div>

            {debugProposal && (
              <div className="rounded-xl border border-accent/40 bg-bg-secondary p-4 space-y-3">
                <p className="text-xs text-text-primary">
                  {debugProposal.diagnosis}
                </p>
                {debugProposal.suggestedSql && (
                  <>
                    <pre className="overflow-x-auto rounded-lg border border-border-subtle bg-bg-primary p-3 font-mono text-xs text-text-primary">
                      {debugProposal.suggestedSql}
                    </pre>
                    <Button
                      variant="primary"
                      size="sm"
                      onClick={approveDebugProposal}
                    >
                      <Check className="h-3.5 w-3.5" />
                      Approve & Open Fix in Editor
                    </Button>
                  </>
                )}
              </div>
            )}
          </div>
        )}

        {mode === "joins" && (
          <div className="space-y-4">
            <Button
              variant="primary"
              disabled={running}
              onClick={() => void suggestJoins()}
            >
              {running ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <GitMerge className="h-3.5 w-3.5" />
              )}
              Analyze Schema & Suggest JOINs
            </Button>

            {joinSuggestions.length > 0 && (
              <div className="space-y-2">
                {joinSuggestions.map((s, idx) => (
                  <div
                    key={idx}
                    className="rounded-lg border border-border-subtle bg-bg-secondary p-3 text-xs space-y-1"
                  >
                    <div className="font-mono font-semibold text-accent">
                      {s.sourceSchema}.{s.sourceTable}.{s.sourceColumn} →{" "}
                      {s.targetSchema}.{s.targetTable}.{s.targetColumn}
                    </div>
                    <p className="text-text-secondary">{s.reason}</p>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {mode === "canvas" && (
          <div className="space-y-4">
            <div className="space-y-2">
              <label className="text-xs font-medium text-text-secondary">
                Instruct the AI Canvas Assistant:
              </label>
              <textarea
                rows={3}
                placeholder='e.g. "Adicione a tabela orders ao canvas e conecte com customers."'
                value={prompt}
                onChange={(e) => setPrompt(e.target.value)}
                className="w-full rounded-lg border border-border-subtle bg-bg-secondary p-3 text-sm text-text-primary focus:border-accent focus:outline-none"
              />
              <Button
                variant="primary"
                disabled={running || !prompt.trim()}
                onClick={() => void proposeCanvasChanges(prompt)}
              >
                {running && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                Propose Canvas Changes
              </Button>
            </div>

            {canvasProposal && (
              <div className="rounded-xl border border-accent/40 bg-bg-secondary p-4 space-y-3">
                <p className="text-xs text-text-primary font-medium">
                  {canvasProposal.explanation}
                </p>
                <ul className="space-y-1 font-mono text-xs text-text-secondary">
                  {canvasProposal.actions.map((act, i) => (
                    <li key={i}>• {JSON.stringify(act)}</li>
                  ))}
                </ul>
                <div className="flex items-center gap-2">
                  <Button
                    variant="primary"
                    size="sm"
                    onClick={() => void approveCanvasProposal()}
                  >
                    <Check className="h-3.5 w-3.5" />
                    Approve & Apply to Canvas
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={discardCanvasProposal}
                  >
                    Discard
                  </Button>
                </div>
              </div>
            )}
          </div>
        )}

        {mode === "perf" && (
          <div className="space-y-4">
            <div className="space-y-2">
              <div className="flex items-center justify-between">
                <label className="text-xs font-medium text-text-secondary">
                  SQL query to analyze with EXPLAIN:
                </label>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => setSqlInput(activeSqlTab.sql)}
                >
                  Use Active SQL Tab
                </Button>
              </div>
              <textarea
                rows={4}
                placeholder="SELECT * FROM orders WHERE ..."
                value={sqlInput}
                onChange={(e) => setSqlInput(e.target.value)}
                className="w-full rounded-lg border border-border-subtle bg-bg-secondary p-3 font-mono text-xs text-text-primary focus:border-accent focus:outline-none"
              />
              <Button
                variant="primary"
                disabled={running || !sqlInput.trim()}
                onClick={() => void analyzePerformance(sqlInput)}
              >
                {running ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Gauge className="h-3.5 w-3.5" />
                )}
                Run EXPLAIN & Analyze
              </Button>
            </div>

            {performanceAdvice && (
              <div className="rounded-xl border border-accent/40 bg-bg-secondary p-4 space-y-3 text-xs">
                <p className="font-medium text-text-primary">
                  {performanceAdvice.summary}
                </p>
                <ul className="list-disc pl-4 space-y-1 text-text-secondary">
                  {performanceAdvice.recommendations.map((rec, i) => (
                    <li key={i}>{rec}</li>
                  ))}
                </ul>
                <pre className="overflow-x-auto rounded-lg border border-border-subtle bg-bg-primary p-3 font-mono text-[11px] text-text-muted">
                  {performanceAdvice.explainPlan}
                </pre>
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
