import { ArrowLeftRight, Minimize2, Scissors, Settings } from "lucide-react";
import type { Purpose } from "../lib/types";
import { GlassPanel } from "./GlassPanel";

export type Screen = Purpose | "settings";

const ITEMS = [
  { screen: "compress", label: "Compress", Icon: Minimize2 },
  { screen: "trim", label: "Trim", Icon: Scissors },
  { screen: "convert", label: "Convert", Icon: ArrowLeftRight },
  { screen: "settings", label: "Settings", Icon: Settings },
] as const;

interface SideRailProps {
  screen: Screen;
  onChange: (screen: Screen) => void;
}

export function SideRail({ screen, onChange }: SideRailProps) {
  return (
    <GlassPanel className="shrink-0 rounded-full p-2.5">
      <nav aria-label="Screens" className="flex h-full flex-col gap-2">
        {ITEMS.map((item) => {
          const isActive = item.screen === screen;
          return (
            <button
              key={item.screen}
              type="button"
              title={item.label}
              aria-label={item.label}
              aria-current={isActive ? "page" : undefined}
              onClick={() => onChange(item.screen)}
              className={`grid size-11 place-items-center rounded-full transition-colors duration-150 last:mt-auto ${
                isActive ? "bg-white text-ink shadow-sm" : "text-muted hover:bg-white/50"
              }`}
            >
              <item.Icon size={20} aria-hidden="true" />
            </button>
          );
        })}
      </nav>
    </GlassPanel>
  );
}
