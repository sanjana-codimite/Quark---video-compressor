import { create } from "zustand";
import { chooseVideo, probeVideo } from "../lib/api";
import { toAppError } from "../lib/errors";
import { BYTES_PER_MB } from "../lib/format";
import type {
  AppError,
  AudioFormat,
  Codec,
  Container,
  JobKind,
  JobSpec,
  MediaInfo,
  Purpose,
  QualityPreset,
  Speed,
} from "../lib/types";
import { isRunning, useJobStore } from "./jobStore";
import { useSettingsStore } from "./settingsStore";

export type Format = Container | "gif" | "audio";

/** Everything the user can choose for the open video. The screens share it. */
export interface Edits {
  codec: Codec;
  preset: QualityPreset;
  speed: Speed;
  mode: "quality" | "targetSize";
  targetMb: number;
  /** For compressing and exact trimming. MKV can keep more kinds of subtitles. */
  container: "mp4" | "mkv";
  resize: number | null;
  fps: number | null;
  trim: { startSec: number; endSec: number } | null;
  trimMode: "exact" | "quick";
  format: Format;
  audioFormat: AudioFormat;
  gifWidth: number;
  gifFps: number;
  /** `null` until the user picks a place. Rust then suggests a free name. */
  output: string | null;
}

export interface VideoState extends Edits {
  status: "empty" | "reading" | "ready" | "failed";
  path: string | null;
  info: MediaInfo | null;
  error: AppError | null;
  open: (path: string) => Promise<void>;
  /** Lets the user choose a video, and opens it. */
  browse: () => Promise<void>;
  close: () => void;
  change: (edits: Partial<Edits>) => void;
}

const USUAL_TARGET_MB = 25;

function freshEdits(): Edits {
  const { codec, preset, speed } = useSettingsStore.getState().settings;
  return {
    codec,
    preset,
    speed,
    mode: "quality",
    targetMb: USUAL_TARGET_MB,
    container: "mp4",
    resize: null,
    fps: null,
    trim: null,
    trimMode: "exact",
    format: "mp4",
    audioFormat: "mp3",
    gifWidth: 480,
    gifFps: 12,
    output: null,
  };
}

/** Half of a small video is a better start than 25 MB. */
function firstTarget(info: MediaInfo): number {
  const half = Math.floor(info.sizeBytes / BYTES_PER_MB / 2);
  return Math.min(USUAL_TARGET_MB, Math.max(1, half));
}

// A slow file must not replace one that was opened after it.
let lastRequest = 0;

/** Every change also puts away the result of the last job. */
export const useVideoStore = create<VideoState>()((set, get) => ({
  ...freshEdits(),
  status: "empty",
  path: null,
  info: null,
  error: null,

  open: async (path) => {
    const { job, reset } = useJobStore.getState();
    if (isRunning(job)) {
      return;
    }
    reset();
    lastRequest += 1;
    const request = lastRequest;
    set({ ...freshEdits(), status: "reading", path, info: null, error: null });
    try {
      const info = await probeVideo(path);
      if (request === lastRequest) {
        set({ status: "ready", info, targetMb: firstTarget(info) });
      }
    } catch (error) {
      if (request === lastRequest) {
        set({ status: "failed", error: toAppError(error) });
      }
    }
  },

  browse: async () => {
    const path = await chooseVideo();
    if (path) {
      await get().open(path);
    }
  },

  close: () => {
    useJobStore.getState().reset();
    lastRequest += 1;
    set({ ...freshEdits(), status: "empty", path: null, info: null, error: null });
  },

  change: (edits) => {
    useJobStore.getState().reset();
    set((state) => {
      const next = { ...state, ...edits };
      // AV1 has no target size, so the last choice wins.
      if (next.mode === "targetSize" && next.codec === "av1") {
        return edits.codec === "av1" ? { ...edits, mode: "quality" } : { ...edits, codec: "h265" };
      }
      return edits;
    });
  },
}));

/** Length of the part of the video that is used, in seconds. */
export function usedSec(trim: Edits["trim"], info: MediaInfo): number {
  return trim ? Math.min(trim.endSec, info.durationSec) - trim.startSec : info.durationSec;
}

/** Whether the file type can change without encoding. Rust checks this again. */
function canRemux(info: MediaInfo, container: Container): boolean {
  const pictures = container === "webm" ? ["av1"] : ["h264", "hevc", "av1"];
  const sounds = { mp4: ["aac", "mp3", "ac3"], mkv: null, webm: ["opus"] }[container];
  return (
    pictures.includes(info.video.codec) &&
    info.audio.every((track) => sounds === null || sounds.includes(track.codec))
  );
}

function buildKind(state: VideoState, info: MediaInfo, purpose: Purpose): JobKind {
  const { codec, preset, speed, container, format } = state;
  const quality = { type: "quality", preset } as const;

  if (purpose === "trim" && state.trimMode === "quick") {
    return { type: "quickTrim" };
  }
  if (purpose !== "convert") {
    const target = { type: "targetSize", megabytes: state.targetMb } as const;
    const rate = state.mode === "targetSize" ? target : quality;
    return { type: "video", container, codec, speed, rate };
  }
  if (format === "gif") {
    return { type: "gif", width: state.gifWidth, fps: state.gifFps };
  }
  if (format === "audio") {
    return { type: "audio", format: state.audioFormat };
  }
  const isUnedited = !state.trim && !state.resize && !state.fps;
  if (isUnedited && canRemux(info, format)) {
    return { type: "remux", container: format };
  }
  const allowedCodec = format === "webm" ? "av1" : codec;
  return { type: "video", container: format, codec: allowedCodec, speed, rate: quality };
}

/**
 * The job that a screen would start now, or `null` if something is missing.
 * The output stays empty until the job starts, unless the user picked one.
 */
export function buildSpec(state: VideoState, purpose: Purpose): JobSpec | null {
  const { info, trim } = state;
  if (!info || (purpose === "trim" && !trim)) {
    return null;
  }
  const kind = buildKind(state, info, purpose);
  // The other kinds copy the picture or bring their own size.
  const isVideo = kind.type === "video";
  return {
    input: info.path,
    output: state.output ?? "",
    kind,
    trim,
    resize: isVideo ? state.resize : null,
    fps: isVideo ? state.fps : null,
  };
}
