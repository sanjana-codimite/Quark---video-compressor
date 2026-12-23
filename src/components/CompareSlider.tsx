import { ChevronsLeftRight } from "lucide-react";
import { useState } from "react";
import type { PreviewImages } from "../lib/types";

interface CompareSliderProps {
  images: PreviewImages;
  /** Width divided by height. Both pictures are shown at the same size. */
  ratio: number;
  /** With a target size, the real video spends its bits a little differently. */
  isApproximate: boolean;
}

const LABEL = "pointer-events-none absolute top-3 rounded-full bg-ink/70 px-3 py-1 text-[13px]";

/** The same frame before and after, with a line between them that can be dragged. */
export function CompareSlider({ images, ratio, isApproximate }: CompareSliderProps) {
  const [position, setPosition] = useState(50);
  return (
    <div className="flex size-full items-center justify-center [container-type:size]">
      <div
        className="relative overflow-hidden rounded-xl text-white"
        style={{ aspectRatio: ratio, width: `min(100cqw, ${ratio * 100}cqh)` }}
      >
        <img
          src={images.compressed}
          alt="After"
          draggable={false}
          className="absolute inset-0 size-full"
        />
        <img
          src={images.original}
          alt="Before"
          draggable={false}
          className="absolute inset-0 size-full"
          style={{ clipPath: `inset(0 ${100 - position}% 0 0)` }}
        />
        <input
          type="range"
          aria-label="Line between before and after"
          aria-valuetext={`${position}% before, ${100 - position}% after`}
          min={0}
          max={100}
          value={position}
          onChange={(event) => setPosition(event.target.valueAsNumber)}
          className="cover-range peer"
        />
        <span className={`${LABEL} left-3`}>Before</span>
        <span className={`${LABEL} right-3`}>{isApproximate ? "After, approximate" : "After"}</span>
        <div
          style={{ left: `${position}%` }}
          className="pointer-events-none absolute inset-y-0 w-0.5 -translate-x-1/2 bg-white peer-focus-visible:[&>span]:outline-3"
        >
          <span className="absolute top-1/2 left-1/2 grid size-10 -translate-1/2 place-items-center rounded-full bg-white text-ink shadow-md outline-accent">
            <ChevronsLeftRight size={20} aria-hidden="true" />
          </span>
        </div>
      </div>
    </div>
  );
}
