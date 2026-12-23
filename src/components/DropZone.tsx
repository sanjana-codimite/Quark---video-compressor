import { Film } from "lucide-react";
import { errorMessage } from "../lib/errors";
import { useVideoStore } from "../stores/videoStore";
import { Notice } from "./Card";

/** Shown until there is a video. The whole window accepts files, not only this area. */
export function DropZone({ isActive }: { isActive: boolean }) {
  const error = useVideoStore((state) => state.error);
  const browse = useVideoStore((state) => state.browse);
  return (
    <div
      className={`flex h-full flex-col items-center justify-center gap-4 rounded-card border-2 border-dashed transition-colors duration-150 ${
        isActive ? "border-accent bg-white/50" : "border-ink/25"
      }`}
    >
      <Film size={40} aria-hidden="true" className="text-muted" />
      <h2 className="font-semibold text-[18px]">Drop a video here</h2>
      {error ? (
        <div role="alert">
          <Notice tone="danger">{errorMessage(error)}</Notice>
        </div>
      ) : (
        <p className="text-muted">It stays on this computer. Nothing is uploaded.</p>
      )}
      <button type="button" className="button-main" onClick={browse}>
        Choose video
      </button>
    </div>
  );
}
