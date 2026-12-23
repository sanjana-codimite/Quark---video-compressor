import { Card, Row, Select } from "../components/Card";
import { EncodeCards, QUALITIES } from "../components/EncodeOptions";
import { StillFrame } from "../components/Filmstrip";
import { Segmented } from "../components/Segmented";
import { Workspace } from "../components/Workspace";
import { useFrame } from "../lib/hooks";
import type { AudioFormat, MediaInfo } from "../lib/types";
import { isRunning, useJobStore } from "../stores/jobStore";
import { buildSpec, useVideoStore } from "../stores/videoStore";

const AUDIO_FORMATS: { value: AudioFormat; label: string }[] = [
  { value: "mp3", label: "MP3" },
  { value: "m4a", label: "M4A" },
  { value: "wav", label: "WAV" },
];

const AUDIO_NOTES: Record<AudioFormat, string> = {
  mp3: "Plays on every device.",
  m4a: "Sounds a little better than MP3, and plays on most devices.",
  wav: "Not compressed, so it is large. Best for editing.",
};

const GIF_WIDTHS = [320, 480, 640, 800].map((width) => ({
  value: String(width),
  label: `${width} px`,
}));

const GIF_RATES = [8, 12, 15, 24].map((fps) => ({ value: String(fps), label: `${fps} fps` }));

export function Convert({ info }: { info: MediaInfo }) {
  const video = useVideoStore();
  const isBusy = useJobStore((state) => isRunning(state.job));
  const startSec = video.trim?.startSec ?? 0;
  const endSec = video.trim?.endSec ?? info.durationSec;
  const frame = useFrame(info.path, (startSec + endSec) / 2);
  const isEncoded = buildSpec(video, "convert")?.kind.type === "video";

  const quality = (
    <Row label="Quality">
      <Select
        label="Quality"
        value={video.preset}
        choices={QUALITIES}
        onChange={(preset) => video.change({ preset })}
        className="w-48"
      />
    </Row>
  );
  return (
    <Workspace info={info} purpose="convert" rows={isEncoded && quality}>
      <Card className="flex min-h-0 flex-1">
        <StillFrame frame={frame} label="From the middle of the video" />
      </Card>
      <fieldset disabled={isBusy} className="min-w-0 shrink-0">
        <legend className="sr-only">Options for this file type</legend>
        <FormatOptions isEncoded={isEncoded} />
      </fieldset>
    </Workspace>
  );
}

function FormatOptions({ isEncoded }: { isEncoded: boolean }) {
  const format = useVideoStore((state) => state.format);
  if (format === "gif") {
    return <GifOptions />;
  }
  if (format === "audio") {
    return <AudioOptions />;
  }
  if (isEncoded) {
    return <EncodeCards hasCodec={format !== "webm"} />;
  }
  return (
    <Card title="Quick change">
      <p className="text-muted">
        Only the file type changes. The picture and the sound are copied, so this is fast and loses
        no quality. To make the video smaller, use Compress.
      </p>
    </Card>
  );
}

function GifOptions() {
  const gifWidth = useVideoStore((state) => state.gifWidth);
  const gifFps = useVideoStore((state) => state.gifFps);
  const change = useVideoStore((state) => state.change);
  return (
    <Card title="GIF">
      <Row label="Width">
        <Segmented
          label="Width"
          value={String(gifWidth)}
          choices={GIF_WIDTHS}
          onChange={(width) => change({ gifWidth: Number(width) })}
        />
      </Row>
      <Row label="Frame rate">
        <Segmented
          label="Frame rate"
          value={String(gifFps)}
          choices={GIF_RATES}
          onChange={(fps) => change({ gifFps: Number(fps) })}
        />
      </Row>
    </Card>
  );
}

function AudioOptions() {
  const audioFormat = useVideoStore((state) => state.audioFormat);
  const change = useVideoStore((state) => state.change);
  return (
    <Card title="Audio">
      <Segmented
        label="Audio format"
        value={audioFormat}
        choices={AUDIO_FORMATS}
        onChange={(next) => change({ audioFormat: next })}
      />
      <p className="mt-2 text-[13px] text-muted">{AUDIO_NOTES[audioFormat]}</p>
    </Card>
  );
}
