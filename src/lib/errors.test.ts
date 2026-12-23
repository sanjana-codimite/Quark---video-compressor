import { describe, expect, it } from "vitest";
import { errorMessage, toAppError } from "./errors";
import type { AppError } from "./types";

describe("errorMessage", () => {
  it("has the right message for every error", () => {
    const messages: [AppError, string][] = [
      [{ code: "FileNotFound" }, "This file has been moved or deleted. Choose it again."],
      [{ code: "NotAVideo" }, "This file has no video in it."],
      [{ code: "Unreadable" }, "This video is damaged or uses an unsupported format."],
      [{ code: "NoPermission" }, "Quark can't save to this folder. Choose another one."],
      [{ code: "Busy" }, "Another video is being processed."],
      [
        { code: "NoSpace", drive: "C", neededBytes: 1_200_000_000 },
        "Not enough space on drive C. About 1.2 GB is needed.",
      ],
      [
        { code: "TargetTooSmall", targetMb: 5, minMb: 12.5, suggestedResize: 720 },
        "5 MB is too small for this video. Try at least 12.5 MB, or trim it.",
      ],
      [
        { code: "InvalidJob", reason: "The end must be after the start." },
        "These settings can't be used together. The end must be after the start.",
      ],
      [
        { code: "EncodeFailed", details: "Conversion failed!" },
        "The video could not be processed. Your original is unchanged.",
      ],
    ];
    for (const [error, message] of messages) {
      expect(errorMessage(error)).toBe(message);
    }
  });
});

describe("toAppError", () => {
  it("keeps errors from Rust", () => {
    const error: AppError = { code: "Busy" };
    expect(toAppError(error)).toBe(error);
  });

  it("wraps everything else", () => {
    expect(toAppError(new Error("oops"))).toEqual({
      code: "EncodeFailed",
      details: "Error: oops",
    });
    expect(toAppError(null)).toEqual({ code: "EncodeFailed", details: "null" });
  });
});
