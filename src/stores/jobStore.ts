import { create } from "zustand";
import { cancelJob, discardResult, startJob, suggestOutput } from "../lib/api";
import { toAppError } from "../lib/errors";
import type { AppError, JobEvent, JobSpec, Purpose } from "../lib/types";

export type Job =
  | { status: "idle" }
  | {
      status: "encoding";
      /** `null` until Rust has accepted the job. */
      jobId: string | null;
      isCancelling: boolean;
      percent: number;
      etaSec: number | null;
      speed: number | null;
      sizeBytes: number;
      pass: number;
      passes: number;
    }
  | { status: "verifying"; jobId: string | null; isCancelling: boolean }
  | { status: "done"; output: string; sizeBytes: number; originalBytes: number }
  | { status: "failed"; error: AppError }
  | { status: "cancelled" };

/** The state of a job before the first event arrives. */
export const STARTING: Job = {
  status: "encoding",
  jobId: null,
  isCancelling: false,
  percent: 0,
  etaSec: null,
  speed: null,
  sizeBytes: 0,
  pass: 1,
  passes: 1,
};

export type RunningJob = Extract<Job, { status: "encoding" } | { status: "verifying" }>;

export function isRunning(job: Job): job is RunningJob {
  return job.status === "encoding" || job.status === "verifying";
}

/** Idle → Encoding → Verifying → Done. Failed and Cancelled can end both middle states. */
export function nextJob(job: Job, event: JobEvent): Job {
  if (!isRunning(job)) {
    return job;
  }
  switch (event.type) {
    case "started":
      return { ...job, jobId: event.jobId };
    case "progress": {
      if (job.status !== "encoding") {
        return job;
      }
      const { type: _, ...progress } = event;
      return { ...job, ...progress };
    }
    case "verifying":
      return { status: "verifying", jobId: job.jobId, isCancelling: job.isCancelling };
    case "done": {
      const { output, sizeBytes, originalBytes } = event;
      return { status: "done", output, sizeBytes, originalBytes };
    }
    case "failed":
      return { status: "failed", error: event.error };
    case "cancelled":
      return { status: "cancelled" };
  }
}

export interface JobRequest {
  spec: JobSpec;
  purpose: Purpose;
}

interface JobState {
  job: Job;
  /** What the last job was asked to do, for the result and for another try. */
  request: JobRequest | null;
  start: (spec: JobSpec, purpose: Purpose) => Promise<void>;
  retry: () => Promise<void>;
  cancel: () => void;
  reset: () => void;
  /** Deletes the new file. Resolves to false if another app is using it. */
  discard: () => Promise<boolean>;
}

export const useJobStore = create<JobState>()((set, get) => {
  const stop = (jobId: string) => {
    cancelJob(jobId).catch((error) => {
      set({ job: { status: "failed", error: toAppError(error) } });
    });
  };

  const handle = (event: JobEvent) => {
    const job = nextJob(get().job, event);
    set({ job });
    // The user can press Cancel before the job has a number.
    if (event.type === "started" && isRunning(job) && job.isCancelling) {
      stop(event.jobId);
    }
  };

  return {
    job: { status: "idle" },
    request: null,

    start: async (spec, purpose) => {
      if (isRunning(get().job)) {
        return;
      }
      set({ job: STARTING, request: { spec, purpose } });
      try {
        const output = spec.output || (await suggestOutput(spec.input, spec.kind, purpose));
        await startJob({ ...spec, output }, handle);
      } catch (error) {
        set({ job: { status: "failed", error: toAppError(error) } });
      }
    },

    retry: async () => {
      const { request, start } = get();
      if (request) {
        await start(request.spec, request.purpose);
      }
    },

    cancel: () => {
      const { job } = get();
      if (!isRunning(job)) {
        return;
      }
      set({ job: { ...job, isCancelling: true } });
      if (job.jobId) {
        stop(job.jobId);
      }
    },

    reset: () => {
      if (!isRunning(get().job)) {
        set({ job: { status: "idle" }, request: null });
      }
    },

    discard: async () => {
      const isGone = await discardResult();
      if (isGone) {
        get().reset();
      }
      return isGone;
    },
  };
});

/** Resolves once no job is running, or when it takes too long to stop. */
export function whenStopped(timeoutMs: number): Promise<void> {
  return new Promise((resolve) => {
    const timer = setTimeout(finish, timeoutMs);
    const unsubscribe = useJobStore.subscribe(finishIfStopped);
    function finish() {
      clearTimeout(timer);
      unsubscribe();
      resolve();
    }
    function finishIfStopped() {
      if (!isRunning(useJobStore.getState().job)) {
        finish();
      }
    }
    finishIfStopped();
  });
}
