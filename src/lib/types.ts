// These types match the Rust types in src-tauri/core. Change both together.

export type Container = "mp4" | "mkv" | "webm";
export type Codec = "h264" | "h265" | "av1";
export type Speed = "faster" | "normal" | "best";
export type QualityPreset = "high" | "balanced" | "smallest";
export type AudioFormat = "mp3" | "m4a" | "wav";

export type RateMode =
  | { type: "quality"; preset: QualityPreset }
  | { type: "targetSize"; megabytes: number };

export type JobKind =
  | { type: "video"; container: Container; codec: Codec; speed: Speed; rate: RateMode }
  | { type: "quickTrim" }
  | { type: "remux"; container: Container }
  | { type: "gif"; width: number; fps: number }
  | { type: "audio"; format: AudioFormat };

export interface JobSpec {
  input: string;
  output: string;
  kind: JobKind;
  trim: { startSec: number; endSec: number } | null;
  resize: number | null;
  fps: number | null;
}

export type AppError =
  | { code: "FileNotFound" | "NotAVideo" | "Unreadable" | "NoPermission" | "Busy" }
  | { code: "NoSpace"; drive: string; neededBytes: number }
  | { code: "TargetTooSmall"; targetMb: number; minMb: number; suggestedResize: number | null }
  | { code: "InvalidJob"; reason: string }
  | { code: "EncodeFailed"; details: string };

export type JobEvent =
  | { type: "started"; jobId: string }
  | {
      type: "progress";
      percent: number;
      etaSec: number | null;
      speed: number | null;
      sizeBytes: number;
      pass: number;
      passes: number;
    }
  | { type: "verifying" }
  | { type: "done"; output: string; sizeBytes: number; originalBytes: number }
  | { type: "failed"; error: AppError }
  | { type: "cancelled" };

export type Hdr = "none" | "hdr10" | "hlg";
export type MediaWarning = "alreadyCompressed" | "dolbyVision" | "imageSubtitles" | "interlaced";

export interface VideoStream {
  codec: string;
  /** As displayed, after rotation. */
  width: number;
  height: number;
  fps: number;
  bitrate: number | null;
  pixFmt: string;
  hdr: Hdr;
  interlaced: boolean;
}

export interface AudioStream {
  index: number;
  codec: string;
  channels: number;
  bitrate: number | null;
  language: string | null;
}

export interface SubtitleStream {
  index: number;
  codec: string;
  isText: boolean;
  language: string | null;
}

export interface MediaInfo {
  path: string;
  fileName: string;
  sizeBytes: number;
  durationSec: number;
  container: string;
  video: VideoStream;
  audio: AudioStream[];
  subtitles: SubtitleStream[];
  warnings: MediaWarning[];
}

export interface Settings {
  codec: Codec;
  preset: QualityPreset;
  speed: Speed;
  /** `null` saves next to the original video. */
  outputFolder: string | null;
}

export interface SizeEstimate {
  lowBytes: number;
  highBytes: number;
}

export interface PreviewImages {
  original: string;
  compressed: string;
}

/** What the user came to do. Each one has its own screen and its own file name. */
export type Purpose = "compress" | "trim" | "convert";
