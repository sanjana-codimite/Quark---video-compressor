import { useEffect, useState } from "react";
import { Card, CopyButton, Notice, Row, Select } from "../components/Card";
import { CODEC_NOTES, CODECS, QUALITIES, SPEEDS } from "../components/EncodeOptions";
import { Toggle } from "../components/Toggle";
import { appVersion, chooseFolder } from "../lib/api";
import { errorMessage } from "../lib/errors";
import { useSettingsStore } from "../stores/settingsStore";

/** The owner replaces "yourname" before the first release. */
const SOURCE_LINK = "https://github.com/yourname/quark";
const FFMPEG_VERSION = "9.1";

export function Settings() {
  const error = useSettingsStore((state) => state.error);
  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto flex max-w-[560px] flex-col gap-4">
        {error && <Notice tone="danger">{errorMessage(error)}</Notice>}
        <DefaultsCard />
        <FolderCard />
        <AboutCard />
      </div>
    </div>
  );
}

function DefaultsCard() {
  const { codec, preset, speed } = useSettingsStore((state) => state.settings);
  const update = useSettingsStore((state) => state.update);
  return (
    <Card title="Start with these settings">
      <p className="mb-3 text-[13px] text-muted">
        They apply to the next video you open. You can change them for each video.
      </p>
      <div className="flex flex-col gap-2">
        <Row label="File type">
          <Select
            label="File type"
            value={codec}
            choices={CODECS}
            onChange={(next) => update({ codec: next })}
            className="w-56"
          />
        </Row>
        <p className="text-[13px] text-muted">{CODEC_NOTES[codec]}</p>
        <Row label="Quality">
          <Select
            label="Quality"
            value={preset}
            choices={QUALITIES}
            onChange={(next) => update({ preset: next })}
            className="w-56"
          />
        </Row>
        <Row label="Speed">
          <Select
            label="Speed"
            value={speed}
            choices={SPEEDS}
            onChange={(next) => update({ speed: next })}
            className="w-56"
          />
        </Row>
      </div>
    </Card>
  );
}

function FolderCard() {
  const folder = useSettingsStore((state) => state.settings.outputFolder);
  const update = useSettingsStore((state) => state.update);
  const choose = async () => {
    const chosen = await chooseFolder();
    if (chosen) {
      await update({ outputFolder: chosen });
    }
  };
  return (
    <Card title="Save new files">
      <Toggle
        label="Next to the original video"
        isOn={folder === null}
        onChange={(isOn) => (isOn ? update({ outputFolder: null }) : choose())}
      />
      {folder && (
        <div className="flex items-center justify-between gap-3">
          <span title={folder} className="truncate text-muted">
            {folder}
          </span>
          <button type="button" className="button-plain shrink-0" onClick={choose}>
            Change folder
          </button>
        </div>
      )}
    </Card>
  );
}

function AboutCard() {
  const [version, setVersion] = useState("");
  useEffect(() => {
    appVersion().then(setVersion);
  }, []);
  return (
    <Card title="About">
      <Row label="Quark">{version}</Row>
      <Row label="FFmpeg">{FFMPEG_VERSION}</Row>
      <Row label="Licence">GPL-3.0-or-later</Row>
      <Row label="Source code">
        <span className="select-text truncate">{SOURCE_LINK}</span>
      </Row>
      <div className="mt-2 flex justify-end">
        <CopyButton label="Copy link" text={SOURCE_LINK} />
      </div>
    </Card>
  );
}
