import { useId } from "react";
import type { Choice } from "./Card";

interface SegmentedProps<T extends string> {
  label: string;
  value: T;
  choices: Choice<T>[];
  onChange: (value: T) => void;
  disabled?: boolean;
}

/** A row of pills. Real radio buttons underneath give it the keyboard for free. */
export function Segmented<T extends string>(props: SegmentedProps<T>) {
  const { label, value, choices, onChange, disabled } = props;
  const name = useId();
  return (
    <fieldset disabled={disabled} className="flex min-w-0 flex-wrap gap-1">
      <legend className="sr-only">{label}</legend>
      {choices.map((choice) => (
        <label key={choice.value} className="relative">
          <input
            type="radio"
            name={name}
            value={choice.value}
            checked={choice.value === value}
            disabled={choice.disabled}
            onChange={() => onChange(choice.value)}
            className="peer sr-only"
          />
          <span
            className={`block rounded-full px-5 py-2.5 font-medium transition-colors duration-150 peer-focus-visible:outline-2 peer-focus-visible:outline-accent peer-focus-visible:outline-offset-2 peer-disabled:opacity-50 ${
              choice.value === value
                ? "bg-white text-ink shadow-sm"
                : "text-muted peer-enabled:hover:bg-white/50"
            }`}
          >
            {choice.label}
          </span>
        </label>
      ))}
    </fieldset>
  );
}
