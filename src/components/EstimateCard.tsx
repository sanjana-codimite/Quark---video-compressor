import { BYTES_PER_MB, formatSize, formatSizeRange } from "../lib/format";
import type { Loaded } from "../lib/hooks";
import type { JobSpec, MediaInfo, SizeEstimate } from "../lib/types";
import { useVideoStore } from "../stores/videoStore";
import { Card, Field } from "./Card";
import { CopyDetails, ErrorNotice } from "./ErrorCard";
import { Slider } from "./Slider";

interface EstimateCardProps {
  info: MediaInfo;
  /** `null` while something is still missing. */
  spec: JobSpec | null;
  estimate: Loaded<SizeEstimate>;
}

/** The size of the file that the current settings make, or the size it should have. */
export function EstimateCard({ info, spec, estimate }: EstimateCardProps) {
  const kind = spec?.kind;
  const isTarget = kind?.type === "video" && kind.rate.type === "targetSize";
  return (
    <Card>
      <h2 className="text-[13px] text-muted">{isTarget ? "Target size" : "Estimated size"}</h2>
      {isTarget ? (
        <TargetSize info={info} />
      ) : (
        <p
          aria-busy={estimate.isLoading}
          className={`font-semibold text-[32px] tabular-nums transition-opacity duration-150 ${
            estimate.isLoading ? "opacity-50" : ""
          }`}
        >
          {spec ? describeEstimate(estimate) : "–"}
        </p>
      )}
      <p className="text-muted">from {formatSize(info.sizeBytes)}</p>
      {estimate.error && (
        <div className="mt-2 flex flex-col items-start gap-2">
          <ErrorNotice error={estimate.error} />
          <CopyDetails error={estimate.error} />
        </div>
      )}
    </Card>
  );
}

function describeEstimate({ value, error }: Loaded<SizeEstimate>): string {
  if (error) {
    return "–";
  }
  return value ? formatSizeRange(value.lowBytes, value.highBytes) : "…";
}

function TargetSize({ info }: { info: MediaInfo }) {
  const targetMb = useVideoStore((state) => state.targetMb);
  const change = useVideoStore((state) => state.change);
  // Nobody wants a bigger file than the original.
  const largestMb = Math.max(1, Math.ceil(info.sizeBytes / BYTES_PER_MB));
  const choose = (megabytes: number) => {
    // This also ignores typed text that is not a number.
    if (megabytes > 0) {
      change({ targetMb: Math.min(megabytes, largestMb) });
    }
  };
  return (
    <>
      <div className="my-1 flex items-baseline gap-2 font-semibold text-[32px]">
        <Field
          label="Target size in MB"
          value={String(targetMb)}
          onCommit={(text) => choose(Number(text.replace(",", ".")))}
          className="w-36"
        />
        MB
      </div>
      <Slider
        label="Target size"
        value={targetMb}
        valueText={`${targetMb} MB`}
        min={1}
        max={largestMb}
        step={1}
        onChange={choose}
      />
    </>
  );
}
