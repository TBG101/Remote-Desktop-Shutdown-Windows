import { useState } from "react";
import type { RdeskHost } from "./api/types";
import { DeviceScreen } from "./screens/DeviceScreen";
import { DownloadHistoryScreen } from "./screens/DownloadHistoryScreen";
import { HomeScreen } from "./screens/HomeScreen";

export function App() {
  const [selectedHost, setSelectedHost] = useState<RdeskHost | null>(null);
  const [showHistory, setShowHistory] = useState(false);

  return (
    <div className="relative h-full w-full bg-bg">
      <HomeScreen
        isVisible={!selectedHost && !showHistory}
        onSelectHost={(host) => {
          setShowHistory(false);
          setSelectedHost(host);
        }}
        onOpenHistory={() => setShowHistory(true)}
      />
      {showHistory && !selectedHost && (
        <DownloadHistoryScreen onBack={() => setShowHistory(false)} />
      )}
      {selectedHost && (
        <DeviceScreen
          key={`${selectedHost.name}-${selectedHost.address}`}
          host={selectedHost}
          onBack={() => setSelectedHost(null)}
        />
      )}
    </div>
  );
}
