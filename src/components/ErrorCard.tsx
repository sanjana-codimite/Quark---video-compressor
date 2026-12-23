import { errorMessage } from "../lib/errors";
import type { AppError } from "../lib/types";
import { useJobStore } from "../stores/jobStore";
import { useVideoStore } from "../stores/videoStore";
import { Card, CopyButton, Notice } from "./Card";

/** An error message, with a way out when there is one. */
export function ErrorNotice({ error }: { error: AppError }) {
  const change = useVideoStore((state) => state.change);
  const side = error.code === "TargetTooSmall" ? error.suggestedResize : null;
  const resize = side
    ? { label: `Resize to ${side}p`, onClick: () => change({ resize: side }) }
    : undefined;
  return (
    <Notice tone="danger" action={resize}>
      {errorMessage(error)}
    </Notice>
  );
}

/** The last lines from FFmpeg, for reporting a problem. Other errors have none. */
export function CopyDetails({ error }: { error: AppError }) {
  if (error.code !== "EncodeFailed") {
    return null;
  }
  return <CopyButton label="Copy details" text={error.details} />;
}

/** Shown when a job failed. Changing a setting also puts it away. */
export function ErrorCard({ error }: { error: AppError }) {
  const retry = useJobStore((state) => state.retry);
  const browse = useVideoStore((state) => state.browse);
  // Trying again can't bring a missing file back.
  const isMissing = error.code === "FileNotFound";
  return (
    <Card role="alert" title="That didn't work">
      <ErrorNotice error={error} />
      <div className="mt-4 flex flex-col gap-2">
        <button type="button" className="button-main" onClick={isMissing ? browse : retry}>
          {isMissing ? "Choose video" : "Try again"}
        </button>
        <CopyDetails error={error} />
      </div>
    </Card>
  );
}
