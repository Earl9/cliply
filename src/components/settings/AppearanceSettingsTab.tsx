import { useEffect, useState } from "react";
import { clsx } from "clsx";
import {
  Check,
  ChevronDown,
  Monitor,
  Moon,
  Palette,
  SlidersHorizontal,
  Sun,
  SwatchBook,
  type LucideIcon,
} from "lucide-react";
import type { CliplySettings } from "@/stores/settingsStore";
import {
  CLIPLY_THEME_OPTIONS,
  DEFAULT_THEME_NAME,
  RECOMMENDED_THEME_NAMES,
  applyCliplyTheme,
  getCliplyTheme,
  normalizeAutoThemeSettings,
  resolveCliplyThemeFromSettings,
  type CliplyThemeName,
  type CliplyThemeTokens,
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
  "#1B4ED8",
  "#287D5C",
  "#2664B4",
  "#B85329",
  "#6846C6",
  "#C4256B",
  "#2F966D",
  "#DF5D4C",
  "#D25E28",
  "#B47812",
];

const THEME_SUMMARIES: Record<CliplyThemeName, string> = {
  "t3-code": "中性锌白与黑曜石 · 钴蓝",
  "t3-grove": "温润灰绿纸面 · 森林墨绿",
  "t3-ocean": "冷冽制图蓝灰 · 沧海蓝",
  "t3-ember": "暖调羊皮纸 · 赤铜橙",
  "t3-iris": "矿物紫灰 · 鸢尾紫",
  "t3-chat": "柔和玫瑰纸面 · 绯樱",
  "jade-mist": "中性白黑底 · 青瓷绿",
  "coral-pulse": "中性白黑底 · 珊瑚红",
  "system-blue": "中性白黑底 · 系统蓝",
  "lake-blue": "中性白黑底 · 深湖蓝",
  "indigo-spark": "中性白黑底 · 靛蓝",
  "purple-default": "中性白黑底 · 罗兰紫",
  "magenta-pop": "中性白黑底 · 洋红",
  "rose-violet": "中性白黑底 · 玫红",
  "coral-orange": "中性白黑底 · 赤橙",
  "amber-glow": "中性白黑底 · 琥珀金",
  "lime-punch": "中性白黑底 · 青柠",
  "mint-green": "中性白黑底 · 薄荷绿",
  "teal-fresh": "中性白黑底 · 苍青",
};

const CURATED_SET = new Set<CliplyThemeName>(RECOMMENDED_THEME_NAMES);
const CURATED_THEMES = RECOMMENDED_THEME_NAMES.map((id) => getCliplyTheme(id));
const MORE_THEMES = CLIPLY_THEME_OPTIONS.filter((theme) => !CURATED_SET.has(theme.name));

export function AppearanceSettingsTab({
  draft,
  updateDraft,
}: {
  draft: CliplySettings;
  updateDraft: UpdateSettingsDraft;
}) {
  const [systemPrefersDark, setSystemPrefersDark] = useState(() => getSystemPrefersDark());
  const draftThemeName = getDraftThemeName(draft.themeName);
  const [showMoreThemes, setShowMoreThemes] = useState(() => !CURATED_SET.has(draftThemeName));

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

  const theme = getCliplyTheme(draftThemeName);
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
  const sourceLabel = hasCustomAccent ? "自定义强调色" : "方案默认";
  const accentToneWarning = getAccentToneWarning(accentColor);
  const updateAutoTheme = (next: Partial<typeof autoTheme>) =>
    updateDraft("autoTheme", normalizeAutoThemeSettings({ ...autoTheme, ...next }));

  return (
    <div className="grid grid-cols-[minmax(0,1fr)_320px] gap-5">
      <div className="grid min-w-0 gap-4">
        <SettingSection icon={SlidersHorizontal} title="显示模式">
          <div className="grid grid-cols-3 gap-1 rounded-[7px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] p-1">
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
            <p className="text-[11.5px] text-[color:var(--cliply-muted)]">
              当前系统外观：{systemPrefersDark ? "深色" : "浅色"}
            </p>
          ) : null}
        </SettingSection>

        <SettingSection icon={SwatchBook} title="主题方案">
          <div className="grid grid-cols-2 gap-2">
            {CURATED_THEMES.map((item) => (
              <ThemeOptionCard
                key={item.name}
                theme={item}
                selected={item.name === theme.name}
                onSelect={() => {
                  updateDraft("themeName", item.name);
                  updateDraft("accentColor", item.primary);
                  updateAutoTheme({ enabled: false });
                }}
              />
            ))}
          </div>

          <button
            type="button"
            onClick={() => setShowMoreThemes((open) => !open)}
            className="flex h-7 items-center justify-between rounded-[6px] px-1 text-[12px] font-medium text-[color:var(--cliply-muted)] transition-colors hover:text-[color:var(--cliply-text)]"
          >
            <span>更多配色方案（{MORE_THEMES.length}）</span>
            <ChevronDown
              className={clsx(
                "size-3.5 transition-transform duration-150",
                showMoreThemes && "rotate-180",
              )}
            />
          </button>

          {showMoreThemes ? (
            <div className="grid grid-cols-2 gap-2">
              {MORE_THEMES.map((item) => (
                <ThemeOptionCard
                  key={item.name}
                  theme={item}
                  selected={item.name === theme.name}
                  onSelect={() => {
                    updateDraft("themeName", item.name);
                    updateDraft("accentColor", item.primary);
                    updateAutoTheme({ enabled: false });
                  }}
                />
              ))}
            </div>
          ) : null}
        </SettingSection>

        <SettingSection icon={Palette} title="强调色">
          <p className="text-[12px] leading-5 text-[color:var(--cliply-muted)]">
            控制主按钮、焦点环、列表选中指示与链接色。
          </p>
          <div className="flex flex-wrap gap-1.5">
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
                    "grid size-7 place-items-center rounded-[6px] border transition-colors",
                    selected
                      ? "border-[color:var(--cliply-accent)] bg-[color:var(--cliply-card)] ring-2 ring-[color:var(--cliply-focus-ring)]"
                      : "border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] hover:border-[color:var(--cliply-border-strong)]",
                  )}
                >
                  <span className="size-4 rounded-full" style={{ backgroundColor: color }} />
                </button>
              );
            })}
          </div>

          <div className="grid grid-cols-[1fr_auto] items-end gap-2">
            <label className="grid gap-1 text-[11.5px] font-medium text-[color:var(--cliply-muted)]">
              十六进制色值
              <div className="flex h-8 items-center gap-2 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-2.5 focus-within:border-[color:var(--cliply-focus-border)] focus-within:shadow-[0_0_0_2px_var(--cliply-focus-ring)]">
                <span
                  className="size-3.5 shrink-0 rounded-full border border-black/10"
                  style={{ backgroundColor: accentColor }}
                />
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
                  className="cliply-code-font min-w-0 flex-1 border-0 bg-transparent text-[12.5px] text-[color:var(--cliply-text)] outline-none"
                />
              </div>
            </label>
            <button
              type="button"
              onClick={() => {
                updateDraft("accentColor", theme.primary);
                updateAutoTheme({ enabled: false });
              }}
              disabled={!hasCustomAccent}
              className="cliply-btn-outline h-8 rounded-[6px] px-2.5 text-[12px] font-medium disabled:cursor-not-allowed"
            >
              恢复方案默认色
            </button>
          </div>

          {accentToneWarning ? (
            <p className="rounded-[6px] border border-[color:var(--cliply-warning)]/20 bg-[color:var(--cliply-warning-soft)] px-3 py-2 text-[11.5px] text-[color:var(--cliply-warning)]">
              {accentToneWarning}
            </p>
          ) : null}
        </SettingSection>

        <div className="flex min-h-9 items-center justify-between gap-3 rounded-[7px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-surface-subtle)] px-3 py-2 text-[11.5px] text-[color:var(--cliply-muted)]">
          <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
            <span>
              当前：<span className="font-medium text-[color:var(--cliply-text)]">{theme.label}</span>
            </span>
            <span className="cliply-code-font text-[color:var(--cliply-body-text)]">{accentColor}</span>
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
            className="cliply-btn-outline h-7 shrink-0 rounded-[5px] px-2.5 text-[11.5px] font-medium"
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
        "flex h-7 items-center justify-center gap-1.5 rounded-[5px] text-[12px] font-medium transition-colors",
        selected
          ? "bg-[color:var(--cliply-card)] text-[color:var(--cliply-text)] shadow-[0_1px_2px_rgb(0_0_0/0.06)] ring-1 ring-[color:var(--cliply-border)]"
          : "text-[color:var(--cliply-muted)] hover:text-[color:var(--cliply-text)]",
        disabled && "cursor-not-allowed opacity-50",
      )}
    >
      <Icon className="size-3.5" strokeWidth={1.75} />
      {label}
    </button>
  );
}

function ThemeOptionCard({
  theme,
  selected,
  onSelect,
}: {
  theme: CliplyThemeTokens;
  selected: boolean;
  onSelect: () => void;
}) {
  const lightCanvas = theme.swatchCanvas ?? theme.windowBg;
  const darkPreview = theme.darkSurface?.cardBg ?? theme.swatchSurface ?? "#18181B";

  return (
    <button
      type="button"
      onClick={onSelect}
      className={clsx(
        "flex h-[54px] items-center gap-2.5 rounded-[7px] border bg-[color:var(--cliply-card)] px-2.5 text-left transition-colors",
        selected
          ? "border-[color:var(--cliply-accent)] bg-[color:var(--cliply-row-selected)] ring-1 ring-inset ring-[color:var(--cliply-accent)]"
          : "border-[color:var(--cliply-border)] hover:border-[color:var(--cliply-border-strong)] hover:bg-[color:var(--cliply-muted-bg)]",
      )}
    >
      <span
        className="relative grid size-7 shrink-0 grid-cols-2 overflow-hidden rounded-[5px] border border-[color:var(--cliply-border-strong)]"
        aria-hidden="true"
      >
        <span style={{ backgroundColor: lightCanvas }} />
        <span style={{ backgroundColor: darkPreview }} />
        <span
          className="absolute bottom-1 right-1 size-2 rounded-full ring-1 ring-white/80"
          style={{ backgroundColor: theme.swatch }}
        />
      </span>
      <span className="min-w-0 flex-1">
        <span className="block truncate text-[12.5px] font-medium text-[color:var(--cliply-text)]">
          {theme.label}
        </span>
        <span className="mt-0.5 block truncate text-[10.5px] text-[color:var(--cliply-muted)]">
          {THEME_SUMMARIES[theme.name]}
        </span>
      </span>
      {selected ? (
        <Check className="size-3.5 shrink-0 text-[color:var(--cliply-accent-on-soft)]" strokeWidth={2.2} />
      ) : null}
    </button>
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
    <aside className="sticky top-0 self-start">
      <div className="overflow-hidden rounded-[8px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)]">
        <div className="flex items-center justify-between gap-2 border-b border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-surface-subtle)] px-3.5 py-2.5">
          <div className="min-w-0">
            <div className="text-[12px] font-medium text-[color:var(--cliply-text)]">实时预览</div>
            <div className="truncate text-[11px] text-[color:var(--cliply-muted)]">
              {themeLabel}
            </div>
          </div>
          <span className="cliply-code-font text-[10.5px] text-[color:var(--cliply-accent-on-soft)]">
            {accentColor}
          </span>
        </div>

        <div className="bg-[color:var(--cliply-window-bg)] p-3.5">
          <div className="overflow-hidden rounded-[8px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-surface)] shadow-[var(--cliply-shadow-panel)]">
            <div className="flex h-8 items-center justify-between border-b border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel)] px-2.5">
              <div className="flex items-center gap-1.5">
                <span
                  className="size-2 rounded-[2px]"
                  style={{ backgroundColor: accentColor }}
                />
                <span className="text-[11.5px] font-medium text-[color:var(--cliply-text)]">Cliply</span>
              </div>
              <span className="text-[11px] tracking-widest text-[color:var(--cliply-muted)]">···</span>
            </div>

            <div className="space-y-2.5 p-2.5">
              <div className="flex h-7 items-center justify-between rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-2.5">
                <span className="text-[11px] text-[color:var(--cliply-placeholder)]">
                  搜索内容、来源或标签
                </span>
                <span className="cliply-code-font rounded-[3px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-1 text-[9px] text-[color:var(--cliply-muted)]">
                  Ctrl K
                </span>
              </div>

              <div className="flex gap-1 rounded-[6px] bg-[color:var(--cliply-muted-bg)] p-0.5">
                <span className="flex-1 rounded-[4px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] py-0.5 text-center text-[10.5px] font-medium text-[color:var(--cliply-text)]">
                  全部
                </span>
                <span className="flex-1 py-0.5 text-center text-[10.5px] text-[color:var(--cliply-muted)]">
                  图片
                </span>
                <span className="flex-1 py-0.5 text-center text-[10.5px] text-[color:var(--cliply-muted)]">
                  固定
                </span>
              </div>

              <div className="relative overflow-hidden rounded-[6px] border border-[color:var(--cliply-border-strong)] bg-[color:var(--cliply-row-selected)] px-3 py-2.5 before:absolute before:inset-y-2.5 before:left-0 before:w-[2px] before:bg-[color:var(--cliply-accent)]">
                <div className="truncate text-[12px] font-medium text-[color:var(--cliply-text)]">
                  const session = createSession(user)
                </div>
                <div className="mt-1 flex items-center justify-between text-[10px] text-[color:var(--cliply-muted)]">
                  <span>Visual Studio Code</span>
                  <span className="tabular-nums">10:42:18</span>
                </div>
              </div>

              <div className="flex items-center justify-between gap-2 pt-0.5">
                <button
                  type="button"
                  className="h-7 rounded-[5px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-2.5 text-[11px] font-medium text-[color:var(--cliply-body-text)]"
                >
                  复制
                </button>
                <button
                  type="button"
                  className="h-7 rounded-[5px] px-3 text-[11px] font-medium"
                  style={{
                    backgroundColor: accentColor,
                    color: "var(--cliply-primary-text)",
                  }}
                >
                  粘贴
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </aside>
  );
}
