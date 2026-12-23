import { beforeEach, describe, expect, it, vi } from "vitest";
import { cancelJob, discardResult, startJob, suggestOutput } from "../lib/api";
import type { JobEvent, JobSpec } from "../lib/types";
import { isRunning, type Job, nextJob, STARTING, useJobStore, whenStopped } from "./jobStore";

vi.mock("../lib/api", () => ({
  cancelJob: vi.fn(() => Promise.resolve()),
  discardResult: vi.fn(() => Promise.resolve(true)),
  startJob: vi.fn(() => Promise.resolve("job-1")),
  suggestOutput: vi.fn(() => Promise.resolve("C:\\Videos\\a_compressed.mp4")),
}));

const spec: JobSpec = {
  input: "C:\\Videos\\a.mp4",
  output: "",
  kind: {
    type: "video",
    container: "mp4",
    codec: "h265",
    speed: "normal",
    rate: { type: "quality", preset: "balanced" },
  },
  trim: null,
  resize: null,
  fps: null,
};

const progress: JobEvent = {
  type: "progress",
  percent: 40,
  etaSec: 30,
  speed: 2,
  sizeBytes: 1000,
  pass: 1,
  passes: 1,
};

const done: JobEvent = { type: "done", output: "b.mp4", sizeBytes: 10, originalBytes: 100 };

function play(...events: JobEvent[]): Job {
  return events.reduce(nextJob, STARTING);
}

describe("nextJob", () => {
  it("goes from encoding to verifying to done", () => {
    const encoding = play({ type: "started", jobId: "job-1" }, progress);
    expect(encoding).toMatchObject({ status: "encoding", jobId: "job-1", percent: 40, etaSec: 30 });
    expect(encoding).not.toHaveProperty("type");

    const verifying = nextJob(encoding, { type: "verifying" });
    expect(verifying).toEqual({ status: "verifying", jobId: "job-1", isCancelling: false });

    expect(nextJob(verifying, done)).toEqual({
      status: "done",
      output: "b.mp4",
      sizeBytes: 10,
      originalBytes: 100,
    });
  });

  it("can fail or be cancelled while encoding and verifying", () => {
    const failed: JobEvent = { type: "failed", error: { code: "Unreadable" } };
    for (const before of [play(progress), play(progress, { type: "verifying" })]) {
      expect(nextJob(before, failed)).toEqual({ status: "failed", error: { code: "Unreadable" } });
      expect(nextJob(before, { type: "cancelled" })).toEqual({ status: "cancelled" });
    }
  });

  it("ignores events after the end", () => {
    const cancelled = play({ type: "cancelled" });
    expect(nextJob(cancelled, progress)).toBe(cancelled);
    expect(nextJob(cancelled, done)).toBe(cancelled);
    expect(nextJob({ status: "idle" }, progress)).toEqual({ status: "idle" });
  });

  it("ignores progress while verifying", () => {
    const verifying = play({ type: "verifying" });
    expect(nextJob(verifying, progress)).toBe(verifying);
  });
});

describe("useJobStore", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useJobStore.setState({ job: { status: "idle" }, request: null });
  });

  /** Sends an event the way Rust does. */
  function send(event: JobEvent) {
    const onEvent = vi.mocked(startJob).mock.lastCall?.[1];
    onEvent?.(event);
  }

  it("asks for a file name and starts one job at a time", async () => {
    const { start } = useJobStore.getState();
    await start(spec, "compress");
    await start(spec, "compress");
    expect(suggestOutput).toHaveBeenCalledWith(spec.input, spec.kind, "compress");
    expect(startJob).toHaveBeenCalledTimes(1);
    expect(vi.mocked(startJob).mock.calls[0][0].output).toBe("C:\\Videos\\a_compressed.mp4");
    expect(isRunning(useJobStore.getState().job)).toBe(true);
  });

  it("keeps a file name that the user chose", async () => {
    await useJobStore.getState().start({ ...spec, output: "D:\\b.mp4" }, "compress");
    expect(suggestOutput).not.toHaveBeenCalled();
    expect(vi.mocked(startJob).mock.calls[0][0].output).toBe("D:\\b.mp4");
  });

  it("cancels once the job has a number", async () => {
    await useJobStore.getState().start(spec, "compress");
    useJobStore.getState().cancel();
    expect(cancelJob).not.toHaveBeenCalled();
    send({ type: "started", jobId: "job-1" });
    expect(cancelJob).toHaveBeenCalledWith("job-1");
    send({ type: "cancelled" });
    expect(useJobStore.getState().job).toEqual({ status: "cancelled" });
  });

  it("shows a job that was refused, and can try again", async () => {
    vi.mocked(startJob).mockRejectedValueOnce({ code: "Busy" });
    await useJobStore.getState().start(spec, "compress");
    expect(useJobStore.getState().job).toEqual({ status: "failed", error: { code: "Busy" } });

    await useJobStore.getState().retry();
    send({ type: "started", jobId: "job-2" });
    expect(useJobStore.getState().job).toMatchObject({ status: "encoding", jobId: "job-2" });
  });

  it("does not forget a running job", async () => {
    await useJobStore.getState().start(spec, "compress");
    useJobStore.getState().reset();
    expect(isRunning(useJobStore.getState().job)).toBe(true);
    send(done);
    useJobStore.getState().reset();
    expect(useJobStore.getState().job).toEqual({ status: "idle" });
  });

  it("forgets a discarded result only when the file is gone", async () => {
    await useJobStore.getState().start(spec, "compress");
    send(done);

    vi.mocked(discardResult).mockResolvedValueOnce(false);
    expect(await useJobStore.getState().discard()).toBe(false);
    expect(useJobStore.getState().job.status).toBe("done");

    expect(await useJobStore.getState().discard()).toBe(true);
    expect(useJobStore.getState().job.status).toBe("idle");
  });
});

describe("whenStopped", () => {
  it("waits for the running job", async () => {
    useJobStore.setState({ job: STARTING });
    let hasStopped = false;
    const stopped = whenStopped(1000).then(() => {
      hasStopped = true;
    });
    await Promise.resolve();
    expect(hasStopped).toBe(false);

    useJobStore.setState({ job: { status: "cancelled" } });
    await stopped;
    expect(hasStopped).toBe(true);
  });

  it("does not wait forever", async () => {
    useJobStore.setState({ job: STARTING });
    await whenStopped(1);
    expect(isRunning(useJobStore.getState().job)).toBe(true);
  });
});
