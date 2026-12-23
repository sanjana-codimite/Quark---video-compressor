interface SliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  /** The value as a person would say it, for screen readers. */
  valueText: string;
  onChange: (value: number) => void;
  disabled?: boolean;
}

export function Slider({ label, valueText, onChange, ...input }: SliderProps) {
  return (
    <input
      type="range"
      aria-label={label}
      aria-valuetext={valueText}
      onChange={(event) => onChange(event.target.valueAsNumber)}
      className="h-6 w-full accent-accent disabled:opacity-50"
      {...input}
    />
  );
}
