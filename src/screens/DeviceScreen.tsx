import { useCallback, useEffect, useRef, useState } from "react";
import { Power, RotateCcw } from "lucide-react";
import {
  cancelTransfer,
  connectHost,
  disconnectHost,
  onTransferProgress,
  pickFiles,
  sendFiles,
  sendKeyEvent,
  sendKeyText,
  sendMedia,
  sendMouseClick,
  sendMouseMove,
  sendMouseScroll,
  sendMouseZoom,
  sendReboot,
  sendShutdown,
  sendVolume,
} from "../api/tauri";
import {
  ClickAction,
  KeyModifier,
  MouseButton,
  RemoteKey,
  type MediaAction,
  type TwinLinkHost,
  type TransferProgress,
  type VolumeAction,
} from "../api/types";
import { ConfirmDialog } from "../components/device/ConfirmDialog";
import { DeviceHeader } from "../components/device/DeviceHeader";
import { KeyboardAccessoryBar } from "../components/device/KeyboardAccessoryBar";
import { MediaControlBar } from "../components/device/MediaControlBar";
import { MouseActionsBar } from "../components/device/MouseActionsBar";
import { ScrollStrip } from "../components/device/ScrollStrip";
import { Touchpad } from "../components/device/Touchpad";
import type { SwipeDirection } from "../components/device/touchpadGestures";
import { TransferProgressDialog } from "../components/device/TransferProgressDialog";
import { UploadOnlyPanel } from "../components/device/UploadOnlyPanel";
import { useSettings } from "../context/SettingsContext";
import { logger } from "../utils/logger";

const SENTINEL = "\u200B";

interface DeviceScreenProps {
  host: TwinLinkHost;
  onBack: () => void;
}

export function DeviceScreen({ host, onBack }: DeviceScreenProps) {
  const { settings } = useSettings();
  const isMobileHost = host.deviceType === "android" || host.deviceType === "ios";
  const [keyboardOpen, setKeyboardOpen] = useState(false);
  const [activeModifiers, setActiveModifiers] = useState<Set<KeyModifier>>(
    () => new Set()
  );
  const [confirmKind, setConfirmKind] = useState<"shutdown" | "reboot" | null>(
    null
  );
  const [transferProgress, setTransferProgress] =
    useState<TransferProgress | null>(null);

  const keyboardInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (!isMobileHost) {
      connectHost(host.address, host.port, host.fingerprint).catch((err) => {
        logger.error("device", `Failed to connect host ${host.address}:${host.port}`, err);
      });
    }

    let unlisten: (() => void) | undefined;
    onTransferProgress((progress) => {
      setTransferProgress(progress);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      unlisten?.();
      if (!isMobileHost) {
        disconnectHost().catch((err) => {
          logger.warn("device", "Failed to disconnect host", err);
        });
      }
    };
  }, [host.address, host.port, host.fingerprint, isMobileHost]);

  const resetSentinel = useCallback(() => {
    const input = keyboardInputRef.current;
    if (!input) return;
    input.value = SENTINEL;
    input.setSelectionRange(1, 1);
  }, []);

  const toggleKeyboard = useCallback(() => {
    setKeyboardOpen((prev) => {
      const next = !prev;
      if (!next) {
        setActiveModifiers(new Set());
        keyboardInputRef.current?.blur();
      } else {
        requestAnimationFrame(() => {
          resetSentinel();
          keyboardInputRef.current?.focus();
        });
      }
      return next;
    });
  }, [resetSentinel]);

  const toggleModifier = useCallback((modifier: KeyModifier) => {
    setActiveModifiers((prev) => {
      const next = new Set(prev);
      if (next.has(modifier)) {
        next.delete(modifier);
      } else {
        next.add(modifier);
      }
      return next;
    });
  }, []);

  const handleSpecialKey = useCallback(
    (key: RemoteKey) => {
      const modifiers = Array.from(activeModifiers);
      sendKeyEvent(key, { modifiers }).catch((err) =>
        logger.error("device", "Key event failed", err)
      );
      if (modifiers.length > 0) {
        setActiveModifiers(new Set());
      }
    },
    [activeModifiers]
  );

  const handleKeyboardChange = useCallback(
    (value: string) => {
      if (value.length === 0) {
        handleSpecialKey(RemoteKey.Backspace);
        resetSentinel();
        return;
      }

      const typed = value.startsWith(SENTINEL)
        ? value.slice(1)
        : value.replaceAll(SENTINEL, "");

      if (!typed) {
        resetSentinel();
        return;
      }

      const runes = Array.from(typed);
      if (activeModifiers.size > 0 && runes.length === 1) {
        const modifiers = Array.from(activeModifiers);
        sendKeyEvent(RemoteKey.Char, {
          char: typed,
          modifiers,
        }).catch((err) => logger.error("device", "Modified key failed", err));
        setActiveModifiers(new Set());
      } else {
        const parts = typed.split("\n");
        parts.forEach((part, idx) => {
          if (part.length > 0) {
            sendKeyText(part).catch((err) =>
              logger.error("device", "Key text failed", err)
            );
          }
          if (idx < parts.length - 1) {
            sendKeyEvent(RemoteKey.Return).catch((err) =>
              logger.error("device", "Return key failed", err)
            );
          }
        });
      }

      resetSentinel();
    },
    [activeModifiers, handleSpecialKey, resetSentinel]
  );

  const handleSendFiles = useCallback(async () => {
    try {
      const paths = await pickFiles();
      if (paths.length === 0) return;
      await sendFiles(host, paths);
    } catch (err) {
      logger.error("transfer", "File transfer failed", err);
      const message = err instanceof Error ? err.message : String(err);
      setTransferProgress({
        status: "error",
        totalFiles: 0,
        completedFiles: 0,
        currentFileName: "",
        bytesSent: 0,
        totalBytes: 0,
        errorMessage: message,
      });
    }
  }, [host]);

  const handleThreeFingerSwipe = useCallback(
    (direction: SwipeDirection) => {
      if (direction === "up") {
        if (host.os === "macos") {
          sendKeyEvent(RemoteKey.Up, { modifiers: [KeyModifier.Ctrl] }).catch(
            (err) => logger.error("device", "Swipe up failed", err)
          );
        } else if (host.os === "linux") {
          sendKeyEvent(RemoteKey.Meta).catch((err) =>
            logger.error("device", "Swipe up failed", err)
          );
        } else {
          sendKeyEvent(RemoteKey.Tab, { modifiers: [KeyModifier.Meta] }).catch(
            (err) => logger.error("device", "Swipe up failed", err)
          );
        }
        return;
      }

      if (direction === "down") {
        if (host.os === "macos") {
          sendKeyEvent(RemoteKey.F11).catch((err) =>
            logger.error("device", "Swipe down failed", err)
          );
        } else {
          sendKeyEvent(RemoteKey.Char, {
            char: "d",
            modifiers: [KeyModifier.Meta],
          }).catch((err) => logger.error("device", "Swipe down failed", err));
        }
        return;
      }

      const key = direction === "left" ? RemoteKey.Left : RemoteKey.Right;
      const modifiers =
        host.os === "macos"
          ? [KeyModifier.Ctrl]
          : host.os === "linux"
            ? [KeyModifier.Ctrl, KeyModifier.Alt]
            : [KeyModifier.Ctrl, KeyModifier.Meta];

      sendKeyEvent(key, { modifiers }).catch((err) =>
        logger.error("device", "Swipe horizontal failed", err)
      );
    },
    [host.os]
  );

  return (
    <div className="animate-screen-in absolute inset-0 flex flex-col bg-bg px-3 pt-[calc(8px+env(safe-area-inset-top,0px))] pb-[calc(12px+env(safe-area-inset-bottom,0px))]">
      <div className="mx-auto flex min-h-0 w-full max-w-4xl flex-1 flex-col gap-2.5">
      <DeviceHeader
        address={host.address}
        keyboardOpen={keyboardOpen}
        canSendFiles={host.transferPort != null}
        mobileHost={isMobileHost}
        onBack={onBack}
        onToggleKeyboard={toggleKeyboard}
        onSendFiles={handleSendFiles}
        onReboot={() => {
          if (settings.confirmPowerActions) {
            setConfirmKind("reboot");
          } else {
            sendReboot().catch((err) =>
              logger.error("device", "Reboot failed", err)
            );
          }
        }}
        onShutdown={() => {
          if (settings.confirmPowerActions) {
            setConfirmKind("shutdown");
          } else {
            sendShutdown().catch((err) =>
              logger.error("device", "Shutdown failed", err)
            );
          }
        }}
      />

      {isMobileHost ? (
        <UploadOnlyPanel
          hostName={host.name || host.address}
          canSendFiles={host.transferPort != null}
          onSendFiles={handleSendFiles}
        />
      ) : (
        <>
          <MediaControlBar
            onMedia={(action: MediaAction) =>
              sendMedia(action).catch((err) =>
                logger.error("device", "Media control failed", err)
              )
            }
            onVolume={(action: VolumeAction) =>
              sendVolume(action).catch((err) =>
                logger.error("device", "Volume control failed", err)
              )
            }
          />

          <div className="flex min-h-0 flex-1 gap-2.5">
            <Touchpad
              onMove={(dx, dy) =>
                sendMouseMove(dx, dy).catch((err) =>
                  logger.errorThrottled("mouse-move", "device", "Mouse move failed", err)
                )
              }
              onLeftClick={() =>
                sendMouseClick(MouseButton.Left, ClickAction.Click).catch(
                  (err) => logger.error("device", "Left click failed", err)
                )
              }
              onRightClick={() =>
                sendMouseClick(MouseButton.Right, ClickAction.Click).catch(
                  (err) => logger.error("device", "Right click failed", err)
                )
              }
              onMiddleClick={() =>
                sendMouseClick(MouseButton.Middle, ClickAction.Click).catch(
                  (err) => logger.error("device", "Middle click failed", err)
                )
              }
              onLeftDown={() =>
                sendMouseClick(MouseButton.Left, ClickAction.Press).catch(
                  (err) => logger.error("device", "Left press failed", err)
                )
              }
              onLeftUp={() =>
                sendMouseClick(MouseButton.Left, ClickAction.Release).catch(
                  (err) => logger.error("device", "Left release failed", err)
                )
              }
              onScroll={(amount, axis) =>
                sendMouseScroll(amount, axis).catch((err) =>
                  logger.errorThrottled("mouse-scroll", "device", "Mouse scroll failed", err)
                )
              }
              onZoom={(delta) =>
                sendMouseZoom(delta).catch((err) =>
                  logger.errorThrottled("mouse-zoom", "device", "Mouse zoom failed", err)
                )
              }
              onThreeFingerSwipe={handleThreeFingerSwipe}
            />
            {settings.showScrollStrip && (
              <ScrollStrip
                onScroll={(amount, axis) =>
                  sendMouseScroll(amount, axis).catch((err) =>
                    logger.errorThrottled("mouse-scroll", "device", "Scroll strip failed", err)
                  )
                }
              />
            )}
          </div>

          {keyboardOpen ? (
            <>
              <input
                ref={keyboardInputRef}
                className="fixed bottom-0 -left-[9999px] h-px w-px border-none p-0 opacity-0"
                type="text"
                defaultValue={SENTINEL}
                autoCorrect="off"
                autoCapitalize="none"
                spellCheck={false}
                enterKeyHint="send"
                onChange={(e) => handleKeyboardChange(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    handleSpecialKey(RemoteKey.Return);
                    resetSentinel();
                  } else if (e.key === "Escape") {
                    e.preventDefault();
                    handleSpecialKey(RemoteKey.Escape);
                  }
                }}
              />
              <KeyboardAccessoryBar
                activeModifiers={activeModifiers}
                onToggleModifier={toggleModifier}
                onKey={handleSpecialKey}
                onClose={toggleKeyboard}
              />
            </>
          ) : (
            <MouseActionsBar
              onLeftDown={() =>
                sendMouseClick(MouseButton.Left, ClickAction.Press).catch(
                  () => {}
                )
              }
              onLeftUp={() =>
                sendMouseClick(MouseButton.Left, ClickAction.Release).catch(
                  () => {}
                )
              }
              onMiddle={() =>
                sendMouseClick(MouseButton.Middle, ClickAction.Click).catch(
                  () => {}
                )
              }
              onRight={() =>
                sendMouseClick(MouseButton.Right, ClickAction.Click).catch(
                  () => {}
                )
              }
            />
          )}

          <ConfirmDialog
            open={confirmKind === "shutdown"}
            icon={<Power size={26} />}
            title="Shut down PC?"
            description={`${host.address} will be turned off.`}
            confirmLabel="Shut down"
            tone="danger"
            onCancel={() => setConfirmKind(null)}
            onConfirm={() => {
              setConfirmKind(null);
              sendShutdown().catch((err) =>
                logger.error("device", "Shutdown failed", err)
              );
            }}
          />

          <ConfirmDialog
            open={confirmKind === "reboot"}
            icon={<RotateCcw size={26} />}
            title="Reboot PC?"
            description={`${host.address} will be restarted.`}
            confirmLabel="Reboot"
            tone="warning"
            onCancel={() => setConfirmKind(null)}
            onConfirm={() => {
              setConfirmKind(null);
              sendReboot().catch((err) =>
                logger.error("device", "Reboot failed", err)
              );
            }}
          />
        </>
      )}

      <TransferProgressDialog
        progress={transferProgress}
        onCancel={() => {
          cancelTransfer().catch(() => {});
        }}
        onClose={() => setTransferProgress(null)}
      />
      </div>
    </div>
  );
}
