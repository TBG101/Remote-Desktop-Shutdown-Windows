import { useState } from "react";
import type { RdeskHost } from "./api/types";
import { DeviceScreen } from "./screens/DeviceScreen";
import { HomeScreen } from "./screens/HomeScreen";

export function App() {
  const [selectedHost, setSelectedHost] = useState<RdeskHost | null>(null);

  return (
    <div className="relative h-full w-full bg-bg">
      {selectedHost ? (
        <DeviceScreen
          key={`${selectedHost.name}-${selectedHost.address}`}
          host={selectedHost}
          onBack={() => setSelectedHost(null)}
        />
      ) : (
        <HomeScreen onSelectHost={setSelectedHost} />
      )}
    </div>
  );
}
