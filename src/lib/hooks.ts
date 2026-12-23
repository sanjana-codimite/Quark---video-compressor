import { useEffect, useState } from "react";
import { estimateSize, getFilmstrip, getFrame, makePreview } from "./api";
import { toAppError } from "./errors";
import type { AppError, JobSpec, PreviewImages, SizeEstimate } from "./types";

export interface Loaded<T> {
  /** The newest result. While `isLoading`, it still belongs to the settings before. */
  value: T | null;
  error: AppError | null;
  isLoading: boolean;
}

interface Result<T> {
  key: string;
  value: T | null;
  error: AppError | null;
}

/** How long settings must stay the same before FFmpeg starts working on them. */
const SETTLE_MS = 600;
const FRAME_SETTLE_MS = 150;

/**
 * Loads something for `key`, once the key stops changing. `load` gets the key
 * and has to be a function that never changes. When it resolves to `null`,
 * something more important took over, and it runs again after the pause.
 */
function useLoaded<T>(
  key: string | null,
  settleMs: number,
  isPaused: boolean,
  load: (key: string) => Promise<T | null>,
): Loaded<T> {
  const [result, setResult] = useState<Result<T> | null>(null);
  const isLoading = key !== null && result?.key !== key;

  useEffect(() => {
    if (key === null || !isLoading || isPaused) {
      return;
    }
    let isCurrent = true;
    const timer = setTimeout(() => {
      load(key).then(
        (value) => {
          if (isCurrent && value !== null) {
            setResult({ key, value, error: null });
          }
        },
        (error) => {
          if (isCurrent) {
            setResult({ key, value: null, error: toAppError(error) });
          }
        },
      );
    }, settleMs);
    return () => {
      isCurrent = false;
      clearTimeout(timer);
    };
  }, [key, settleMs, isPaused, isLoading, load]);

  return {
    value: result?.value ?? null,
    error: isLoading ? null : (result?.error ?? null),
    isLoading,
  };
}

function loadEstimate(key: string): Promise<SizeEstimate | null> {
  return estimateSize(JSON.parse(key));
}

function loadPreview(key: string): Promise<PreviewImages | null> {
  const { spec, seconds } = JSON.parse(key);
  return makePreview(spec, seconds);
}

function loadFrame(key: string): Promise<string> {
  const { path, seconds } = JSON.parse(key);
  return getFrame(path, seconds);
}

/** The file name changes neither the size nor the look of the result. */
function withoutOutput(spec: JobSpec): JobSpec {
  return { ...spec, output: "" };
}

export function useEstimate(spec: JobSpec | null, isPaused: boolean): Loaded<SizeEstimate> {
  const key = spec && JSON.stringify(withoutOutput(spec));
  return useLoaded(key, SETTLE_MS, isPaused, loadEstimate);
}

export function usePreview(
  spec: JobSpec | null,
  seconds: number,
  isPaused: boolean,
): Loaded<PreviewImages> {
  const key = spec && JSON.stringify({ spec: withoutOutput(spec), seconds });
  return useLoaded(key, SETTLE_MS, isPaused, loadPreview);
}

// Single pictures are quick to make, so a running job does not pause them.

export function useFrame(path: string, seconds: number): Loaded<string> {
  const key = JSON.stringify({ path, seconds });
  return useLoaded(key, FRAME_SETTLE_MS, false, loadFrame);
}

export function useFilmstrip(path: string): Loaded<string[]> {
  return useLoaded(path, 0, false, getFilmstrip);
}
