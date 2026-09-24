import { useEffect, useState } from "react";
import { clsx } from "clsx";
import { Check, Monitor, Moon, Palette, Sparkles, Sun, type LucideIcon } from "lucide-react";
import { Badge } from "@/components/common/Badge";
import type { CliplySettings } from "@/stores/settingsStore";
import {
  CLIPLY_THEME_OPTIONS,
  DEFAULT_THEME_NAME,
  applyCliplyTheme,
  getCliplyTheme,
  normalizeAutoThemeSettings,
  resolveCliplyThemeFromSettings,
  type CliplyThemeName,
} from "@/theme/theme";
import {
  getAccentToneWarning,
  getAppearanceAccentColor,
  getDraftThemeName,
  getSystemPrefersDark,
  type UpdateSettingsDraft,
} from "@/components/settings/settingsDialogUtils";
import { SettingSection } from "@/components/settings/settingsControls";

const ACCENT_PRESET_COLORS = [
  "#3BA97C",
  "#45BD90",
  "#45A29A",
  "#5B8FC7",
  "#7D8CD9",
  "#9186D2",
  "#C86D9C",
  "#CE7B90",
  "#E0905E",
  "#D2A24E",
];
const THEME_SUMMARIES: Record<CliplyThemeName, string> = {
  "jade-mist": "青瓷强调色",
  "coral-pulse": "珊瑚红强调色",
  "system-blue": "Windows 系统蓝",
  "lake-blue": "深蓝强调色",
  "indigo-spark": "靛蓝强调色",
  "purple-default": "紫色强调色",
  "magenta-pop": "洋红强调色",
  "rose-violet": "玫红强调色",
  "coral-orange": "橙红强调色",
  "amber-glow": "琥珀强调色",
  "lime-punch": "青柠绿强调色",
  "mint-green": "薄荷绿强调色",
  "teal-fresh": "青绿色强调色",
};

export function AppearanceSettingsTab({
  draft,
  updateDraft,
}: {
  draft: CliplySettings;
  updateDraft: UpdateSettingsDraft;
}) {
  const [systemPrefersDark, setSystemPrefersDark] = useState(() => getSystemPrefersDark());

  useEffect(() => {
    const mediaQuery = window.matchMedia?.("(prefers-color-scheme: dark)");
    if (!mediaQuery) {
      return;
    }

    const updateSystemMode = () => setSystemPrefersDark(mediaQuery.matches);
    updateSystemMode();
    mediaQuery.addEventListener("change", updateSystemMode);
    return () => mediaQuery.removeEventListener("change", updateSystemMode);
  }, []);

  useEffect(() => {
    applyCliplyTheme(
      resolveCliplyThemeFromSettings({
        ...draft,
        autoTheme: { ...draft.autoTheme, enabled: false },
        systemPrefersDark,
      }),
    );
  }, [draft, systemPrefersDark]);

  const theme = getCliplyTheme(getDraftThemeName(draft.themeName));
  const autoTheme = normalizeAutoThemeSettings(draft.autoTheme);
  const resolvedTheme = resolveCliplyThemeFromSettings({
    ...draft,
    autoTheme: { ...autoTheme, enabled: false },
    systemPrefersDark,
  });
  const manualAccentColor = getAppearanceAccentColor(draft.accentColor, theme.primary);
  const accentColor = resolvedTheme.primary.toUpperCase();
  const baseColor = theme.primary.toUpperCase();
  const hasCustomAccent = manualAccentColor !== baseColor;
  const sourceLabel = hasCustomAccent ? "自定义强调色" : "使用方案默认色";
  const accentToneWarning = getAccentToneWarning(accentColor);
  const updateAutoTheme = (next: Partial<typeof autoTheme>) =>
    updateDraft("autoTheme", normalizeAutoThemeSettings({ ...autoTheme, ...next }));

  return (
    <div className="grid grid-cols-[minmax(0,1fr)_360px] gap-6">
      <div className="grid min-w-0 gap-4">
        <SettingSection icon={Sun} title="主题模式">
          <div className="grid grid-cols-3 gap-2">
            <ThemeModeButton
              icon={Sun}
              label="浅色"
              selected={draft.theme === "light"}
              onClick={() => updateDraft("theme", "light")}
            />
            <ThemeModeButton
              icon={Moon}
              label="深色"
              selected={draft.theme === "dark"}
              onClick={() => updateDraft("theme", "dark")}
            />
            <ThemeModeButton
              icon={Monitor}
              label="跟随系统"
              selected={draft.theme === "system"}
              onClick={() => updateDraft("theme", "system")}
            />
          </div>
          {draft.theme === "system" ? (
            <p className="text-xs font-medium text-[color:var(--cliply-muted)]">
              当前系统：{systemPrefersDark ? "深色" : "浅色"}
            </p>
          ) : null}
        </SettingSection>

        <SettingSection icon={Sparkles} title="主题方案">
          <CompactThemePicker
            value={theme.name}
            onChange={(value) => {
              const nextTheme = getCliplyTheme(value);
              updateDraft("themeName", value);
              updateDraft("accentColor", nextTheme.primary);
              updateAutoTheme({ enabled: false });
            }}
          />
        </SettingSection>

        <SettingSection icon={Palette} title="强调色">
          <p className="text-xs font-medium leading-5 text-[color:var(--cliply-muted)]">
            强调色会影响按钮、选中态、边框和焦点状态。
          </p>
          <div className="grid grid-cols-6 gap-2">
            {ACCENT_PRESET_COLORS.map((color) => {
              const selected = color === accentColor;
              return (
                <button
                  key={color}
                  type="button"
                  aria-label={`使用 ${color}`}
                  title={color}
                  onClick={() => {
                    updateDraft("accentColor", color);
                    updateAutoTheme({ enabled: false });
                  }}
                  className={clsx(
                    "grid size-9 place-items-center rounded-[6px] border bg-[color:var(--cliply-card)] transition-colors",
                    selected
                      ? "border-[color:var(--cliply-accent)] shadow-[0_0_0_3px_var(--cliply-focus-ring)]"
                      : "border-[color:var(--cliply-border)] hover:border-[color:var(--cliply-border-strong)]",
                  )}
                >
                  <span className="size-7 rounded-full" style={{ backgroundColor: color }} />
                </button>
              );
            })}
          </div>

          <div className="grid grid-cols-[1fr_auto_auto] items-end gap-2">
            <label className="grid gap-1 text-xs font-medium text-[color:var(--cliply-muted)]">
              自定义色值
              <input
                value={accentColor}
                onChange={(event) => {
                  const nextColor = event.target.value.trim();
                  if (/^#[0-9a-f]{0,6}$/i.test(nextColor)) {
                    updateDraft("accentColor", nextColor.toUpperCase());
                    updateAutoTheme({ enabled: false });
                  }
                }}
                onBlur={() => updateDraft("accentColor", accentColor)}
                className="h-10 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 text-[13px] font-semibold text-[color:var(--cliply-text)] outline-none focus:border-[color:var(--cliply-accent)] focus:shadow-[0_0_0_4px_var(--cliply-focus-ring)]"
              />
            </label>
            <div
              className="grid size-10 place-items-center rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)]"
              title="当前强调色"
            >
              <span className="size-7 rounded-full shadow-sm" style={{ backgroundColor: accentColor }} />
            </div>
            <button
              type="button"
              onClick={() => {
                updateDraft("accentColor", theme.primary);
                updateAutoTheme({ enabled: false });
              }}
              disabled={!hasCustomAccent}
              className="h-10 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 text-xs font-semibold text-[color:var(--cliply-text)] transition-colors hover:bg-[color:var(--cliply-muted-bg)] disabled:cursor-not-allowed disabled:text-[color:var(--cliply-disabled-text)]"
            >
              恢复方案默认色
            </button>
          </div>

          {accentToneWarning ? (
            <p className="rounded-[6px] bg-[color:var(--cliply-warning-soft)] px-3 py-2 text-xs font-semibold text-[color:var(--cliply-warning)]">
              {accentToneWarning}
            </p>
          ) : null}
        </SettingSection>

        <div className="flex min-h-10 items-center justify-between gap-3 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-3 py-2 text-xs font-semibold text-[color:var(--cliply-muted)]">
          <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
            <span>当前方案：<span className="text-[color:var(--cliply-text)]">{theme.label}</span></span>
            <span>强调色：<span className="cliply-code-font text-[color:var(--cliply-text)]">{accentColor}</span></span>
            <span>{sourceLabel}</span>
          </div>
          <button
            type="button"
            onClick={() => {
              const defaultTheme = getCliplyTheme(DEFAULT_THEME_NAME);
              updateDraft("themeName", DEFAULT_THEME_NAME);
              updateDraft("accentColor", defaultTheme.primary);
              updateAutoTheme({ enabled: false });
            }}
            className="h-7 shrink-0 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-2.5 text-xs font-semibold text-[color:var(--cliply-text)] transition-colors hover:bg-[color:var(--cliply-muted-bg)]"
          >
            恢复默认
          </button>
        </div>
      </div>

      <AppearancePreview
        themeLabel={theme.label}
        accentColor={accentColor}
      />
    </div>
  );
}

function ThemeModeButton({
  icon: Icon,
  label,
  selected = false,
  disabled = false,
  onClick,
}: {
  icon: LucideIcon;
  label: string;
  selected?: boolean;
  disabled?: boolean;
  onClick?: () => void;
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      className={clsx(
        "flex h-10 items-center justify-center gap-2 rounded-[6px] border text-xs font-semibold transition-colors",
        selected
          ? "border-[color:var(--cliply-accent)] bg-[color:var(--cliply-accent-50)] text-[color:var(--cliply-accent-strong)]"
          : "border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] text-[color:var(--cliply-muted)] hover:border-[color:var(--cliply-border-strong)] hover:text-[color:var(--cliply-text)]",
        disabled &&
          "cursor-not-allowed border-[color:var(--cliply-disabled-border)] bg-[color:var(--cliply-disabled-bg)] text-[color:var(--cliply-disabled-text)] hover:border-[color:var(--cliply-disabled-border)] hover:text-[color:var(--cliply-disabled-text)]",
      )}
    >
      <Icon className="size-4" />
      {label}
    </button>
  );
}

function CompactThemePicker({
  value,
  onChange,
}: {
  value: CliplyThemeName;
  onChange: (value: CliplyThemeName) => void;
}) {
  return (
    <div className="grid grid-cols-2 gap-2">
      {CLIPLY_THEME_OPTIONS.map((theme) => {
        const selected = theme.name === value;
        return (
          <button
            key={theme.name}
            type="button"
            onClick={() => onChange(theme.name)}
            className={clsx(
              "flex h-[72px] items-center gap-3 rounded-[6px] border bg-[color:var(--cliply-card)] px-3 text-left transition-colors",
              selected
                ? "border-[color:var(--cliply-accent)] bg-[color:var(--cliply-accent-50)] shadow-[0_0_0_3px_var(--cliply-focus-ring)]"
                : "border-[color:var(--cliply-border)] hover:border-[color:var(--cliply-border-strong)] hover:bg-[color:var(--cliply-muted-bg)]",
            )}
          >
            <span className="size-7 shrink-0 rounded-full" style={{ backgroundColor: theme.swatch }} />
            <span className="min-w-0 flex-1">
              <span className="block truncate text-[13px] font-semibold text-[color:var(--cliply-text)]">
                {theme.label}
              </span>
              <span className="mt-1 block truncate text-xs font-medium text-[color:var(--cliply-muted)]">
                {THEME_SUMMARIES[theme.name]}
              </span>
            </span>
            {selected ? (
              <span className="grid size-5 shrink-0 place-items-center rounded-full bg-[color:var(--cliply-accent)] text-[color:var(--cliply-primary-text)]">
                <Check className="size-3.5" />
              </span>
            ) : null}
          </button>
        );
      })}
    </div>
  );
}

function AppearancePreview({
  themeLabel,
  accentColor,
}: {
  themeLabel: string;
  accentColor: string;
}) {
  return (
    <aside className="sticky top-6 self-start">
      <div className="overflow-hidden rounded-[10px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] shadow-[0_16px_40px_rgba(15,23,42,0.08)]">
        <div className="flex items-center justify-between gap-3 border-b border-[color:var(--cliply-border-soft)] px-4 py-3">
          <div className="min-w-0">
            <div className="text-[13px] font-semibold text-[color:var(--cliply-text)]">
              实时界面预览
            </div>
            <div className="mt-1 truncate text-xs font-medium text-[color:var(--cliply-muted)]">
              当前：{themeLabel} · {accentColor}
            </div>
          </div>
          <Badge tone="accent">{accentColor}</Badge>
        </div>

        <div className="bg-[color:var(--cliply-window-bg)] p-4">
          <div className="overflow-hidden rounded-[10px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel-bg)] shadow-[var(--cliply-shadow-panel)]">
            <div className="flex h-10 items-center justify-between px-3">
              <div className="flex items-center gap-2">
                <span
                  className="grid size-6 place-items-center rounded-[6px] text-[11px] font-bold text-[color:var(--cliply-primary-text)]"
                  style={{ backgroundColor: accentColor }}
                >
                  C
                </span>
                <span className="text-[13px] font-semibold text-[color:var(--cliply-text)]">Cliply</span>
              </div>
              <span className="text-[16px] leading-none text-[color:var(--cliply-muted)]">...</span>
            </div>

            <div className="px-3 pb-3">
              <div className="flex h-9 items-center gap-2 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-3 shadow-[0_0_0_4px_var(--cliply-focus-ring)]">
                <span className="size-2 rounded-full bg-[color:var(--cliply-accent)]" />
                <span className="text-xs font-medium text-[color:var(--cliply-placeholder)]">
                  搜索剪贴板…
                </span>
              </div>

              <div className="mt-3 flex gap-2">
                <span className="rounded-[5px] border border-[color:var(--cliply-accent-border)] bg-[color:var(--cliply-surface-raised)] px-3 py-1 text-xs font-semibold text-[color:var(--cliply-accent-on-soft)]">
                  全部
                </span>
                <span className="rounded-[5px] bg-[color:var(--cliply-muted-bg)] px-3 py-1 text-xs font-semibold text-[color:var(--cliply-muted)]">
                  图片
                </span>
                <span className="rounded-[5px] bg-[color:var(--cliply-muted-bg)] px-3 py-1 text-xs font-semibold text-[color:var(--cliply-muted)]">
                  固定
                </span>
              </div>

              <div className="relative mt-3 overflow-hidden rounded-[6px] border border-[color:var(--cliply-accent-border)] bg-[color:var(--cliply-surface-raised)] p-3 shadow-[var(--cliply-shadow-selected)] before:absolute before:inset-y-3 before:left-0 before:w-[3px] before:rounded-r-[3px] before:bg-[color:var(--cliply-accent)]">
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <div className="text-xs font-semibold text-[color:var(--cliply-muted)]">
                      文本 · Cliply
                    </div>
                    <div className="mt-1 truncate text-[13px] font-semibold text-[color:var(--cliply-text)]">
                      选中剪贴板记录
                    </div>
                    <div className="mt-1 text-xs font-medium text-[color:var(--cliply-muted)]">最近复制</div>
                  </div>
                  <span className="grid size-8 shrink-0 place-items-center rounded-[6px] bg-[color:var(--cliply-success-soft)] text-xs font-semibold text-[color:var(--cliply-success)]">
                    ✓
                  </span>
                </div>
              </div>

              <div className="mt-3 flex items-center justify-between gap-2">
                <button
                  type="button"
                  className="h-9 rounded-[6px] px-4 text-xs font-semibold"
                  style={{
                    backgroundColor: accentColor,
                    color: "var(--cliply-primary-text)",
                  }}
                >
                  粘贴
                </button>
                <button
                  type="button"
                  className="h-9 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-4 text-xs font-semibold text-[color:var(--cliply-text)]"
                >
                  复制
                </button>
                <span className="rounded-[6px] bg-[color:var(--cliply-accent-50)] px-2 py-1 text-[11px] font-semibold text-[color:var(--cliply-accent-strong)]">
                  badge
                </span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </aside>
  );
}
