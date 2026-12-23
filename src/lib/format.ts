import type { MediaInfo } from "./types";

/** One MB is 1,000,000 bytes, the same as in the target size. */
export const BYTES_PER_MB = 1_000_000;

const UNITS = [
  { bytes: 1_000_000_000, name: "GB" },
  { bytes: BYTES_PER_MB, name: "MB" },
  { bytes: 1_000, name: "KB" },
];
const SMALLEST_UNIT = UNITS[UNITS.length - 1];

function unitFor(bytes: number) {
  // A little early, because 999.96 MB would be shown as "1000 MB".
  return UNITS.find((unit) => bytes >= unit.bytes * 0.9995) ?? SMALLEST_UNIT;
}

/** One decimal for small numbers, none for large ones: 1.2, 24.6, 340. */
function shorten(value: number): string {
  return String(value < 99.95 ? Math.round(value * 10) / 10 : Math.round(value));
}

/** "1.2 GB", "340 MB" or "85 KB". */
export function formatSize(bytes: number): string {
  const unit = unitFor(bytes);
  return `${shorten(bytes / unit.bytes)} ${unit.name}`;
}

/** "310–420 MB", or a single size when both ends look the same. */
export function formatSizeRange(lowBytes: number, highBytes: number): string {
  const unit = unitFor(highBytes);
  const low = shorten(lowBytes / unit.bytes);
  const high = shorten(highBytes / unit.bytes);
  return low === high ? `${high} ${unit.name}` : `${low}–${high} ${unit.name}`;
}

function pad(value: number): string {
  return String(value).padStart(2, "0");
}

function joinTime(wholeSeconds: number): string {
  const hours = Math.floor(wholeSeconds / 3600);
  const minutes = Math.floor((wholeSeconds % 3600) / 60);
  const seconds = pad(wholeSeconds % 60);
  return hours > 0 ? `${hours}:${pad(minutes)}:${seconds}` : `${minutes}:${seconds}`;
}

/** "0:05" or "1:02:03". */
export function formatTime(seconds: number): string {
  return joinTime(Math.floor(Math.max(0, seconds)));
}

/** "0:05.20", for places where a fraction of a second matters. */
export function formatExactTime(seconds: number): string {
  const hundredths = Math.round(Math.max(0, seconds) * 100);
  return `${joinTime(Math.floor(hundredths / 100))}.${pad(hundredths % 100)}`;
}

/** Reads "5", "5.2", "1:05.2" or "1:02:05". Returns `null` for anything else. */
export function parseTime(text: string): number | null {
  const parts = text.trim().replace(",", ".").split(":");
  if (parts.length > 3 || !parts.every((part) => /^\d+(\.\d+)?$/.test(part))) {
    return null;
  }
  // Only the last part, the seconds, may have a fraction.
  if (parts.slice(0, -1).some((part) => part.includes("."))) {
    return null;
  }
  return parts.reduce((total, part) => total * 60 + Number(part), 0);
}

/** "About 2 min left". */
export function formatTimeLeft(seconds: number | null): string {
  if (seconds === null) {
    return "Working out the time left";
  }
  if (seconds < 60) {
    return `About ${Math.max(1, Math.round(seconds))} s left`;
  }
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) {
    return `About ${minutes} min left`;
  }
  const rest = minutes % 60;
  const hours = Math.floor(minutes / 60);
  return rest > 0 ? `About ${hours} h ${rest} min left` : `About ${hours} h left`;
}

/** How much smaller the new file is, in percent. Negative when it grew. */
export function percentSmaller(originalBytes: number, newBytes: number): number {
  if (originalBytes <= 0) {
    return 0;
  }
  return Math.round((1 - newBytes / originalBytes) * 100);
}

/** "4K" or "1080p". */
export function formatResolution(width: number, height: number): string {
  const long = Math.max(width, height);
  if (long >= 7680) {
    return "8K";
  }
  return long >= 3840 ? "4K" : `${Math.min(width, height)}p`;
}

/** "1.2 GB · 4K". */
export function describeVideo(info: MediaInfo): string {
  const { width, height } = info.video;
  return `${formatSize(info.sizeBytes)} · ${formatResolution(width, height)}`;
}

/** The last part of a path. */
export function fileName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

/** The path without its last part. */
export function parentFolder(path: string): string {
  return path.replace(/[\\/][^\\/]*$/, "");
}
