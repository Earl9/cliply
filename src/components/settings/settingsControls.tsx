import type { ReactNode } from "react";
import type { LucideIcon } from "lucide-react";

type SectionIcon = LucideIcon;

export function SettingSection({
  icon: Icon,
  title,
  children,
}: {
  icon: SectionIcon;
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="rounded-[8px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] p-4">
      <div className="mb-3 flex items-center gap-2 text-[12.5px] font-medium text-[color:var(--cliply-text)]">
        <Icon className="size-[15px] text-[color:var(--cliply-muted)]" strokeWidth={1.75} />
        {title}
      </div>
      <div className="grid gap-2.5">{children}</div>
    </section>
  );
}

export function ToggleRow({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="flex h-8 cursor-pointer items-center justify-between gap-3 text-[13px] text-[color:var(--cliply-body-text)]">
      <span>{label}</span>
      <span className="relative inline-flex h-[18px] w-8 shrink-0 items-center">
        <input
          type="checkbox"
          checked={checked}
          onChange={(event) => onChange(event.target.checked)}
          className="peer sr-only"
        />
        <span
          aria-hidden="true"
          className="absolute inset-0 rounded-full bg-[color:var(--cliply-border-strong)] transition-colors duration-150 ease-out peer-checked:bg-[color:var(--cliply-primary)] peer-focus-visible:outline peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-[color:var(--cliply-accent)]"
        />
        <span
          aria-hidden="true"
          className="absolute left-[3px] size-3 rounded-full bg-white shadow-xs transition-transform duration-150 ease-out peer-checked:translate-x-[14px]"
        />
      </span>
    </label>
  );
}

export function TextInput({
  label,
  value,
  placeholder,
  type = "text",
  onChange,
  onBlur,
}: {
  label: string;
  value: string;
  placeholder?: string;
  type?: "text" | "password";
  onChange: (value: string) => void;
  onBlur?: () => void;
}) {
  return (
    <label className="grid min-w-0 gap-1.5 text-[12px] font-medium text-[color:var(--cliply-muted)]">
      {label}
      <input
        type={type}
        value={value}
        placeholder={placeholder}
        onChange={(event) => onChange(event.target.value)}
        onBlur={onBlur}
        className="h-8 w-full min-w-0 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-2.5 text-[13px] text-[color:var(--cliply-text)] outline-none placeholder:text-[color:var(--cliply-placeholder)] focus:border-[color:var(--cliply-focus-border)] focus:shadow-[0_0_0_2px_var(--cliply-focus-ring)] disabled:cursor-not-allowed disabled:border-[color:var(--cliply-disabled-border)] disabled:bg-[color:var(--cliply-disabled-bg)] disabled:text-[color:var(--cliply-disabled-text)]"
      />
    </label>
  );
}

export function NumberRow({
  label,
  value,
  min,
  max,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
}) {
  return (
    <label className="flex items-center justify-between gap-3 text-[13px] text-[color:var(--cliply-body-text)]">
      <span>{label}</span>
      <input
        type="number"
        min={min}
        max={max}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        className="h-8 w-24 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-2.5 text-right text-[13px] tabular-nums text-[color:var(--cliply-text)] outline-none placeholder:text-[color:var(--cliply-placeholder)] focus:border-[color:var(--cliply-focus-border)] focus:shadow-[0_0_0_2px_var(--cliply-focus-ring)] disabled:cursor-not-allowed disabled:border-[color:var(--cliply-disabled-border)] disabled:bg-[color:var(--cliply-disabled-bg)] disabled:text-[color:var(--cliply-disabled-text)]"
      />
    </label>
  );
}

export function ShortcutRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-2 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-surface-subtle)] px-3 py-2 text-[12.5px] text-[color:var(--cliply-body-text)]">
      <span>{label}</span>
      <kbd className="cliply-code-font rounded-[4px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-1.5 py-0.5 text-[11px] text-[color:var(--cliply-text)]">
        {value}
      </kbd>
    </div>
  );
}

export function DiagnosticStat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-surface-subtle)] px-3 py-2">
      <div className="text-[11px] text-[color:var(--cliply-muted)]">{label}</div>
      <div className="mt-0.5 truncate text-[12.5px] font-medium tabular-nums text-[color:var(--cliply-text)]">
        {value}
      </div>
    </div>
  );
}

export function SyncStat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-surface-subtle)] px-3 py-2">
      <div className="text-[11px] text-[color:var(--cliply-muted)]">{label}</div>
      <div className="mt-0.5 truncate text-[12.5px] font-medium tabular-nums text-[color:var(--cliply-text)]">
        {value}
      </div>
    </div>
  );
}

export function DebugPathRow({ label, value }: { label: string; value?: string | null }) {
  return (
    <div className="rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-surface-subtle)] px-3 py-2">
      <div className="text-[11px] text-[color:var(--cliply-muted)]">{label}</div>
      <div className="cliply-code-font mt-0.5 cursor-text select-text break-all text-[12px] text-[color:var(--cliply-text)]">
        {value || "正在读取…"}
      </div>
    </div>
  );
}
