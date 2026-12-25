import { useEffect, useState, type FormEvent } from "react";
import { CheckCircle2, Loader2, ShieldCheck, X, XCircle } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Input } from "@/components/ui/Input";
import { connectionApi } from "@/services/tauri";
import { useAppStore } from "@/stores/useAppStore";
import type {
  ConnectionTestResult,
  DbDialect,
  SslMode,
} from "@/types/connection";

const DEFAULT_PORTS: Record<DbDialect, number> = {
  postgres: 5432,
  mysql: 3306,
  sqlServer: 1433,
  oracle: 1521,
};

export function ConnectionModal() {
  const { modalOpen, editingConnection, closeModal, saveConnection } =
    useAppStore();

  const [dialect, setDialect] = useState<DbDialect>("postgres");
  const [name, setName] = useState("");
  const [host, setHost] = useState("localhost");
  const [port, setPort] = useState("5432");
  const [databaseName, setDatabaseName] = useState("postgres");
  const [username, setUsername] = useState("postgres");
  const [password, setPassword] = useState("");
  const [sslMode, setSslMode] = useState<SslMode>("prefer");
  const [readOnly, setReadOnly] = useState(true);

  const [testing, setTesting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [testResult, setTestResult] = useState<ConnectionTestResult | null>(
    null,
  );
  const [formError, setFormError] = useState<string | null>(null);

  useEffect(() => {
    if (!modalOpen) return;
    setTestResult(null);
    setFormError(null);

    if (editingConnection) {
      setDialect(editingConnection.dialect);
      setName(editingConnection.name);
      setHost(editingConnection.host);
      setPort(String(editingConnection.port));
      setDatabaseName(editingConnection.databaseName);
      setUsername(editingConnection.username);
      setPassword("");
      setSslMode(editingConnection.sslMode);
      setReadOnly(editingConnection.readOnly);
    } else {
      setDialect("postgres");
      setName("");
      setHost("localhost");
      setPort("5432");
      setDatabaseName("postgres");
      setUsername("postgres");
      setPassword("");
      setSslMode("prefer");
      setReadOnly(true);
    }
  }, [modalOpen, editingConnection]);

  if (!modalOpen) return null;

  const parsedPort = Number.parseInt(port, 10);

  const handleTest = async () => {
    setFormError(null);
    setTestResult(null);
    setTesting(true);
    try {
      const result = await connectionApi.test({
        connectionId: editingConnection?.id,
        dialect,
        host,
        port: Number.isNaN(parsedPort) ? DEFAULT_PORTS[dialect] : parsedPort,
        databaseName,
        username,
        password: password || undefined,
        sslMode,
      });
      setTestResult(result);
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setTesting(false);
    }
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setFormError(null);
    setSaving(true);
    try {
      await saveConnection({
        id: editingConnection?.id,
        name,
        dialect,
        host,
        port: Number.isNaN(parsedPort) ? DEFAULT_PORTS[dialect] : parsedPort,
        databaseName,
        username,
        password: password || undefined,
        sslMode,
        readOnly,
      });
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-xs p-4">
      <div className="w-full max-w-lg rounded-xl border border-border-subtle bg-bg-secondary shadow-2xl">
        <div className="flex items-center justify-between border-b border-border-subtle px-5 py-3.5">
          <div>
            <h2 className="text-sm font-semibold text-text-primary">
              {editingConnection ? "Edit PostgreSQL Connection" : "New PostgreSQL Connection"}
            </h2>
            <p className="text-xs text-text-muted">
              Credentials are stored securely in your OS keyring.
            </p>
          </div>
          <Button variant="ghost" size="sm" onClick={closeModal} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4 p-5">
          <div className="grid grid-cols-3 gap-3">
            <div className="flex flex-col gap-1">
              <label
                htmlFor="conn-dialect"
                className="text-xs font-medium text-text-secondary"
              >
                Database Engine
              </label>
              <select
                id="conn-dialect"
                value={dialect}
                onChange={(e) => {
                  const next = e.target.value as DbDialect;
                  setDialect(next);
                  if (!editingConnection) {
                    setPort(String(DEFAULT_PORTS[next]));
                  }
                }}
                className="h-9 rounded-md border border-border-subtle bg-bg-primary px-2.5 text-sm text-text-primary focus:border-accent focus:outline-none"
              >
                <option value="postgres">PostgreSQL</option>
                <option value="mysql">MySQL</option>
                <option value="sqlServer">SQL Server</option>
                <option value="oracle">Oracle (OCI)</option>
              </select>
            </div>
            <div className="col-span-2">
              <Input
                id="conn-name"
                label="Connection Name"
                placeholder="e.g. Local Analytics"
                value={name}
                onChange={(e) => setName(e.target.value)}
                required
              />
            </div>
          </div>

          <div className="grid grid-cols-3 gap-3">
            <div className="col-span-2">
              <Input
                id="conn-host"
                label="Host"
                placeholder="localhost"
                value={host}
                onChange={(e) => setHost(e.target.value)}
                required
              />
            </div>
            <Input
              id="conn-port"
              label="Port"
              type="number"
              min={1}
              max={65535}
              value={port}
              onChange={(e) => setPort(e.target.value)}
              required
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <Input
              id="conn-db"
              label="Database"
              placeholder="postgres"
              value={databaseName}
              onChange={(e) => setDatabaseName(e.target.value)}
              required
            />
            <Input
              id="conn-user"
              label="Username"
              placeholder="postgres"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              required
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <Input
              id="conn-password"
              label={
                editingConnection?.hasStoredPassword
                  ? "Password (leave blank to keep)"
                  : "Password"
              }
              type="password"
              placeholder={
                editingConnection?.hasStoredPassword ? "••••••••" : "Enter password"
              }
              value={password}
              onChange={(e) => setPassword(e.target.value)}
            />

            <div className="flex flex-col gap-1">
              <label
                htmlFor="conn-ssl"
                className="text-xs font-medium text-text-secondary"
              >
                SSL Mode
              </label>
              <select
                id="conn-ssl"
                value={sslMode}
                onChange={(e) => setSslMode(e.target.value as SslMode)}
                className="h-9 rounded-md border border-border-subtle bg-bg-primary px-3 text-sm text-text-primary focus:border-accent focus:outline-none"
              >
                <option value="disable">Disable</option>
                <option value="prefer">Prefer</option>
                <option value="require">Require</option>
              </select>
            </div>
          </div>

          <label className="flex items-start gap-2.5 rounded-lg border border-border-subtle bg-bg-primary/60 p-3 cursor-pointer">
            <input
              type="checkbox"
              checked={readOnly}
              onChange={(e) => setReadOnly(e.target.checked)}
              className="mt-0.5 accent-accent"
            />
            <div className="text-xs">
              <div className="flex items-center gap-1.5 font-medium text-text-primary">
                <ShieldCheck className="h-3.5 w-3.5 text-success" />
                Enforce Read-Only Session (Recommended)
              </div>
              <p className="text-text-muted mt-0.5">
                Sets <code className="font-mono">default_transaction_read_only = on</code> on PostgreSQL sessions.
              </p>
            </div>
          </label>

          {testResult && (
            <div className="rounded-lg border border-success/30 bg-success/10 p-3 text-xs text-text-primary">
              <div className="flex items-center gap-2 font-medium text-success">
                <CheckCircle2 className="h-4 w-4 shrink-0" />
                <span>
                  {testResult.message} ({testResult.latencyMs} ms)
                </span>
              </div>
              {testResult.serverVersion && (
                <p className="mt-1 font-mono text-[11px] text-text-secondary break-all">
                  {testResult.serverVersion}
                </p>
              )}
            </div>
          )}

          {formError && (
            <div className="flex items-start gap-2 rounded-lg border border-danger/30 bg-danger/10 p-3 text-xs text-danger">
              <XCircle className="h-4 w-4 shrink-0 mt-0.5" />
              <span className="break-words">{formError}</span>
            </div>
          )}

          <div className="flex items-center justify-between border-t border-border-subtle pt-4">
            <Button
              variant="secondary"
              onClick={handleTest}
              disabled={testing || saving}
            >
              {testing && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              Test Connection
            </Button>

            <div className="flex items-center gap-2">
              <Button variant="ghost" onClick={closeModal} disabled={saving}>
                Cancel
              </Button>
              <Button variant="primary" type="submit" disabled={saving || testing}>
                {saving && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                {editingConnection ? "Save Changes" : "Save Connection"}
              </Button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}
