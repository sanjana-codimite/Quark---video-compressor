import { Minus, Square, X } from "lucide-react";
import { closeWindow, minimizeWindow, toggleMaximizeWindow } from "../lib/api";
import { describeVideo, fileName } from "../lib/format";
import { isRunning, useJobStore } from "../stores/jobStore";
import { useVideoStore } from "../stores/videoStore";
import { GlassPanel } from "./GlassPanel";

const WINDOW_BUTTONS = [
  { label: "Minimise", Icon: Minus, onClick: minimizeWindow },
  { label: "Maximise", Icon: Square, onClick: toggleMaximizeWindow },
  { label: "Close", Icon: X, onClick: closeWindow },
];

/**
 * Replaces the system title bar. The bar itself is what drags the window, so
 * everything on it that is not a button lets the mouse through.
 */
export function TitleBar() {
  const path = useVideoStore((state) => state.path);
  const info = useVideoStore((state) => state.info);
  const browse = useVideoStore((state) => state.browse);
  const isBusy = useJobStore((state) => isRunning(state.job));
  return (
    <GlassPanel
      data-tauri-drag-region
      className="relative flex h-14 shrink-0 items-center justify-between rounded-full pr-2.5 pl-6"
    >
      <div className="pointer-events-none flex items-center gap-2.5">
        <span aria-hidden="true" className="size-4 rounded-full border-[5px] border-accent" />
        <h1 className="font-semibold text-[18px]">Quark</h1>
      </div>

      {path && (
        <button
          type="button"
          disabled={isBusy}
          title="Choose another video"
          onClick={browse}
          className="absolute left-1/2 flex h-9 max-w-[55%] -translate-x-1/2 items-center gap-1.5 rounded-full bg-white/60 px-5 transition-colors duration-150 enabled:hover:bg-white"
        >
          <span className="truncate font-medium">{fileName(path)}</span>
          {info && (
            <span className="shrink-0 text-muted tabular-nums">· {describeVideo(info)}</span>
          )}
        </button>
      )}

      <div className="flex gap-1">
        {WINDOW_BUTTONS.map(({ label, Icon, onClick }) => (
          <button
            key={label}
            type="button"
            title={label}
            aria-label={label}
            onClick={onClick}
            className="grid size-9 place-items-center rounded-full transition-colors duration-150 hover:bg-white"
          >
            <Icon size={16} aria-hidden="true" />
          </button>
        ))}
      </div>
    </GlassPanel>
  );
}
