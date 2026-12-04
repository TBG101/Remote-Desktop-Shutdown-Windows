import {
  Play,
  SkipBack,
  SkipForward,
  Square,
  Volume1,
  Volume2,
  VolumeX,
} from "lucide-react";
import { MediaAction, VolumeAction } from "../../api/types";

interface MediaControlBarProps {
  onMedia: (action: MediaAction) => void;
  onVolume: (action: VolumeAction) => void;
}

const GROUP_BTN_CLASS =
  "inline-flex h-full flex-1 cursor-pointer items-center justify-center text-text-primary transition duration-120 hover:bg-white/5 active:scale-[0.97]";

export function MediaControlBar({ onMedia, onVolume }: MediaControlBarProps) {
  return (
    <div className="flex gap-2.5">
      <div className="flex h-[52px] flex-4 overflow-hidden rounded-2xl border border-border-subtle bg-surface">
        <button
          type="button"
          className={GROUP_BTN_CLASS}
          title="Previous"
          aria-label="Previous"
          onClick={() => onMedia(MediaAction.Previous)}
        >
          <SkipBack size={21} />
        </button>
        <button
          type="button"
          className={GROUP_BTN_CLASS}
          title="Play"
          aria-label="Play"
          onClick={() => onMedia(MediaAction.Play)}
        >
          <Play size={21} />
        </button>
        <button
          type="button"
          className={GROUP_BTN_CLASS}
          title="Stop"
          aria-label="Stop"
          onClick={() => onMedia(MediaAction.Stop)}
        >
          <Square size={19} />
        </button>
        <button
          type="button"
          className={GROUP_BTN_CLASS}
          title="Next"
          aria-label="Next"
          onClick={() => onMedia(MediaAction.Next)}
        >
          <SkipForward size={21} />
        </button>
      </div>

      <div className="flex h-[52px] flex-3 overflow-hidden rounded-2xl border border-border-subtle bg-surface">
        <button
          type="button"
          className={GROUP_BTN_CLASS}
          title="Mute"
          aria-label="Mute"
          onClick={() => onVolume(VolumeAction.Mute)}
        >
          <VolumeX size={21} />
        </button>
        <button
          type="button"
          className={GROUP_BTN_CLASS}
          title="Volume down"
          aria-label="Volume down"
          onClick={() => onVolume(VolumeAction.Down)}
        >
          <Volume1 size={21} />
        </button>
        <button
          type="button"
          className={GROUP_BTN_CLASS}
          title="Volume up"
          aria-label="Volume up"
          onClick={() => onVolume(VolumeAction.Up)}
        >
          <Volume2 size={21} />
        </button>
      </div>
    </div>
  );
}
