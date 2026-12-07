import { clsx } from "clsx";

type ShortcutKeyProps = {
  keys: string[];
  compact?: boolean;
  tone?: "default" | "onPrimary";
};

export function ShortcutKey({ keys, compact, tone = "default" }: ShortcutKeyProps) {
  return (
    <span className="inline-flex shrink-0 items-center gap-0.5 whitespace-nowrap align-middle">
      {keys.map((key, index) => (
        <span key={`${key}-${index}`} className="inline-flex shrink-0 items-center gap-0.5">
          {index > 0 ? (
            <span className={clsx("text-[10.5px]", tone === "onPrimary" ? "opacity-60" : "text-[color:var(--cliply-muted)]")}>+</span>
          ) : null}
          <kbd
            className={clsx(
              "cliply-code-font inline-flex min-w-4 shrink-0 items-center justify-center rounded-[4px] px-1",
              compact ? "h-4 text-[10px]" : "h-5 text-[11px]",
              tone === "onPrimary"
                ? "opacity-75"
                : "border border-[color:var(--cliply-border)] bg-[color:var(--cliply-muted-bg)] text-[color:var(--cliply-text-secondary)]",
            )}
          >
            {key}
          </kbd>
        </span>
      ))}
    </span>
  );
}
