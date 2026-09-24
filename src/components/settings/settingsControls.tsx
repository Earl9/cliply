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
    <section className="rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] p-3.5">
      <div className="mb-3 flex items-center gap-2 text-[13px] font-medium text-[color:var(--cliply-text)]">
        <Icon className="size-4 text-[color:var(--cliply-muted)]" />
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
    <label className="flex h-8 cursor-pointer items-center justify-between gap-3 text-[13px] font-medium text-[color:var(--cliply-muted)]">
      {label}
      <span className="relative inline-flex h-[18px] w-8 shrink-0 items-center">
        <input
          type="checkbox"
          checked={checked}
          onChange={(event) => onChange(event.target.checked)}
          className="peer sr-only"
        />
        <span
          aria-hidden="true"
          className="absolute inset-0 rounded-full bg-[color:var(--cliply-border-strong)] transition-colors duration-150 ease-out peer-checked:bg-[color:var(--cliply-accent)] peer-focus-visible:outline peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-[color:var(--cliply-accent)]"
        />
        <span
          aria-hidden="true"
          className="absolute left-[3px] size-3 rounded-full bg-white shadow-sm transition-transform duration-150 ease-out peer-checked:translate-x-[14px]"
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
    <label className="grid min-w-0 gap-1 text-xs font-medium text-[color:var(--cliply-muted)]">
      {label}
      <input
        type={type}
        value={value}
        placeholder={placeholder}
        onChange={(event) => onChange(event.target.value)}
        onBlur={onBlur}
        className="h-8 w-full min-w-0 rounded-[5px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-2.5 text-[13px] text-[color:var(--cliply-text)] outline-none placeholder:text-[color:var(--cliply-placeholder)] focus:border-[color:var(--cliply-accent)] focus:shadow-[0_0_0_4px_var(--cliply-focus-ring)] disabled:cursor-not-allowed disabled:border-[color:var(--cliply-disabled-border)] disabled:bg-[color:var(--cliply-disabled-bg)] disabled:text-[color:var(--cliply-disabled-text)]"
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
    <label className="flex items-center justify-between gap-3 text-[13px] text-[color:var(--cliply-muted)]">
      {label}
      <input
        type="number"
        min={min}
        max={max}
        value={value}
        onChange={(event) => onChange(Number(event.target.value))}
        className="h-8 w-24 rounded-[5px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-2.5 text-right text-[13px] text-[color:var(--cliply-text)] outline-none placeholder:text-[color:var(--cliply-placeholder)] disabled:cursor-not-allowed disabled:border-[color:var(--cliply-disabled-border)] disabled:bg-[color:var(--cliply-disabled-bg)] disabled:text-[color:var(--cliply-disabled-text)] focus:border-[color:var(--cliply-accent)]"
      />
    </label>
  );
}

export function ShortcutRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-center justify-between gap-2 rounded-[5px] bg-[color:var(--cliply-muted-bg)] px-3 py-1.5 text-[13px]">
      <span>{label}</span>
      <span className="cliply-code-font text-[color:var(--cliply-text)]">{value}</span>
    </div>
  );
}

export function DiagnosticStat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-muted-bg)] px-3 py-2">
      <div className="text-[11px] font-semibold text-[color:var(--cliply-muted)]">{label}</div>
      <div className="mt-1 truncate text-[13px] font-semibold text-[color:var(--cliply-text)]">
        {value}
      </div>
    </div>
  );
}

export function SyncStat({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-[6px] bg-[color:var(--cliply-muted-bg)] px-3 py-2">
      <div className="text-[11px] font-semibold text-[color:var(--cliply-muted)]">{label}</div>
      <div className="mt-1 truncate text-[13px] font-semibold text-[color:var(--cliply-text)]">
        {value}
      </div>
    </div>
  );
}

export function DebugPathRow({ label, value }: { label: string; value?: string | null }) {
  return (
    <div className="rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 py-2">
      <div className="text-xs font-medium text-[color:var(--cliply-muted)]">{label}</div>
      <div className="cliply-code-font mt-1 cursor-text select-text break-all text-[12px] font-semibold text-[color:var(--cliply-text)]">
        {value || "正在读取…"}
      </div>
    </div>
  );
}
