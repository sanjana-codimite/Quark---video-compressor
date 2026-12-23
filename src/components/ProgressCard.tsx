import { formatSize, formatTimeLeft } from "../lib/format";
import { type RunningJob, useJobStore } from "../stores/jobStore";
import { Card } from "./Card";

function stepName(job: RunningJob): string {
  if (job.status === "verifying") {
    return "Checking the new file";
  }
  if (job.pass > 2) {
    return "Adjusting to fit your size";
  }
  return job.passes === 2 ? `Step ${job.pass} of 2` : "Processing";
}

export function ProgressCard({ job }: { job: RunningJob }) {
  const cancel = useJobStore((state) => state.cancel);
  const percent = job.status === "encoding" ? Math.floor(job.percent) : 100;
  return (
    <Card>
      <h2 className="text-[13px] text-muted">{stepName(job)}</h2>
      <p className="font-semibold text-[32px] tabular-nums">{percent}%</p>
      <progress className="progress" aria-label="Progress" value={percent} max={100} />
      {job.status === "encoding" && (
        <div className="mt-2 text-muted tabular-nums">
          <p>{formatTimeLeft(job.etaSec)}</p>
          {job.speed !== null && <p>{job.speed.toFixed(1)}× playback speed</p>}
          {job.sizeBytes > 0 && <p>{formatSize(job.sizeBytes)} so far</p>}
        </div>
      )}
      <button
        type="button"
        className="button-plain mt-4 w-full"
        disabled={job.isCancelling}
        onClick={cancel}
      >
        {job.isCancelling ? "Cancelling…" : "Cancel"}
      </button>
    </Card>
  );
}
