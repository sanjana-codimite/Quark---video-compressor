import { Check, ChevronDown, Copy, Info, TriangleAlert } from "lucide-react";
import { type ReactNode, useState } from "react";
import { copyText } from "../lib/api";

interface CardProps {
  title?: string;
  children: ReactNode;
  className?: string;
  /** For cards that appear by themselves, so that screen readers mention them. */
  role?: "status" | "alert";
}

export function Card({ title, children, className = "", role }: CardProps) {
  return (
    <section role={role} className={`card ${className}`}>
      {title && <h2 className="mb-2 font-semibold text-[18px]">{title}</h2>}
      {children}
    </section>
  );
}

/** A setting inside a card: the name on the left, the control on the right. */
export function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-9 items-center justify-between gap-3">
      <span className="shrink-0 text-[13px] text-muted">{label}</span>
      {children}
    </div>
  );
}

export interface Choice<T extends string> {
  value: T;
  label: string;
  disabled?: boolean;
}

interface SelectProps<T extends string> {
  label: string;
  value: T;
  choices: Choice<T>[];
  onChange: (value: T) => void;
  className?: string;
}

export function Select<T extends string>(props: SelectProps<T>) {
  const { label, value, choices, onChange, className = "" } = props;
  return (
    <div className={`relative ${className}`}>
      <select
        aria-label={label}
        value={value}
        onChange={(event) => onChange(event.target.value as T)}
        className="h-9 w-full appearance-none rounded-full bg-white/70 pr-9 pl-4 font-medium disabled:opacity-60"
      >
        {choices.map((choice) => (
          <option key={choice.value} value={choice.value} disabled={choice.disabled}>
            {choice.label}
          </option>
        ))}
      </select>
      <ChevronDown
        size={16}
        aria-hidden="true"
        className="pointer-events-none absolute top-2.5 right-3 text-muted"
      />
    </div>
  );
}

interface FieldProps {
  label: string;
  /** The current value, as text. */
  value: string;
  /** Gets what the user typed. Ignoring it brings the current value back. */
  onCommit: (text: string) => void;
  className?: string;
}

/** A text box that reports only finished input: on Enter, or when the user leaves it. */
export function Field({ label, value, onCommit, className = "" }: FieldProps) {
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft !== null) {
      setDraft(null);
      onCommit(draft);
    }
  };
  return (
    <input
      type="text"
      aria-label={label}
      value={draft ?? value}
      onChange={(event) => setDraft(event.target.value)}
      onFocus={(event) => event.target.select()}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          commit();
        } else if (event.key === "Escape") {
          setDraft(null);
        }
      }}
      className={`min-w-0 rounded-full bg-white/70 px-4 text-center tabular-nums disabled:opacity-60 ${className}`}
    />
  );
}

interface NoticeProps {
  tone?: "info" | "warning" | "danger";
  children: ReactNode;
  action?: { label: string; onClick: () => void };
}

const NOTICE_COLORS = { info: "text-muted", warning: "text-warning", danger: "text-danger" };

/** A short remark with an icon, and sometimes a way to act on it. */
export function Notice({ tone = "info", children, action }: NoticeProps) {
  const Icon = tone === "info" ? Info : TriangleAlert;
  return (
    <div className={`flex gap-2 text-[13px] ${NOTICE_COLORS[tone]}`}>
      <Icon size={16} aria-hidden="true" className="mt-0.5 shrink-0" />
      <p>
        {children}
        {action && (
          <button
            type="button"
            onClick={action.onClick}
            className="ml-1.5 font-semibold text-accent underline"
          >
            {action.label}
          </button>
        )}
      </p>
    </div>
  );
}

/** Copies a text, and says so for a moment. */
export function CopyButton({ label, text }: { label: string; text: string }) {
  const [isCopied, setIsCopied] = useState(false);
  const Icon = isCopied ? Check : Copy;
  const copy = async () => {
    await copyText(text);
    setIsCopied(true);
    setTimeout(() => setIsCopied(false), 2000);
  };
  return (
    <button type="button" className="button-plain" onClick={copy}>
      <Icon size={16} aria-hidden="true" />
      {isCopied ? "Copied" : label}
    </button>
  );
}
