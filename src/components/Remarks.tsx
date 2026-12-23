import { formatTime } from "../lib/format";
import type { JobSpec, MediaInfo, MediaWarning, Purpose } from "../lib/types";
import { usedSec, useVideoStore } from "../stores/videoStore";
import { Notice } from "./Card";

/** The same limit as in src-tauri/core/src/domain/job.rs. */
const MAX_GIF_SEC = 15;

interface RemarksProps {
  info: MediaInfo;
  spec: JobSpec;
  purpose: Purpose;
}

/** What the user should know about the current settings before starting. */
export function Remarks({ info, spec, purpose }: RemarksProps) {
  const change = useVideoStore((state) => state.change);
  const { kind, trim } = spec;
  const has = (warning: MediaWarning) => info.warnings.includes(warning);

  const isEncoded = kind.type === "video";
  const container = kind.type === "video" || kind.type === "remux" ? kind.container : null;
  const isHdr = info.video.hdr !== "none";
  const pickMkv = () => change(purpose === "convert" ? { format: "mkv" } : { container: "mkv" });

  return (
    <>
      {trim && purpose !== "trim" && (
        <Notice action={{ label: "Use all of it", onClick: () => change({ trim: null }) }}>
          Only {formatTime(trim.startSec)} to {formatTime(trim.endSec)} of the video is used.
        </Notice>
      )}
      {kind.type === "gif" && usedSec(trim, info) > MAX_GIF_SEC && (
        <Notice>
          A GIF can be {MAX_GIF_SEC} seconds long, so only the first {MAX_GIF_SEC} are used. Choose
          another part on the Trim screen.
        </Notice>
      )}
      {purpose === "convert" && info.audio.length === 0 && (
        <Notice>This video has no sound, so there is no audio to extract.</Notice>
      )}
      {has("alreadyCompressed") && purpose === "compress" && (
        <Notice tone="warning">
          This video is already heavily compressed. A new file may save little and look worse.
        </Notice>
      )}
      {has("dolbyVision") && isEncoded && (
        <Notice tone="warning">
          This video uses Dolby Vision. That part gets lost, so colours can look different.
        </Notice>
      )}
      {isHdr && kind.type === "gif" && (
        <Notice tone="warning">This HDR video gets standard colours, because GIF has no HDR.</Notice>
      )}
      {isHdr && kind.type === "video" && kind.codec === "h264" && (
        <Notice
          tone="warning"
          action={{ label: "Keep HDR", onClick: () => change({ codec: "h265" }) }}
        >
          "Plays everywhere" has no HDR, so this video gets standard colours.
        </Notice>
      )}
      {has("imageSubtitles") && (container === "mp4" || container === "webm") && (
        <Notice tone="warning" action={{ label: "Use MKV", onClick: pickMkv }}>
          {container === "mp4" ? "MP4" : "WebM"} can't hold all subtitles of this video.
        </Notice>
      )}
      {container === "mkv" && purpose !== "convert" && (
        <Notice action={{ label: "Use MP4", onClick: () => change({ container: "mp4" }) }}>
          The new file is an MKV, which keeps all subtitles.
        </Notice>
      )}
      {has("interlaced") && isEncoded && (
        <Notice>This is an interlaced recording. Quark smooths it for modern screens.</Notice>
      )}
    </>
  );
}
