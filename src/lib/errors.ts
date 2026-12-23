import { formatSize } from "./format";
import type { AppError } from "./types";

/** A rejected command gives an `AppError`. Anything else is a fault in the app itself. */
export function toAppError(value: unknown): AppError {
  if (typeof value === "object" && value !== null && "code" in value) {
    return value as AppError;
  }
  return { code: "EncodeFailed", details: String(value) };
}

/** What the user reads. */
export function errorMessage(error: AppError): string {
  switch (error.code) {
    case "FileNotFound":
      return "This file has been moved or deleted. Choose it again.";
    case "NotAVideo":
      return "This file has no video in it.";
    case "Unreadable":
      return "This video is damaged or uses an unsupported format.";
    case "NoSpace":
      return `Not enough space on drive ${error.drive}. About ${formatSize(error.neededBytes)} is needed.`;
    case "NoPermission":
      return "Quark can't save to this folder. Choose another one.";
    case "TargetTooSmall":
      return `${error.targetMb} MB is too small for this video. Try at least ${error.minMb} MB, or trim it.`;
    case "Busy":
      return "Another video is being processed.";
    case "InvalidJob":
      return `These settings can't be used together. ${error.reason}`;
    case "EncodeFailed":
      return "The video could not be processed. Your original is unchanged.";
  }
}
