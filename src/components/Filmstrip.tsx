import type { ReactNode } from "react";
import { formatExactTime } from "../lib/format";
import type { Loaded } from "../lib/hooks";

/** How far one press of an arrow key moves a handle. */
const STEP_SEC = 0.1;

interface FilmstripProps {
  pictures: string[] | null;
  durationSec: number;
  startSec: number;
  endSec: number;
  onStart: (seconds: number) => void;
  onEnd: (seconds: number) => void;
}

/** Pictures from the whole video, with a handle at each end of the selected part. */
export function Filmstrip(props: FilmstripProps) {
  const { pictures, durationSec, startSec, endSec, onStart, onEnd } = props;
  const share = (seconds: number) => `${(seconds / durationSec) * 100}%`;
  return (
    <div className="relative h-[72px]">
      {/* Half a handle narrower on each side, so that the middle of a handle is its time. */}
      <div className="relative mx-2 flex h-full overflow-hidden rounded-lg bg-ink/10">
        {pictures?.map((picture, index) => (
          <img
            // biome-ignore lint/suspicious/noArrayIndexKey: the pictures never change places
            key={index}
            src={picture}
            alt=""
            draggable={false}
            className="h-full min-w-0 flex-1 object-cover"
          />
        ))}
        <div className="absolute inset-y-0 left-0 bg-white/75" style={{ width: share(startSec) }} />
        <div
          className="absolute inset-y-0 right-0 bg-white/75"
          style={{ width: share(durationSec - endSec) }}
        />
      </div>
      <input
        type="range"
        aria-label="Start"
        aria-valuetext={formatExactTime(startSec)}
        min={0}
        max={durationSec}
        step={STEP_SEC}
        value={startSec}
        onChange={(event) => onStart(event.target.valueAsNumber)}
        // When both handles meet at the far right, only this one can move away.
        style={{ zIndex: startSec > durationSec / 2 ? 1 : 0 }}
        className="trim-range"
      />
      <input
        type="range"
        aria-label="End"
        aria-valuetext={formatExactTime(endSec)}
        min={0}
        max={durationSec}
        step={STEP_SEC}
        value={endSec}
        onChange={(event) => {
          // The last step stops just before the end of the video.
          const seconds = event.target.valueAsNumber;
          onEnd(seconds > durationSec - STEP_SEC ? durationSec : seconds);
        }}
        className="trim-range"
      />
    </div>
  );
}

interface StillFrameProps {
  frame: Loaded<string>;
  label: string;
}

/** One picture from the video. FFmpeg makes it, so this works for every format. */
export function StillFrame({ frame, label }: StillFrameProps) {
  return (
    <figure className="flex h-full min-h-0 min-w-0 flex-1 flex-col gap-2 text-center">
      {frame.value ? (
        <img
          src={frame.value}
          alt={label}
          draggable={false}
          className={`min-h-0 w-full flex-1 object-contain transition-opacity duration-150 ${
            frame.isLoading ? "opacity-60" : ""
          }`}
        />
      ) : (
        <EmptyPicture text={frame.error ? "This moment can't be shown." : ""} />
      )}
      <figcaption className="text-[13px] text-muted">{label}</figcaption>
    </figure>
  );
}

interface EmptyPictureProps {
  /** Why there is no picture. Without a text, it is on its way. */
  text: string;
  children?: ReactNode;
}

/** The space of a picture that isn't there. */
export function EmptyPicture({ text, children }: EmptyPictureProps) {
  return (
    <div
      className={`flex min-h-0 w-full flex-1 flex-col items-center justify-center gap-3 rounded-xl bg-ink/8 p-4 text-muted ${
        text ? "" : "animate-pulse"
      }`}
    >
      {text}
      {children}
    </div>
  );
}
