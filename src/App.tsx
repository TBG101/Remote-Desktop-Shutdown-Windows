import { useState } from "react";
import type { TwinLinkHost } from "./api/types";
import { SettingsProvider } from "./context/SettingsContext";
import { UpdateProvider } from "./context/UpdateContext";
import { DeviceScreen } from "./screens/DeviceScreen";
import { DownloadHistoryScreen } from "./screens/DownloadHistoryScreen";
import { HomeScreen } from "./screens/HomeScreen";
import { LogsScreen } from "./screens/LogsScreen";
import { SettingsScreen } from "./screens/SettingsScreen";

type OverlayScreen = "history" | "settings" | "logs" | null;

export function App() {
  const [selectedHost, setSelectedHost] = useState<TwinLinkHost | null>(null);
  const [activeOverlay, setActiveOverlay] = useState<OverlayScreen>(null);

  return (
    <SettingsProvider>
      <UpdateProvider>
        <div className="relative h-full w-full bg-bg">
        <HomeScreen
          isVisible={!selectedHost && activeOverlay === null}
          onSelectHost={(host) => {
            setActiveOverlay(null);
            setSelectedHost(host);
          }}
          onOpenHistory={() => setActiveOverlay("history")}
          onOpenSettings={() => setActiveOverlay("settings")}
        />
        {activeOverlay === "history" && !selectedHost && (
          <DownloadHistoryScreen onBack={() => setActiveOverlay(null)} />
        )}
        {activeOverlay === "settings" && !selectedHost && (
          <SettingsScreen
            onBack={() => setActiveOverlay(null)}
            onOpenLogs={() => setActiveOverlay("logs")}
          />
        )}
        {activeOverlay === "logs" && !selectedHost && (
          <LogsScreen onBack={() => setActiveOverlay("settings")} />
        )}
        {selectedHost && (
          <DeviceScreen
            key={`${selectedHost.name}-${selectedHost.address}`}
            host={selectedHost}
            onBack={() => setSelectedHost(null)}
          />
        )}
        </div>
      </UpdateProvider>
    </SettingsProvider>
  );
}
