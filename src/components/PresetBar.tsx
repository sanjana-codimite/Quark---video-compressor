import type { Purpose } from "../lib/types";
import { isRunning, useJobStore } from "../stores/jobStore";
import { type Edits, type Format, useVideoStore } from "../stores/videoStore";
import type { Choice } from "./Card";
import { useQuality } from "./EncodeOptions";
import { GlassPanel } from "./GlassPanel";
import { Segmented } from "./Segmented";

const TRIM_MODES: Choice<Edits["trimMode"]>[] = [
  { value: "exact", label: "Exact" },
  { value: "quick", label: "Quick" },
];

const FORMATS: Choice<Format>[] = [
  { value: "mp4", label: "MP4" },
  { value: "mkv", label: "MKV" },
  { value: "webm", label: "WebM" },
  { value: "gif", label: "GIF" },
  { value: "audio", label: "Audio" },
];

/** The bar at the bottom, with the most important choice of each screen. */
export function PresetBar({ purpose }: { purpose: Purpose }) {
  const quality = useQuality();
  const info = useVideoStore((state) => state.info);
  const trimMode = useVideoStore((state) => state.trimMode);
  const format = useVideoStore((state) => state.format);
  const change = useVideoStore((state) => state.change);
  const isBusy = useJobStore((state) => isRunning(state.job));
  const isLocked = !info || isBusy;
  const isSilent = info?.audio.length === 0;
  return (
    <GlassPanel className="mx-auto shrink-0 rounded-full p-2">
      {purpose === "compress" && <Segmented {...quality} disabled={isLocked} />}
      {purpose === "trim" && (
        <Segmented
          label="Kind of trim"
          value={trimMode}
          choices={TRIM_MODES}
          onChange={(next) => change({ trimMode: next })}
          disabled={isLocked}
        />
      )}
      {purpose === "convert" && (
        <Segmented
          label="Convert to"
          value={format}
          choices={FORMATS.map((choice) => ({
            ...choice,
            disabled: choice.value === "audio" && isSilent,
          }))}
          onChange={(next) => change({ format: next })}
          disabled={isLocked}
        />
      )}
    </GlassPanel>
  );
}
