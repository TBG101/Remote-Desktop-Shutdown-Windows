import { useState } from "react";
import type { RdeskHost } from "./api/types";
import { DeviceScreen } from "./screens/DeviceScreen";
import { HomeScreen } from "./screens/HomeScreen";

export function App() {
  const [selectedHost, setSelectedHost] = useState<RdeskHost | null>(null);

  return (
    <div className="relative h-full w-full bg-bg">
      <HomeScreen
        isVisible={!selectedHost}
        onSelectHost={setSelectedHost}
      />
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
