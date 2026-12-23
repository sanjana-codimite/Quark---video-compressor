import type { Codec, MediaInfo, QualityPreset, Speed } from "../lib/types";
import { useVideoStore } from "../stores/videoStore";
import { Card, type Choice, Row, Select } from "./Card";

export const CODECS: Choice<Codec>[] = [
  { value: "h264", label: "Plays everywhere" },
  { value: "h265", label: "Smaller file" },
  { value: "av1", label: "Smallest file" },
];

export const QUALITIES: Choice<QualityPreset>[] = [
  { value: "high", label: "High quality" },
  { value: "balanced", label: "Balanced" },
  { value: "smallest", label: "Smallest" },
];

export const SPEEDS: Choice<Speed>[] = [
  { value: "faster", label: "Faster" },
  { value: "normal", label: "Normal" },
  { value: "best", label: "Best compression" },
];

export const CODEC_NOTES: Record<Codec, string> = {
  h264: "Largest files. Best for sharing with anyone.",
  h265: "Good default. Some older devices and Windows PCs need an extra codec to play it.",
  av1: "Best for newer devices. Not available with a target size.",
};

const SPEED_NOTES: Record<Speed, string> = {
  faster: "Done sooner, but the file is a little bigger.",
  normal: "A good balance between time and size.",
  best: "Smaller files, but it can take several times longer.",
};

// The same steps as in src-tauri/core/src/domain/job.rs.
const RESIZE_STEPS = [2160, 1440, 1080, 720, 480];
const FPS_STEPS = [60, 30, 24];

/** Rust ignores smaller differences, such as an average of 30.02 against 30. */
const FPS_MARGIN = 0.1;

type Quality = QualityPreset | "targetSize";

const QUALITIES_AND_TARGET: Choice<Quality>[] = [
  ...QUALITIES,
  { value: "targetSize", label: "Target size" },
];

/** Everything that a control for the quality needs. */
export function useQuality() {
  const mode = useVideoStore((state) => state.mode);
  const preset = useVideoStore((state) => state.preset);
  const change = useVideoStore((state) => state.change);
  const value: Quality = mode === "targetSize" ? mode : preset;
  return {
    label: "Quality",
    value,
    choices: QUALITIES_AND_TARGET,
    onChange: (next: Quality) =>
      change(next === "targetSize" ? { mode: next } : { mode: "quality", preset: next }),
  };
}

export function CodecSelect({ className }: { className?: string }) {
  const codec = useVideoStore((state) => state.codec);
  const change = useVideoStore((state) => state.change);
  return (
    <Select
      label="File type"
      value={codec}
      choices={CODECS}
      onChange={(next) => change({ codec: next })}
      className={className}
    />
  );
}

export function SpeedSelect({ className }: { className?: string }) {
  const speed = useVideoStore((state) => state.speed);
  const change = useVideoStore((state) => state.change);
  return (
    <Select
      label="Speed"
      value={speed}
      choices={SPEEDS}
      onChange={(next) => change({ speed: next })}
      className={className}
    />
  );
}

/** The cards below the picture. WebM is always AV1, so it has no file type to choose. */
export function EncodeCards({ hasCodec = true }: { hasCodec?: boolean }) {
  const codec = useVideoStore((state) => state.codec);
  const speed = useVideoStore((state) => state.speed);
  return (
    <div className="flex gap-4">
      {hasCodec && (
        <Card title="File type" className="min-w-0 flex-1">
          <CodecSelect />
          <p className="mt-2 text-[13px] text-muted">{CODEC_NOTES[codec]}</p>
        </Card>
      )}
      <Card title="Speed" className="min-w-0 flex-1">
        <SpeedSelect />
        <p className="mt-2 text-[13px] text-muted">{SPEED_NOTES[speed]}</p>
      </Card>
    </div>
  );
}

interface StepSelectProps {
  label: string;
  value: number | null;
  /** The name of `null`, which leaves the video as it is. */
  unchanged: string;
  steps: number[];
  unit: string;
  onChange: (value: number | null) => void;
}

function StepSelect({ label, value, unchanged, steps, unit, onChange }: StepSelectProps) {
  const choices = [
    { value: "", label: unchanged },
    ...steps.map((step) => ({ value: String(step), label: `${step}${unit}` })),
  ];
  return (
    <Select
      label={label}
      value={value === null ? "" : String(value)}
      choices={choices}
      onChange={(text) => onChange(text === "" ? null : Number(text))}
      className="w-48"
    />
  );
}

/** Size and frame rate. Only smaller steps are offered, because nothing is ever enlarged. */
export function PictureRows({ info }: { info: MediaInfo }) {
  const resize = useVideoStore((state) => state.resize);
  const fps = useVideoStore((state) => state.fps);
  const change = useVideoStore((state) => state.change);
  const { width, height, interlaced } = info.video;
  // Each half of an interlaced frame becomes a frame of its own.
  const sourceFps = interlaced ? info.video.fps * 2 : info.video.fps;
  return (
    <>
      <Row label="Resize">
        <StepSelect
          label="Resize"
          value={resize}
          unchanged="Original"
          steps={RESIZE_STEPS.filter((side) => side < Math.min(width, height))}
          unit="p"
          onChange={(next) => change({ resize: next })}
        />
      </Row>
      <Row label="Frame rate">
        <StepSelect
          label="Frame rate"
          value={fps}
          unchanged="Keep"
          steps={FPS_STEPS.filter((step) => step < sourceFps - FPS_MARGIN)}
          unit=" fps"
          onChange={(next) => change({ fps: next })}
        />
      </Row>
    </>
  );
}
