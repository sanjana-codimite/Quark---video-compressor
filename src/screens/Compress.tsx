import { useState } from "react";
import { Card } from "../components/Card";
import { CompareSlider } from "../components/CompareSlider";
import { EncodeCards } from "../components/EncodeOptions";
import { CopyDetails } from "../components/ErrorCard";
import { EmptyPicture } from "../components/Filmstrip";
import { Slider } from "../components/Slider";
import { Workspace } from "../components/Workspace";
import { formatTime } from "../lib/format";
import { usePreview } from "../lib/hooks";
import type { MediaInfo } from "../lib/types";
import { isRunning, useJobStore } from "../stores/jobStore";
import { buildSpec, useVideoStore } from "../stores/videoStore";

export function Compress({ info }: { info: MediaInfo }) {
  const video = useVideoStore();
  const isBusy = useJobStore((state) => isRunning(state.job));

  const startSec = video.trim?.startSec ?? 0;
  const endSec = video.trim?.endSec ?? info.durationSec;
  const [chosenSec, setChosenSec] = useState((startSec + endSec) / 2);
  const seconds = Math.min(Math.max(chosenSec, startSec), endSec);
  const preview = usePreview(buildSpec(video, "compress"), seconds, isBusy);

  // Without a text, the preview is on its way.
  const missing = preview.error ? "There is no preview for these settings." : "";
  return (
    <Workspace info={info} purpose="compress">
      <Card className="flex min-h-0 flex-1 flex-col gap-3">
        <div
          aria-busy={preview.isLoading}
          className={`flex min-h-0 flex-1 transition-opacity duration-150 ${
            preview.isLoading && !isBusy ? "opacity-60" : ""
          }`}
        >
          {preview.value ? (
            <CompareSlider
              images={preview.value}
              ratio={info.video.width / info.video.height}
              isApproximate={video.mode === "targetSize"}
            />
          ) : (
            <EmptyPicture text={isBusy ? "The preview is back when this is done." : missing}>
              {preview.error && <CopyDetails error={preview.error} />}
            </EmptyPicture>
          )}
        </div>
        <div className="flex items-center gap-4 text-muted tabular-nums">
          <Slider
            label="Moment to compare"
            value={seconds}
            valueText={formatTime(seconds)}
            min={startSec}
            max={endSec}
            step={0.1}
            onChange={setChosenSec}
            disabled={isBusy}
          />
          {formatTime(seconds)}
        </div>
      </Card>
      <fieldset disabled={isBusy} className="min-w-0 shrink-0">
        <legend className="sr-only">File type and speed</legend>
        <EncodeCards />
      </fieldset>
    </Workspace>
  );
}
