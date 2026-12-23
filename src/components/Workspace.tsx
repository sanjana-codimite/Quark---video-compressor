import { FolderOpen } from "lucide-react";
import type { ReactNode } from "react";
import { chooseOutput, suggestOutput } from "../lib/api";
import { fileName, parentFolder } from "../lib/format";
import { useEstimate } from "../lib/hooks";
import type { JobSpec, MediaInfo, Purpose } from "../lib/types";
import { isRunning, useJobStore } from "../stores/jobStore";
import { useSettingsStore } from "../stores/settingsStore";
import { buildSpec, type Format, useVideoStore } from "../stores/videoStore";
import { Row } from "./Card";
import { PictureRows } from "./EncodeOptions";
import { ErrorCard } from "./ErrorCard";
import { EstimateCard } from "./EstimateCard";
import { ProgressCard } from "./ProgressCard";
import { Remarks } from "./Remarks";
import { ResultCard } from "./ResultCard";

interface WorkspaceProps {
  info: MediaInfo;
  purpose: Purpose;
  /** Settings of this screen, shown above the ones that all screens have. */
  rows?: ReactNode;
  /** Pictures and options for the left side. */
  children: ReactNode;
}

/** What the video screens share: the job and its settings are always on the right. */
export function Workspace({ info, purpose, rows, children }: WorkspaceProps) {
  const video = useVideoStore();
  const job = useJobStore((state) => state.job);
  const request = useJobStore((state) => state.request);
  const start = useJobStore((state) => state.start);
  const isBusy = isRunning(job);
  const spec = buildSpec(video, purpose);
  const estimate = useEstimate(spec, isBusy);

  // How a job ended is shown only on the screen that started it.
  const isOwn = request?.purpose === purpose;
  const hasEnded = isOwn && (job.status === "done" || job.status === "failed");
  const hasPicture = spec?.kind.type === "video" || spec?.kind.type === "remux";

  const showStatus = () => {
    if (isRunning(job)) {
      return <ProgressCard job={job} />;
    }
    if (isOwn && request && job.status === "done") {
      return <ResultCard job={job} request={request} info={info} />;
    }
    if (isOwn && job.status === "failed") {
      return <ErrorCard error={job.error} />;
    }
    return <EstimateCard info={info} spec={spec} estimate={estimate} />;
  };

  return (
    <div className="grid h-full grid-cols-[minmax(0,1fr)_320px] grid-rows-[minmax(0,1fr)] gap-4">
      <div className="flex min-h-0 flex-col gap-4">{children}</div>
      <div className="flex min-h-0 flex-col gap-4 overflow-y-auto">
        {showStatus()}
        <fieldset disabled={isBusy} className="card flex min-w-0 flex-col gap-2">
          <legend className="sr-only">Settings for the new file</legend>
          {rows}
          {hasPicture && <PictureRows info={info} />}
          <SaveRow info={info} spec={spec} purpose={purpose} />
          {spec && <Remarks info={info} spec={spec} purpose={purpose} />}
          {isOwn && job.status === "cancelled" && (
            <p role="status" className="text-[13px] text-muted">
              Cancelled. The unfinished file was removed.
            </p>
          )}
          {!isBusy && !hasEnded && (
            <button
              type="button"
              className="button-main mt-2"
              disabled={!spec}
              onClick={() => spec && start(spec, purpose)}
            >
              {actionName(purpose, video.format)}
            </button>
          )}
        </fieldset>
      </div>
    </div>
  );
}

function actionName(purpose: Purpose, format: Format): string {
  if (purpose === "compress") {
    return "Compress video";
  }
  if (purpose === "trim") {
    return "Trim video";
  }
  if (format === "gif") {
    return "Make GIF";
  }
  return format === "audio" ? "Extract audio" : "Convert video";
}

interface SaveRowProps {
  info: MediaInfo;
  spec: JobSpec | null;
  purpose: Purpose;
}

function SaveRow({ info, spec, purpose }: SaveRowProps) {
  const output = useVideoStore((state) => state.output);
  const change = useVideoStore((state) => state.change);
  const usualFolder = useSettingsStore((state) => state.settings.outputFolder);
  const folder = output ? parentFolder(output) : (usualFolder ?? parentFolder(info.path));

  const choose = async () => {
    if (!spec) {
      return;
    }
    const suggested = output ?? (await suggestOutput(spec.input, spec.kind, purpose));
    const chosen = await chooseOutput(suggested);
    if (chosen) {
      change({ output: chosen });
    }
  };

  return (
    <Row label="Save to">
      <button
        type="button"
        title={output ?? folder}
        aria-label={`Save to ${folder}`}
        disabled={!spec}
        onClick={choose}
        className="flex h-9 w-48 items-center gap-2 rounded-full bg-white/70 px-4 font-medium disabled:opacity-60"
      >
        <FolderOpen size={16} aria-hidden="true" className="shrink-0 text-muted" />
        <span className="truncate">{fileName(folder)}</span>
      </button>
    </Row>
  );
}
