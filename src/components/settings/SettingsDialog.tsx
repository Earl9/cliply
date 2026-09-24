import { useCallback, useEffect, useRef, useState } from "react";
import {
  CircleHelp,
  History,
  Keyboard,
  RefreshCw,
  Settings2,
  Sparkles,
  X,
  type LucideIcon,
} from "lucide-react";
import { clsx } from "clsx";
import { IconButton } from "@/components/common/IconButton";
import { ContextualToast, type ToastMessage } from "@/components/common/Toast";
import {
  applyCliplyTheme,
  normalizeAutoThemeSettings,
  resolveCliplyThemeFromSettings,
} from "@/theme/theme";
import type { CliplySettings } from "@/stores/settingsStore";
import { GeneralSettingsTab } from "@/components/settings/GeneralSettingsTab";
import { ShortcutsSettingsTab } from "@/components/settings/ShortcutsSettingsTab";
import { HistorySettingsTab } from "@/components/settings/HistorySettingsTab";
import { AppearanceSettingsTab } from "@/components/settings/AppearanceSettingsTab";
import { SyncSettingsTab } from "@/components/settings/SyncSettingsTab";
import { AboutSettingsTab } from "@/components/settings/AboutSettingsTab";
import { errorMessage, getSystemPrefersDark } from "@/components/settings/settingsDialogUtils";

type SettingsDialogProps = {
  open: boolean;
  settings: CliplySettings;
  onClose: () => void;
  onSave: (settings: CliplySettings) => Promise<void>;
  onClearHistory: () => void;
};

type SettingsTab = "general" | "shortcuts" | "history" | "appearance" | "sync" | "about";

const SETTINGS_TABS: Array<{
  id: SettingsTab;
  label: string;
  description: string;
  icon: LucideIcon;
}> = [
  { id: "general", label: "通用", description: "启动方式、剪贴板监听与窗口行为", icon: Settings2 },
  { id: "shortcuts", label: "快捷键", description: "全局快捷键与列表操作", icon: Keyboard },
  { id: "history", label: "历史记录", description: "保存范围、容量限制与自动清理", icon: History },
  { id: "appearance", label: "外观", description: "显示模式、主题方案与强调色", icon: Sparkles },
  { id: "sync", label: "同步", description: "同步方式、加密选项与自动同步", icon: RefreshCw },
  { id: "about", label: "关于", description: "版本信息、数据目录与诊断工具", icon: CircleHelp },
];

export function SettingsDialog({
  open,
  settings,
  onClose,
  onSave,
  onClearHistory,
}: SettingsDialogProps) {
  const [draft, setDraft] = useState(settings);
  const [activeTab, setActiveTab] = useState<SettingsTab>("general");
  const [shortcutInvalid, setShortcutInvalid] = useState(false);
  const [savingSettings, setSavingSettings] = useState(false);
  const [settingsFeedback, setSettingsFeedback] = useState<ToastMessage | null>(null);
  // C6：同步守卫。React state 更新是异步的，同一 tick 内连续触发保存时它拦不住。
  const savingRef = useRef(false);

  useEffect(() => {
    setDraft(settings);
  }, [settings]);

  const handleShortcutCheckChange = useCallback((ok: boolean | null) => {
    setShortcutInvalid(ok === false);
  }, []);

  if (!open) {
    return null;
  }

  const updateDraft = <K extends keyof CliplySettings>(key: K, value: CliplySettings[K]) => {
    setDraft((current) => ({ ...current, [key]: value }));
  };

  const cancelSettings = () => {
    applyCliplyTheme(
      resolveCliplyThemeFromSettings({
        ...settings,
        autoTheme: { ...settings.autoTheme, enabled: false },
        systemPrefersDark: getSystemPrefersDark(),
      }),
    );
    setSettingsFeedback(null);
    onClose();
  };

  const handleSaveSettings = async () => {
    if (savingRef.current) {
      return;
    }
    savingRef.current = true;
    setSavingSettings(true);
    setSettingsFeedback(null);

    try {
      const nextDraft = {
        ...draft,
        autoTheme: normalizeAutoThemeSettings({ ...draft.autoTheme, enabled: false }),
      };
      setDraft(nextDraft);
      await onSave(nextDraft);
      setSettingsFeedback({
        id: `settings-saved-${Date.now()}`,
        title: "设置已保存",
        description: "更改已生效。",
        tone: "success",
        at: Date.now(),
      });
    } catch (error) {
      setSettingsFeedback({
        id: `settings-error-${Date.now()}`,
        title: "无法保存设置",
        description: errorMessage(error, "更改未保存，请检查快捷键和本地文件权限。"),
        tone: "error",
        at: Date.now(),
        durationMs: 6400,
      });
    } finally {
      savingRef.current = false;
      setSavingSettings(false);
    }
  };

  const saveDisabled = savingSettings || shortcutInvalid;
  const activeTabMeta = SETTINGS_TABS.find((tab) => tab.id === activeTab) ?? SETTINGS_TABS[0];
  const activeContent = (() => {
    switch (activeTab) {
      case "general":
        return <GeneralSettingsTab draft={draft} updateDraft={updateDraft} />;
      case "shortcuts":
        return (
          <ShortcutsSettingsTab
            value={draft.globalShortcut}
            currentValue={settings.globalShortcut}
            onChange={(value) => updateDraft("globalShortcut", value)}
            onShortcutCheckChange={handleShortcutCheckChange}
          />
        );
      case "history":
        return (
          <HistorySettingsTab
            draft={draft}
            updateDraft={updateDraft}
            onClearHistory={onClearHistory}
          />
        );
      case "appearance":
        return <AppearanceSettingsTab draft={draft} updateDraft={updateDraft} />;
      case "sync":
        return <SyncSettingsTab draft={draft} updateDraft={updateDraft} />;
      case "about":
        return <AboutSettingsTab draft={draft} updateDraft={updateDraft} />;
      default:
        return null;
    }
  })();

  return (
    <div className="cliply-overlay absolute inset-0 z-30 grid place-items-center bg-black/35 px-6">
      <div className="absolute inset-0" aria-hidden="true" data-tauri-drag-region />
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby="cliply-settings-title"
        className="cliply-dialog relative z-10 flex h-[min(720px,calc(100vh-40px))] w-[min(1040px,calc(100vw-48px))] flex-col overflow-hidden rounded-[10px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel-strong)] shadow-[var(--cliply-shadow-dialog)]"
      >
        <header
          className="flex h-12 shrink-0 select-none items-center justify-between border-b border-[color:var(--cliply-border)] px-4"
          data-tauri-drag-region
        >
          <h2
            id="cliply-settings-title"
            className="cliply-title text-[15px] font-semibold text-[color:var(--cliply-text)]"
            data-tauri-drag-region
          >
            设置
          </h2>
          <IconButton label="关闭设置" onClick={cancelSettings}>
            <X className="size-4" />
          </IconButton>
        </header>

        <div className="flex min-h-0 flex-1">
          <aside className="w-[180px] shrink-0 border-r border-[color:var(--cliply-border)] p-2">
            <nav className="grid gap-0.5" aria-label="设置分类">
              {SETTINGS_TABS.map((tab) => {
                const selected = activeTab === tab.id;
                const Icon = tab.icon;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => setActiveTab(tab.id)}
                    className={clsx(
                      "relative flex h-8 items-center gap-2.5 rounded-[5px] px-3 text-left text-[13px]",
                      "focus-visible:outline focus-visible:outline-1 focus-visible:-outline-offset-1 focus-visible:outline-[color:var(--cliply-accent)]",
                      selected
                        ? "bg-[color:var(--cliply-accent-soft)] font-medium text-[color:var(--cliply-accent)]"
                        : "text-[color:var(--cliply-muted)] hover:bg-[color:var(--cliply-muted-bg)] hover:text-[color:var(--cliply-text)]",
                    )}
                  >
                    {selected ? (
                      <span className="absolute left-0 top-1.5 h-5 w-[3px] rounded-[2px] bg-[color:var(--cliply-accent)]" />
                    ) : null}
                    <Icon className="size-4 shrink-0" />
                    <span>{tab.label}</span>
                  </button>
                );
              })}
            </nav>
          </aside>

          <main className="cliply-scrollbar min-w-0 flex-1 overflow-y-auto px-5 py-4">
            <div className="mx-auto grid max-w-[720px] gap-4">
              <div>
                <h3 className="text-[15px] font-medium text-[color:var(--cliply-text)]">
                  {activeTabMeta.label}
                </h3>
                <p className="mt-0.5 text-[13px] text-[color:var(--cliply-muted)]">
                  {activeTabMeta.description}
                </p>
              </div>
              {activeContent}
            </div>
          </main>
        </div>

        <footer className="relative flex h-12 shrink-0 items-center justify-end gap-2 border-t border-[color:var(--cliply-border)] px-4">
          {settingsFeedback ? (
            <div className="absolute bottom-[calc(100%+12px)] right-6">
              <ContextualToast
                toast={settingsFeedback}
                onClose={() => setSettingsFeedback(null)}
              />
            </div>
          ) : null}
          <button
            type="button"
            onClick={cancelSettings}
            className="h-8 rounded-[5px] border border-[color:var(--cliply-border)] px-3 text-[13px] font-medium text-[color:var(--cliply-text)] hover:bg-[color:var(--cliply-muted-bg)]"
          >
            取消
          </button>
          <button
            type="button"
            disabled={saveDisabled}
            onClick={() => void handleSaveSettings()}
            className="h-8 rounded-[5px] bg-[color:var(--cliply-accent)] px-3 text-[13px] font-medium text-[color:var(--cliply-primary-text)] hover:bg-[color:var(--cliply-accent-dark)] disabled:cursor-not-allowed disabled:bg-[color:var(--cliply-disabled-bg)] disabled:text-[color:var(--cliply-disabled-text)]"
          >
              {savingSettings ? "保存中…" : "保存设置"}
          </button>
        </footer>
      </section>
    </div>
  );
}
