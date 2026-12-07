import type { ReactNode } from "react";
import { clsx } from "clsx";

type BadgeTone = "neutral" | "accent" | "teal" | "amber" | "rose";

type BadgeProps = {
  children: ReactNode;
  tone?: BadgeTone;
  className?: string;
};

const toneClass: Record<BadgeTone, string> = {
  neutral: "text-[color:var(--cliply-muted)]",
  accent: "text-[color:var(--cliply-accent-on-soft)]",
  teal: "text-[color:var(--cliply-success)]",
  amber: "text-[color:var(--cliply-warning)]",
  rose: "text-[color:var(--cliply-danger)]",
};

export function Badge({ children, tone = "neutral", className }: BadgeProps) {
  return (
    <span
      data-tone={tone}
      className={clsx(
        "cliply-badge inline-flex items-center text-[11.5px] font-medium",
        toneClass[tone],
        className,
      )}
    >
      {children}
    </span>
  );
}
