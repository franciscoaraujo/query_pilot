import { useEffect, useState, type FormEvent } from "react";
import {
  CheckCircle2,
  KeyRound,
  Loader2,
  Plus,
  Trash2,
  X,
  XCircle,
} from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { aiApi } from "@/services/tauri";
import { useAiStore } from "@/stores/useAiStore";
import type { AiProviderKind, AiTestResult } from "@/types/ai";

const DEFAULT_ENDPOINTS: Record<AiProviderKind, string> = {
  ollama: "http://localhost:11434",
  openAi: "https://api.openai.com/v1",
  gemini: "https://generativelanguage.googleapis.com/v1beta",
  anthropic: "https://api.anthropic.com/v1",
};

const DEFAULT_MODELS: Record<AiProviderKind, string> = {
  ollama: "qwen2.5-coder:7b",
  openAi: "gpt-4o-mini",
  gemini: "gemini-2.5-flash",
  anthropic: "claude-sonnet-4-20250514",
};

export function AiSettingsModal() {
  const {
    providers,
    settingsOpen,
    closeSettings,
    fetchProviders,
    saveProvider,
    deleteProvider,
  } = useAiStore();

  const [name, setName] = useState("Local Ollama");
  const [kind, setKind] = useState<AiProviderKind>("ollama");
  const [endpoint, setEndpoint] = useState(DEFAULT_ENDPOINTS.ollama);
  const [model, setModel] = useState(DEFAULT_MODELS.ollama);
  const [apiKey, setApiKey] = useState("");
  const [isActive, setIsActive] = useState(true);

  const [saving, setSaving] = useState(false);
  const [testingId, setTestingId] = useState<string | null>(null);
  const [testResult, setTestResult] = useState<AiTestResult | null>(null);
  const [formError, setFormError] = useState<string | null>(null);

  useEffect(() => {
    if (settingsOpen) {
      void fetchProviders();
      setTestResult(null);
      setFormError(null);
    }
  }, [settingsOpen, fetchProviders]);

  if (!settingsOpen) return null;

  const handleKindChange = (nextKind: AiProviderKind) => {
    setKind(nextKind);
    setEndpoint(DEFAULT_ENDPOINTS[nextKind]);
    setModel(DEFAULT_MODELS[nextKind]);
    if (nextKind === "ollama") setName("Local Ollama");
    if (nextKind === "openAi") setName("OpenAI");
    if (nextKind === "gemini") setName("Google Gemini");
    if (nextKind === "anthropic") setName("Anthropic Claude");
  };

  const handleSave = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);
    setSaving(true);
    try {
      await saveProvider({
        name,
        kind,
        endpoint,
        model,
        apiKey: apiKey || undefined,
        isActive,
      });
      setApiKey("");
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleTest = async (providerId: string) => {
    setFormError(null);
    setTestResult(null);
    setTestingId(providerId);
    try {
      const res = await aiApi.testConnection(providerId);
      setTestResult(res);
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setTestingId(null);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4">
      <div className="w-full max-w-2xl rounded-xl border border-border-subtle bg-bg-secondary shadow-2xl max-h-[90vh] flex flex-col">
        <div className="flex items-center justify-between border-b border-border-subtle px-5 py-3.5">
          <div>
            <h2 className="text-sm font-semibold text-text-primary">
              AI Providers & Security
            </h2>
            <p className="text-xs text-text-muted">
              API keys are stored in your OS keyring, never in SQLite.
            </p>
          </div>
          <Button variant="ghost" size="sm" onClick={closeSettings}>
            <X className="h-4 w-4" />
          </Button>
        </div>

        <div className="flex-1 overflow-y-auto p-5 space-y-5">
          {/* Configured Providers List */}
          <div className="space-y-2">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-text-secondary">
              Configured Providers
            </h3>
            {providers.length === 0 ? (
              <p className="text-xs text-text-muted">
                No AI providers configured yet. Add one below.
              </p>
            ) : (
              <div className="space-y-2">
                {providers.map((p) => (
                  <div
                    key={p.id}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border-subtle bg-bg-primary/60 p-3 text-xs"
                  >
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="font-semibold text-text-primary">
                          {p.name}
                        </span>
                        <span className="rounded bg-bg-elevated px-1.5 py-0.5 text-[10px] uppercase text-text-muted">
                          {p.kind}
                        </span>
                        {p.isActive && (
                          <span className="rounded bg-success/15 px-1.5 py-0.5 text-[10px] font-semibold text-success">
                            ACTIVE
                          </span>
                        )}
                        {p.hasApiKey && (
                          <span
                            title="API Key stored in OS keyring"
                            className="inline-flex items-center gap-0.5 text-[10px] text-accent"
                          >
                            <KeyRound className="h-3 w-3" />
                            Key
                          </span>
                        )}
                      </div>
                      <div className="text-[11px] text-text-muted font-mono mt-0.5 truncate">
                        {p.model} · {p.endpoint}
                      </div>
                    </div>

                    <div className="flex items-center gap-1.5">
                      {!p.isActive && (
                        <Button
                          variant="secondary"
                          size="sm"
                          onClick={() =>
                            void saveProvider({
                              id: p.id,
                              name: p.name,
                              kind: p.kind,
                              endpoint: p.endpoint,
                              model: p.model,
                              isActive: true,
                            })
                          }
                        >
                          Set Active
                        </Button>
                      )}
                      <Button
                        variant="secondary"
                        size="sm"
                        disabled={testingId === p.id}
                        onClick={() => void handleTest(p.id)}
                      >
                        {testingId === p.id && (
                          <Loader2 className="h-3 w-3 animate-spin" />
                        )}
                        Test
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => void deleteProvider(p.id)}
                      >
                        <Trash2 className="h-3.5 w-3.5 text-danger" />
                      </Button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {testResult && (
            <div className="rounded-lg border border-success/30 bg-success/10 p-3 text-xs">
              <div className="flex items-center gap-2 font-medium text-success">
                <CheckCircle2 className="h-4 w-4" />
                <span>
                  {testResult.message} ({testResult.latencyMs} ms)
                </span>
              </div>
              {testResult.availableModels.length > 0 && (
                <p className="mt-1 font-mono text-[11px] text-text-secondary">
                  Models: {testResult.availableModels.slice(0, 8).join(", ")}
                </p>
              )}
            </div>
          )}

          {formError && (
            <div className="flex items-start gap-2 rounded-lg border border-danger/30 bg-danger/10 p-3 text-xs text-danger">
              <XCircle className="h-4 w-4 shrink-0 mt-0.5" />
              <span>{formError}</span>
            </div>
          )}

          {/* Add New Provider Form */}
          <form
            onSubmit={handleSave}
            className="space-y-3 border-t border-border-subtle pt-4"
          >
            <h3 className="text-xs font-semibold uppercase tracking-wider text-text-secondary">
              Add Provider
            </h3>

            <div className="grid grid-cols-2 gap-3">
              <div className="flex flex-col gap-1">
                <label className="text-xs font-medium text-text-secondary">
                  Provider Type
                </label>
                <select
                  value={kind}
                  onChange={(e) =>
                    handleKindChange(e.target.value as AiProviderKind)
                  }
                  className="h-9 rounded-md border border-border-subtle bg-bg-primary px-3 text-sm text-text-primary"
                >
                  <option value="ollama">Ollama (Local)</option>
                  <option value="openAi">OpenAI</option>
                  <option value="gemini">Google Gemini</option>
                  <option value="anthropic">Anthropic Claude</option>
                </select>
              </div>

              <Input
                label="Display Name"
                value={name}
                onChange={(e) => setName(e.target.value)}
                required
              />
            </div>

            <div className="grid grid-cols-2 gap-3">
              <Input
                label="Model"
                placeholder="e.g. gpt-4o-mini or llama3.1"
                value={model}
                onChange={(e) => setModel(e.target.value)}
                required
              />

              <Input
                label="Endpoint URL"
                value={endpoint}
                onChange={(e) => setEndpoint(e.target.value)}
                required
              />
            </div>

            {kind !== "ollama" && (
              <Input
                label="API Key (stored in OS keyring)"
                type="password"
                placeholder="sk-..."
                value={apiKey}
                onChange={(e) => setApiKey(e.target.value)}
              />
            )}

            <label className="flex items-center gap-2 text-xs text-text-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={isActive}
                onChange={(e) => setIsActive(e.target.checked)}
                className="accent-accent"
              />
              Set as active AI provider
            </label>

            <div className="flex justify-end pt-2">
              <Button variant="primary" type="submit" disabled={saving}>
                {saving ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Plus className="h-3.5 w-3.5" />
                )}
                Save Provider
              </Button>
            </div>
          </form>
        </div>
      </div>
    </div>
  );
}
