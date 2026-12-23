import { Card, Field, Row, Select } from "../components/Card";
import { CodecSelect, SpeedSelect, useQuality } from "../components/EncodeOptions";
import { Filmstrip, StillFrame } from "../components/Filmstrip";
import { Workspace } from "../components/Workspace";
import { formatExactTime, parseTime } from "../lib/format";
import { useFilmstrip, useFrame } from "../lib/hooks";
import type { MediaInfo } from "../lib/types";
import { isRunning, useJobStore } from "../stores/jobStore";
import { usedSec, useVideoStore } from "../stores/videoStore";

/** Rust needs a tenth of a second. A little more is safe from rounding. */
const SHORTEST_SEC = 0.2;

const MODE_NOTES = {
  exact: "Cuts exactly at these times, and saves the video with the settings on the right.",
  quick: "Starts at the nearest earlier cut point, so you may get a few extra seconds.",
};

export function Trim({ info }: { info: MediaInfo }) {
  const { durationSec } = info;
  const trim = useVideoStore((state) => state.trim);
  const trimMode = useVideoStore((state) => state.trimMode);
  const change = useVideoStore((state) => state.change);
  const isBusy = useJobStore((state) => isRunning(state.job));

  const startSec = trim?.startSec ?? 0;
  const endSec = trim?.endSec ?? durationSec;
  const pictures = useFilmstrip(info.path);
  const firstFrame = useFrame(info.path, startSec);
  const lastFrame = useFrame(info.path, endSec);

  const select = (start: number, end: number) => {
    const isWhole = start <= 0 && end >= durationSec;
    change({ trim: isWhole ? null : { startSec: start, endSec: end } });
  };
  const moveStart = (seconds: number) =>
    select(Math.max(0, Math.min(seconds, endSec - SHORTEST_SEC)), endSec);
  const moveEnd = (seconds: number) =>
    select(startSec, Math.min(durationSec, Math.max(seconds, startSec + SHORTEST_SEC)));

  return (
    <Workspace info={info} purpose="trim" rows={trimMode === "exact" && <EncodeRows />}>
      <Card className="flex min-h-0 flex-1 gap-4">
        <StillFrame frame={firstFrame} label="Starts here" />
        <StillFrame frame={lastFrame} label="Ends here" />
      </Card>
      <Card className="shrink-0">
        <fieldset disabled={isBusy} className="flex min-w-0 flex-col gap-4">
          <legend className="sr-only">Part to keep</legend>
          <Filmstrip
            pictures={pictures.value}
            durationSec={durationSec}
            startSec={startSec}
            endSec={endSec}
            onStart={moveStart}
            onEnd={moveEnd}
          />
          <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
            <TimeField label="Start" seconds={startSec} onChange={moveStart} />
            <TimeField label="End" seconds={endSec} onChange={moveEnd} />
            <Row label="Length">
              <span className="font-medium tabular-nums">
                {formatExactTime(usedSec(trim, info))}
              </span>
            </Row>
          </div>
          <p className="text-[13px] text-muted">
            {trim ? MODE_NOTES[trimMode] : "Drag the green handles to choose the part to keep."}
          </p>
        </fieldset>
      </Card>
    </Workspace>
  );
}

interface TimeFieldProps {
  label: string;
  seconds: number;
  onChange: (seconds: number) => void;
}

function TimeField({ label, seconds, onChange }: TimeFieldProps) {
  const read = (text: string) => {
    const typed = parseTime(text);
    if (typed !== null) {
      onChange(typed);
    }
  };
  return (
    <Row label={label}>
      <Field
        label={`${label} time`}
        value={formatExactTime(seconds)}
        onCommit={read}
        className="h-9 w-32 font-medium"
      />
    </Row>
  );
}

/** An exact trim encodes the video again, so it needs the same choices as compressing. */
function EncodeRows() {
  const quality = useQuality();
  return (
    <>
      <Row label="File type">
        <CodecSelect className="w-48" />
      </Row>
      <Row label="Quality">
        <Select {...quality} className="w-48" />
      </Row>
      <Row label="Speed">
        <SpeedSelect className="w-48" />
      </Row>
    </>
  );
}
