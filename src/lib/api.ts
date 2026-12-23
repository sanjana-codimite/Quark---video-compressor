// The only file that talks to Rust and to Windows.

import { getVersion } from "@tauri-apps/api/app";
import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type {
  JobEvent,
  JobKind,
  JobSpec,
  MediaInfo,
  PreviewImages,
  Purpose,
  Settings,
  SizeEstimate,
} from "./types";

const VIDEO_EXTENSIONS = [
  "mp4",
  "mov",
  "mkv",
  "webm",
  "avi",
  "m4v",
  "wmv",
  "flv",
  "mpg",
  "mpeg",
  "ts",
  "mts",
  "m2ts",
  "3gp",
  "vob",
  "ogv",
  "gif",
];

// Videos

export function probeVideo(path: string): Promise<MediaInfo> {
  return invoke<MediaInfo>("probe_video", { path });
}

/** Twelve pictures from the whole video, ready for `<img>`. */
export async function getFilmstrip(path: string): Promise<string[]> {
  const pictures = await invoke<string[]>("get_filmstrip", { path });
  return pictures.map((picture) => convertFileSrc(picture));
}

/** One picture, ready for `<img>`. */
export async function getFrame(path: string, seconds: number): Promise<string> {
  return convertFileSrc(await invoke<string>("get_frame", { path, seconds }));
}

/** `null` means that a newer request or a job took over. */
export async function makePreview(spec: JobSpec, seconds: number): Promise<PreviewImages | null> {
  const images = await invoke<PreviewImages | null>("make_preview", { spec, seconds });
  return (
    images && {
      original: convertFileSrc(images.original),
      compressed: convertFileSrc(images.compressed),
    }
  );
}

/** `null` means that a newer request or a job took over. */
export function estimateSize(spec: JobSpec): Promise<SizeEstimate | null> {
  return invoke<SizeEstimate | null>("estimate_size", { spec });
}

export function suggestOutput(path: string, kind: JobKind, purpose: Purpose): Promise<string> {
  return invoke<string>("suggest_output", { path, kind, purpose });
}

// Jobs

export function startJob(spec: JobSpec, onEvent: (event: JobEvent) => void): Promise<string> {
  const channel = new Channel<JobEvent>();
  channel.onmessage = onEvent;
  return invoke<string>("start_job", { spec, onEvent: channel });
}

export function cancelJob(jobId: string): Promise<void> {
  return invoke<void>("cancel_job", { jobId });
}

/** Deletes the file that the last job made. Resolves to false if it is in use. */
export function discardResult(): Promise<boolean> {
  return invoke<boolean>("discard_result");
}

// Settings

export function loadSettings(): Promise<Settings> {
  return invoke<Settings>("load_settings");
}

export function saveSettings(settings: Settings): Promise<Settings> {
  return invoke<Settings>("save_settings", { settings });
}

// Windows

export function chooseVideo(): Promise<string | null> {
  return open({
    multiple: false,
    directory: false,
    filters: [
      { name: "Videos", extensions: VIDEO_EXTENSIONS },
      { name: "All files", extensions: ["*"] },
    ],
  });
}

export function chooseFolder(): Promise<string | null> {
  return open({ multiple: false, directory: true });
}

/** Asks where to save, starting from a suggested path. */
export function chooseOutput(suggested: string): Promise<string | null> {
  const extension = suggested.slice(suggested.lastIndexOf(".") + 1);
  return save({
    defaultPath: suggested,
    filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
  });
}

/** Rejects if the file is not there any more. */
export async function showInFolder(path: string): Promise<void> {
  await revealItemInDir(path);
}

export function copyText(text: string): Promise<void> {
  return navigator.clipboard.writeText(text);
}

export function appVersion(): Promise<string> {
  return getVersion();
}

export type FileDrag = { type: "over" } | { type: "leave" } | { type: "drop"; path: string };

/** Normal browser events do not reveal where a dropped file is stored. */
export function onFileDrag(handler: (drag: FileDrag) => void): Promise<() => void> {
  return getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "leave") {
      handler({ type: "leave" });
    } else if (payload.type === "drop") {
      const [path] = payload.paths;
      handler(path ? { type: "drop", path } : { type: "leave" });
    } else {
      handler({ type: "over" });
    }
  });
}

/** The window stays open when `mayClose` returns false. */
export function onWindowClose(mayClose: () => boolean): Promise<() => void> {
  return getCurrentWindow().onCloseRequested((event) => {
    if (!mayClose()) {
      event.preventDefault();
    }
  });
}

export function minimizeWindow(): Promise<void> {
  return getCurrentWindow().minimize();
}

export function toggleMaximizeWindow(): Promise<void> {
  return getCurrentWindow().toggleMaximize();
}

/** Asks first if a job is running. */
export function closeWindow(): Promise<void> {
  return getCurrentWindow().close();
}

/** Closes without asking. */
export function destroyWindow(): Promise<void> {
  return getCurrentWindow().destroy();
}
