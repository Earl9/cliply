import { useEffect, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { clsx } from "clsx";
import { Keyboard } from "lucide-react";
import { checkGlobalShortcut, type ShortcutCheck } from "@/lib/settingsRepository";
import { shortcutFromKeyboardEvent } from "@/components/settings/settingsDialogUtils";
import { SettingSection, ShortcutRow } from "@/components/settings/settingsControls";

export function ShortcutsSettingsTab({
  value,
  currentValue,
  onChange,
  onShortcutCheckChange,
}: {
  value: string;
  currentValue: string;
  onChange: (value: string) => void;
  onShortcutCheckChange: (ok: boolean | null) => void;
}) {
  const [capturing, setCapturing] = useState(false);
  const [check, setCheck] = useState<ShortcutCheck | null>(null);

  useEffect(() => {
    let cancelled = false;
    const timeout = window.setTimeout(() => {
      void checkGlobalShortcut(value, currentValue)
        .then((result) => {
          if (cancelled) {
            return;
          }

          setCheck(result);
          onShortcutCheckChange(result.ok);
          if (result.ok && result.display && result.display !== value) {
            onChange(result.display);
          }
        })
        .catch((error) => {
          if (cancelled) {
            return;
          }

          setCheck({
            ok: false,
            normalized: "",
            display: value,
            reason: "system-conflict",
            message: error instanceof Error ? error.message : "快捷键检测失败",
          });
          onShortcutCheckChange(false);
        });
    }, 220);

    return () => {
      cancelled = true;
      window.clearTimeout(timeout);
    };
    // onChange 仅用于回写规范化后的快捷键，闭包过期无副作用，故不作为依赖。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentValue, onShortcutCheckChange, value]);

  return (
    <div className="grid gap-4">
      <SettingSection icon={Keyboard} title="全局快捷键">
        <ShortcutRecorder
          value={value}
          check={check}
          capturing={capturing}
          onStartCapture={() => setCapturing(true)}
          onStopCapture={() => setCapturing(false)}
          onChange={onChange}
        />
      </SettingSection>
      <SettingSection icon={Keyboard} title="列表操作">
        <div className="grid gap-2 text-xs font-medium text-[color:var(--cliply-muted)]">
          <ShortcutRow label="粘贴" value="Enter" />
          <ShortcutRow label="无格式粘贴" value="Shift + Enter" />
          <ShortcutRow label="固定" value="Ctrl + P" />
          <ShortcutRow label="删除" value="Delete" />
        </div>
      </SettingSection>
    </div>
  );
}

function ShortcutRecorder({
  value,
  check,
  capturing,
  onStartCapture,
  onStopCapture,
  onChange,
}: {
  value: string;
  check: ShortcutCheck | null;
  capturing: boolean;
  onStartCapture: () => void;
  onStopCapture: () => void;
  onChange: (value: string) => void;
}) {
  const statusTone = check?.ok ? "ok" : check ? "error" : "pending";
  const statusLabel = capturing
    ? "录制中"
    : statusTone === "ok"
      ? "可用"
      : statusTone === "error"
        ? "不可用"
        : "检测中";

  const handleKeyDown = (event: ReactKeyboardEvent<HTMLButtonElement>) => {
    if (!capturing) {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        event.stopPropagation();
        onStartCapture();
      }
      return;
    }

    event.preventDefault();
    event.stopPropagation();

    if (event.key === "Escape") {
      onStopCapture();
      return;
    }

    if (event.key === "Backspace" || event.key === "Delete") {
      onChange("");
      onStopCapture();
      return;
    }

    const shortcut = shortcutFromKeyboardEvent(event);
    if (shortcut === null) {
      return;
    }

    onChange(shortcut);
    onStopCapture();
  };

  return (
    <div className="grid gap-2 text-[13px] text-[color:var(--cliply-muted)]">
      <div className="flex items-center justify-between gap-3">
        <span>打开 Cliply</span>
        <span
          className={clsx(
            "text-xs",
            capturing && "text-[color:var(--cliply-accent)]",
            !capturing && statusTone === "ok" && "text-[color:var(--cliply-success)]",
            !capturing && statusTone === "error" && "text-[color:var(--cliply-danger)]",
            !capturing && statusTone === "pending" && "text-[color:var(--cliply-muted)]",
          )}
        >
          {statusLabel}
        </span>
      </div>
      <button
        type="button"
        onClick={onStartCapture}
        onBlur={onStopCapture}
        onKeyDown={handleKeyDown}
        className={clsx(
          "cliply-interactive flex h-8 items-center justify-between rounded-[6px] border bg-[color:var(--cliply-input-bg)] px-2.5 text-left text-[12.5px] font-medium outline-none transition-[border-color,box-shadow,color] focus-visible:border-[color:var(--cliply-accent)] focus-visible:shadow-[0_0_0_2px_var(--cliply-focus-ring)]",
          capturing
            ? "border-[color:var(--cliply-accent)] text-[color:var(--cliply-accent)]"
            : check?.ok
              ? "border-[color:var(--cliply-border)] text-[color:var(--cliply-text)] hover:border-[color:var(--cliply-border-strong)]"
              : check
                ? "border-[color:var(--cliply-danger)] text-[color:var(--cliply-text)]"
                : "border-[color:var(--cliply-border)] text-[color:var(--cliply-text)] hover:border-[color:var(--cliply-border-strong)]",
        )}
      >
        <span className="cliply-code-font truncate">
          {capturing ? "请按新的快捷键组合…" : value || "选择以录制快捷键"}
        </span>
        <span className="ml-3 shrink-0 text-[11.5px] text-[color:var(--cliply-muted)]">
          {capturing ? "Esc 取消" : "修改快捷键"}
        </span>
      </button>
      <p
        className={clsx(
          "min-h-5 text-xs leading-5",
          check?.ok
            ? "text-[color:var(--cliply-success)]"
            : check
              ? "text-[color:var(--cliply-danger)]"
              : "text-[color:var(--cliply-muted)]",
        )}
      >
        {capturing
          ? "快捷键必须包含 Ctrl、Alt 或 Win。按 Backspace 或 Delete 可清除设置。"
          : check?.message ?? "正在检测快捷键…"}
      </p>
    </div>
  );
}
