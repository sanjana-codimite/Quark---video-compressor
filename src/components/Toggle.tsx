interface ToggleProps {
  label: string;
  isOn: boolean;
  onChange: (isOn: boolean) => void;
}

/** An on/off switch with its name beside it. */
export function Toggle({ label, isOn, onChange }: ToggleProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={isOn}
      onClick={() => onChange(!isOn)}
      className="flex min-h-11 w-full items-center justify-between gap-3 text-left"
    >
      <span>{label}</span>
      <span
        aria-hidden="true"
        className={`flex h-7 w-12 shrink-0 items-center rounded-full p-1 transition-colors duration-150 ${
          isOn ? "bg-accent" : "bg-ink/30"
        }`}
      >
        <span
          className={`size-5 rounded-full bg-white transition-transform duration-150 ${
            isOn ? "translate-x-5" : ""
          }`}
        />
      </span>
    </button>
  );
}
