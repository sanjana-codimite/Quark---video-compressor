import type { ComponentProps } from "react";

/**
 * Frosted glass for the four large areas only. Blur is slow, so everything
 * inside them uses `Card`.
 */
export function GlassPanel({ className = "", ...props }: ComponentProps<"div">) {
  return <div className={`glass ${className}`} {...props} />;
}
