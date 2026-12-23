import { describe, expect, it } from "vitest";
import {
  fileName,
  formatExactTime,
  formatResolution,
  formatSize,
  formatSizeRange,
  formatTime,
  formatTimeLeft,
  parentFolder,
  parseTime,
  percentSmaller,
} from "./format";

describe("sizes", () => {
  it("uses the unit that reads best", () => {
    expect(formatSize(1_234_000_000)).toBe("1.2 GB");
    expect(formatSize(340_400_000)).toBe("340 MB");
    expect(formatSize(24_600_000)).toBe("24.6 MB");
    expect(formatSize(25_000_000)).toBe("25 MB");
    expect(formatSize(85_000)).toBe("85 KB");
    expect(formatSize(0)).toBe("0 KB");
  });

  it("does not show 1000 MB", () => {
    expect(formatSize(999_900_000)).toBe("1 GB");
    expect(formatSize(999_000_000)).toBe("999 MB");
  });

  it("shows a range in one unit", () => {
    expect(formatSizeRange(310_000_000, 420_000_000)).toBe("310–420 MB");
    expect(formatSizeRange(900_000_000, 1_200_000_000)).toBe("0.9–1.2 GB");
    expect(formatSizeRange(25_000_000, 25_000_000)).toBe("25 MB");
  });

  it("compares two sizes", () => {
    expect(percentSmaller(1_200_000_000, 340_000_000)).toBe(72);
    expect(percentSmaller(100, 110)).toBe(-10);
    expect(percentSmaller(0, 10)).toBe(0);
  });
});

describe("times", () => {
  it("shows minutes and hours", () => {
    expect(formatTime(5.9)).toBe("0:05");
    expect(formatTime(65)).toBe("1:05");
    expect(formatTime(3723)).toBe("1:02:03");
    expect(formatTime(-1)).toBe("0:00");
  });

  it("shows fractions of a second", () => {
    expect(formatExactTime(5.2)).toBe("0:05.20");
    expect(formatExactTime(59.999)).toBe("1:00.00");
    expect(formatExactTime(3723.45)).toBe("1:02:03.45");
  });

  it("reads typed times", () => {
    expect(parseTime("5")).toBe(5);
    expect(parseTime(" 5.25 ")).toBe(5.25);
    expect(parseTime("1:05,5")).toBe(65.5);
    expect(parseTime("1:02:03")).toBe(3723);
  });

  it("rejects text that is not a time", () => {
    for (const text of ["", "abc", "-5", "1:", "1.5:00", "1:2:3:4", "5s"]) {
      expect(parseTime(text)).toBeNull();
    }
  });

  it("reads back what it shows", () => {
    expect(parseTime(formatExactTime(83.47))).toBeCloseTo(83.47, 2);
  });

  it("rounds the time left", () => {
    expect(formatTimeLeft(null)).toBe("Working out the time left");
    expect(formatTimeLeft(0)).toBe("About 1 s left");
    expect(formatTimeLeft(42)).toBe("About 42 s left");
    expect(formatTimeLeft(130)).toBe("About 2 min left");
    expect(formatTimeLeft(3600)).toBe("About 1 h left");
    expect(formatTimeLeft(3900)).toBe("About 1 h 5 min left");
  });
});

describe("video details", () => {
  it("names resolutions", () => {
    expect(formatResolution(3840, 2160)).toBe("4K");
    expect(formatResolution(1920, 1080)).toBe("1080p");
    expect(formatResolution(1080, 1920)).toBe("1080p");
    expect(formatResolution(7680, 4320)).toBe("8K");
  });

  it("splits paths", () => {
    expect(fileName("C:\\Videos\\holiday.mp4")).toBe("holiday.mp4");
    expect(parentFolder("C:\\Videos\\holiday.mp4")).toBe("C:\\Videos");
    expect(fileName(parentFolder("C:\\Videos\\holiday.mp4"))).toBe("Videos");
    expect(fileName(parentFolder("D:\\holiday.mp4"))).toBe("D:");
  });
});
