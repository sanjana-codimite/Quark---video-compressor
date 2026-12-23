import { useState } from "react";
import { showInFolder } from "../lib/api";
import { errorMessage } from "../lib/errors";
import { fileName, formatSize, percentSmaller } from "../lib/format";
import type { MediaInfo } from "../lib/types";
import { type Job, type JobRequest, useJobStore } from "../stores/jobStore";
import { usedSec, useVideoStore } from "../stores/videoStore";
import { Card, Notice } from "./Card";

/** Saving less than this is hardly worth a second file. */
const WORTHWHILE_PERCENT = 10;

const AGAIN = { compress: "Compress another", trim: "Trim another", convert: "Convert another" };

interface ResultCardProps {
  job: Extract<Job, { status: "done" }>;
  request: JobRequest;
  info: MediaInfo;
}

export function ResultCard({ job, request, info }: ResultCardProps) {
  const close = useVideoStore((state) => state.close);
  const [isKept, setIsKept] = useState(false);
  const [isMissing, setIsMissing] = useState(false);

  const { spec, purpose } = request;
  // Cutting a part off also makes a file smaller, but that is not compression.
  const usedBytes = info.sizeBytes * (usedSec(spec.trim, info) / info.durationSec);
  const saved = percentSmaller(usedBytes, job.sizeBytes);
  if (purpose === "compress" && saved < WORTHWHILE_PERCENT && !isKept) {
    return <SmallSaving saved={saved} onKeep={() => setIsKept(true)} />;
  }

  const smaller = percentSmaller(job.originalBytes, job.sizeBytes);
  return (
    <Card role="status">
      <h2 className="text-[13px] text-muted">Done</h2>
      <p className="flex flex-wrap items-baseline gap-x-2 tabular-nums">
        <span className="text-[18px] text-muted">{formatSize(job.originalBytes)} →</span>
        <span className="font-semibold text-[32px]">{formatSize(job.sizeBytes)}</span>
      </p>
      {smaller > 0 && <p className="font-semibold text-accent">{smaller}% smaller</p>}
      <p title={job.output} className="truncate text-muted">
        {fileName(job.output)}
      </p>
      {isMissing && <Notice tone="danger">{errorMessage({ code: "FileNotFound" })}</Notice>}
      <div className="mt-4 flex flex-col gap-2">
        <button
          type="button"
          className="button-main"
          onClick={() => showInFolder(job.output).catch(() => setIsMissing(true))}
        >
          Show in folder
        </button>
        <button type="button" className="button-plain" onClick={close}>
          {AGAIN[purpose]}
        </button>
      </div>
    </Card>
  );
}

/** Compressing hardly helped, so the user decides whether to keep the new file. */
function SmallSaving({ saved, onKeep }: { saved: number; onKeep: () => void }) {
  const discard = useJobStore((state) => state.discard);
  const [isInUse, setIsInUse] = useState(false);
  return (
    <Card role="status">
      <p>
        This video was already well compressed.{" "}
        {saved > 0 ? `The new file saves only ${saved}%.` : "The new file is not smaller."}
      </p>
      {isInUse && (
        <Notice tone="danger">Another app is using the new file. Close it and try again.</Notice>
      )}
      <div className="mt-4 flex flex-col gap-2">
        <button type="button" className="button-main" onClick={onKeep}>
          Keep new file
        </button>
        <button
          type="button"
          className="button-plain"
          onClick={async () => setIsInUse(!(await discard()))}
        >
          Discard new file
        </button>
      </div>
    </Card>
  );
}
