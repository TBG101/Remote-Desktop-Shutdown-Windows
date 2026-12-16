import { useCallback, useEffect, useState } from "react";
import {
  getDeviceFingerprint,
  getHosts,
  onHostsUpdated,
  startDiscovery,
} from "../api/tauri";
import type { TwinLinkHost } from "../api/types";
import { DeviceCard } from "../components/home/DeviceCard";
import { DiscoveryError } from "../components/home/DiscoveryError";
import { HomeHeader } from "../components/home/HomeHeader";
import { SearchingState } from "../components/home/SearchingState";
import { UpdateBanner } from "../components/home/UpdateBanner";
import { logger } from "../utils/logger";

interface HomeScreenProps {
  isVisible: boolean;
  onSelectHost: (host: TwinLinkHost) => void;
  onOpenHistory: () => void;
  onOpenSettings: () => void;
}

export function HomeScreen({
  isVisible,
  onSelectHost,
  onOpenHistory,
  onOpenSettings,
}: HomeScreenProps) {
  const [hosts, setHosts] = useState<TwinLinkHost[]>([]);
  const [hasError, setHasError] = useState(false);
  const [isRescanning, setIsRescanning] = useState(false);
  const [ownFingerprint, setOwnFingerprint] = useState<string | null>(null);

  const runDiscovery = useCallback(async () => {
    setHasError(false);
    try {
      await startDiscovery();
      const initial = await getHosts();
      setHosts(initial);
    } catch (err) {
      logger.warn("discovery", "Failed to start LAN discovery", err);
      setHasError(true);
    }
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    onHostsUpdated((nextHosts) => {
      setHosts(nextHosts);
      setHasError(false);
    }).then((fn) => {
      unlisten = fn;
    });

    runDiscovery();
    getDeviceFingerprint()
      .then((fp) => {
        if (fp) setOwnFingerprint(fp);
      })
      .catch((err) => {
        logger.warn("home", "Failed to load device fingerprint", err);
      });

    return () => {
      unlisten?.();
    };
  }, [runDiscovery]);

  const handleRescan = useCallback(async () => {
    setIsRescanning(true);
    await runDiscovery();
    window.setTimeout(() => setIsRescanning(false), 800);
  }, [runDiscovery]);

  return (
    <div
      className={`animate-screen-in absolute inset-0 flex-col overflow-x-hidden overflow-y-auto bg-bg pt-[env(safe-area-inset-top,0px)] pb-[env(safe-area-inset-bottom,0px)] ${
        isVisible ? "flex" : "hidden"
      }`}
    >
      <div className="mx-auto flex w-full max-w-3xl flex-1 flex-col">
        <HomeHeader
          count={hosts.length}
          hasError={hasError}
          isRescanning={isRescanning}
          fingerprint={ownFingerprint}
          onRescan={handleRescan}
          onOpenHistory={onOpenHistory}
          onOpenSettings={onOpenSettings}
        />
        <UpdateBanner />
        <main className="flex flex-1 flex-col">
          {hasError ? (
            <DiscoveryError onRetry={handleRescan} />
          ) : hosts.length === 0 ? (
            <SearchingState />
          ) : (
            <div className="grid grid-cols-1 gap-3 px-4 pt-2 pb-6 sm:grid-cols-2">
              {hosts.map((host, index) => (
                <DeviceCard
                  key={`${host.name}-${host.address}`}
                  host={host}
                  index={index}
                  onSelect={onSelectHost}
                />
              ))}
            </div>
          )}
        </main>
      </div>
    </div>
  );
}
