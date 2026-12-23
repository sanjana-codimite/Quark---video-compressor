import { useEffect, useRef, useState } from "react";
import { DropZone } from "./components/DropZone";
import { GlassPanel } from "./components/GlassPanel";
import { PresetBar } from "./components/PresetBar";
import { type Screen, SideRail } from "./components/SideRail";
import { TitleBar } from "./components/TitleBar";
import { destroyWindow, onFileDrag, onWindowClose } from "./lib/api";
import { Compress } from "./screens/Compress";
import { Convert } from "./screens/Convert";
import { Settings } from "./screens/Settings";
import { Trim } from "./screens/Trim";
import { isRunning, useJobStore, whenStopped } from "./stores/jobStore";
import { useSettingsStore } from "./stores/settingsStore";
import { useVideoStore } from "./stores/videoStore";

const VIDEO_SCREENS = { compress: Compress, trim: Trim, convert: Convert };

/** How long closing waits for FFmpeg to stop and its unfinished file to be deleted. */
const STOP_TIMEOUT_MS = 8000;

export function App() {
  const [screen, setScreen] = useState<Screen>("compress");
  const [isDragging, setIsDragging] = useState(false);
  const [wantsToClose, setWantsToClose] = useState(false);
  const isBusy = useJobStore((state) => isRunning(state.job));

  useEffect(() => {
    useSettingsStore.getState().load();
  }, []);

  useEffect(() => {
    const listening = onFileDrag((drag) => {
      const canOpen = !isRunning(useJobStore.getState().job);
      setIsDragging(canOpen && drag.type === "over");
      if (canOpen && drag.type === "drop") {
        setScreen((current) => (current === "settings" ? "compress" : current));
        useVideoStore.getState().open(drag.path);
      }
    });
    return () => {
      listening.then((stop) => stop());
    };
  }, []);

  useEffect(() => {
    const listening = onWindowClose(() => {
      const mayClose = !isRunning(useJobStore.getState().job);
      setWantsToClose(!mayClose);
      return mayClose;
    });
    return () => {
      listening.then((stop) => stop());
    };
  }, []);

  // A job that ends by itself settles the question. Otherwise the dialog would
  // come back with the next job.
  useEffect(() => {
    if (!isBusy) {
      setWantsToClose(false);
    }
  }, [isBusy]);

  return (
    <div className="flex h-screen flex-col gap-4 p-4 text-[15px]">
      <TitleBar />
      <div className="flex min-h-0 flex-1 gap-4">
        <SideRail screen={screen} onChange={setScreen} />
        <GlassPanel
          className={`min-w-0 flex-1 rounded-panel p-5 outline-accent ${
            isDragging ? "outline-2" : ""
          }`}
        >
          <main className="h-full">
            <MainPanel screen={screen} isDragging={isDragging} />
          </main>
        </GlassPanel>
      </div>
      {screen !== "settings" && <PresetBar purpose={screen} />}
      {wantsToClose && isBusy && <CloseDialog onStay={() => setWantsToClose(false)} />}
    </div>
  );
}

function MainPanel({ screen, isDragging }: { screen: Screen; isDragging: boolean }) {
  const status = useVideoStore((state) => state.status);
  const info = useVideoStore((state) => state.info);
  if (screen === "settings") {
    return <Settings />;
  }
  if (status === "reading") {
    return <Skeleton />;
  }
  if (!info) {
    return <DropZone isActive={isDragging} />;
  }
  const VideoScreen = VIDEO_SCREENS[screen];
  return <VideoScreen info={info} />;
}

/** The outlines of the cards, while a video is being read. */
function Skeleton() {
  return (
    <div
      role="status"
      aria-label="Reading the video"
      className="grid h-full animate-pulse grid-cols-[minmax(0,1fr)_320px] grid-rows-[1fr_140px] gap-4"
    >
      <div className="card" />
      <div className="card" />
      <div className="card" />
      <div className="card" />
    </div>
  );
}

/** Asks before closing the app stops a running job. */
function CloseDialog({ onStay }: { onStay: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [isStopping, setIsStopping] = useState(false);

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  const stopAndClose = async () => {
    setIsStopping(true);
    useJobStore.getState().cancel();
    await whenStopped(STOP_TIMEOUT_MS);
    await destroyWindow();
  };

  return (
    <dialog
      ref={dialog}
      aria-labelledby="close-title"
      onClose={onStay}
      className="m-auto w-[420px] rounded-card bg-white p-6 text-ink backdrop:bg-ink/30"
    >
      <h2 id="close-title" className="mb-2 font-semibold text-[18px]">
        Stop and close Quark?
      </h2>
      <p>A video is still being processed. The unfinished file will be deleted.</p>
      <div className="mt-5 flex justify-end gap-2">
        <button type="button" className="button-plain" disabled={isStopping} onClick={stopAndClose}>
          {isStopping ? "Stopping…" : "Stop and close"}
        </button>
        <button type="button" className="button-main" disabled={isStopping} onClick={onStay}>
          Keep going
        </button>
      </div>
    </dialog>
  );
}
