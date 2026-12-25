import { useEffect } from "react";
import { AppShell } from "@/components/layout/AppShell";
import { AiSettingsModal } from "@/features/ai-assistant/AiSettingsModal";
import { ConnectionModal } from "@/features/database-explorer/ConnectionModal";
import { connectionApi } from "@/services/tauri";
import { useAppStore } from "@/stores/useAppStore";

export function App() {
  const fetchConnections = useAppStore((s) => s.fetchConnections);

  useEffect(() => {
    void fetchConnections();

    let unlisten: (() => void) | undefined;
    void connectionApi
      .onStatusChanged(() => {
        void fetchConnections();
      })
      .then((fn) => {
        unlisten = fn;
      });

    return () => {
      if (unlisten) unlisten();
    };
  }, [fetchConnections]);

  return (
    <>
      <AppShell />
      <ConnectionModal />
      <AiSettingsModal />
    </>
  );
}

export default App;
