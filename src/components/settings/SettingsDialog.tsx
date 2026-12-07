import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import {
  CircleHelp,
  History,
  Keyboard,
  Palette,
  RefreshCw,
  Settings2,
  X,
  type LucideIcon,
} from "lucide-react";
import { clsx } from "clsx";
import { IconButton } from "@/components/common/IconButton";
import { ModalOverlay } from "@/components/common/ModalOverlay";
import { ContextualToast, type ToastMessage } from "@/components/common/Toast";
import {
  applyCliplyTheme,
  normalizeAutoThemeSettings,
  resolveCliplyThemeFromSettings,
} from "@/theme/theme";
import type { CliplySettings } from "@/stores/settingsStore";
import { GeneralSettingsTab } from "@/components/settings/GeneralSettingsTab";
import { errorMessage, getSystemPrefersDark } from "@/components/settings/settingsDialogUtils";

const loadShortcutsTab = () =>
  import("@/components/settings/ShortcutsSettingsTab").then((module) => ({
    default: module.ShortcutsSettingsTab,
  }));
const loadHistoryTab = () =>
  import("@/components/settings/HistorySettingsTab").then((module) => ({
    default: module.HistorySettingsTab,
  }));
const loadAppearanceTab = () =>
  import("@/components/settings/AppearanceSettingsTab").then((module) => ({
    default: module.AppearanceSettingsTab,
  }));
const loadSyncTab = () =>
  import("@/components/settings/SyncSettingsTab").then((module) => ({
    default: module.SyncSettingsTab,
  }));
const loadAboutTab = () =>
  import("@/components/settings/AboutSettingsTab").then((module) => ({
    default: module.AboutSettingsTab,
  }));

const ShortcutsSettingsTab = lazy(loadShortcutsTab);
const HistorySettingsTab = lazy(loadHistoryTab);
const AppearanceSettingsTab = lazy(loadAppearanceTab);
const SyncSettingsTab = lazy(loadSyncTab);
const AboutSettingsTab = lazy(loadAboutTab);

const TAB_LOADERS: Partial<Record<SettingsTab, () => Promise<unknown>>> = {
  shortcuts: loadShortcutsTab,
  history: loadHistoryTab,
  appearance: loadAppearanceTab,
  sync: loadSyncTab,
  about: loadAboutTab,
};

function preloadSettingsTab(tab: SettingsTab) {
  void TAB_LOADERS[tab]?.();
}

function SettingsTabFallback() {
  return (
    <div className="grid gap-3 py-1" aria-hidden="true">
      <div className="h-28 animate-pulse rounded-[8px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)]/60" />
      <div className="h-24 animate-pulse rounded-[8px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)]/45" />
    </div>
  );
}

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
  { id: "appearance", label: "外观", description: "显示模式、配色方案与强调色", icon: Palette },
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

  useEffect(() => {
    if (!open || typeof window === "undefined") {
      return;
    }

    const warmTabs = () => {
      preloadSettingsTab("shortcuts");
      preloadSettingsTab("history");
      preloadSettingsTab("appearance");
    };

    const idleWindow = window as Window &
      Partial<Pick<Window, "requestIdleCallback" | "cancelIdleCallback">>;

    if (typeof idleWindow.requestIdleCallback === "function") {
      const idleId = idleWindow.requestIdleCallback(warmTabs, { timeout: 600 });
      return () => idleWindow.cancelIdleCallback?.(idleId);
    }

    const timeoutId = window.setTimeout(warmTabs, 120);
    return () => window.clearTimeout(timeoutId);
  }, [open]);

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
    <ModalOverlay labelledBy="cliply-settings-title" onClose={cancelSettings}>
      <section
        className="cliply-dialog relative z-10 flex h-[min(720px,calc(100vh-40px))] w-[min(1040px,calc(100vw-48px))] flex-col overflow-hidden rounded-[10px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-surface)] shadow-[var(--cliply-shadow-dialog)]"
      >
        <header
          className="flex h-11 shrink-0 select-none items-center justify-between border-b border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel)] px-4"
          data-tauri-drag-region
        >
          <h2
            id="cliply-settings-title"
            className="cliply-title text-[13.5px] font-semibold text-[color:var(--cliply-text)]"
            data-tauri-drag-region
          >
            设置
          </h2>
          <IconButton label="关闭设置" onClick={cancelSettings}>
            <X className="size-4" strokeWidth={1.75} />
          </IconButton>
        </header>

        <div className="flex min-h-0 flex-1">
          <aside className="w-[184px] shrink-0 border-r border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel)] p-2">
            <nav className="grid gap-0.5" aria-label="设置分类">
              {SETTINGS_TABS.map((tab) => {
                const selected = activeTab === tab.id;
                const Icon = tab.icon;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    onPointerEnter={() => preloadSettingsTab(tab.id)}
                    onFocus={() => preloadSettingsTab(tab.id)}
                    onClick={() => setActiveTab(tab.id)}
                    className={clsx(
                      "cliply-interactive relative flex h-8 items-center gap-2.5 rounded-[6px] px-2.5 text-left text-[12.5px]",
                      "focus-visible:outline focus-visible:outline-1 focus-visible:-outline-offset-1 focus-visible:outline-[color:var(--cliply-accent)]",
                      selected
                        ? "bg-[color:var(--cliply-row-selected)] font-medium text-[color:var(--cliply-text)] ring-1 ring-inset ring-[color:var(--cliply-border)]"
                        : "text-[color:var(--cliply-muted)] hover:bg-[color:var(--cliply-muted-bg)] hover:text-[color:var(--cliply-text)]",
                    )}
                  >
                    <Icon
                      className={clsx(
                        "size-[15px] shrink-0",
                        selected ? "text-[color:var(--cliply-text)]" : "text-[color:var(--cliply-muted)]",
                      )}
                      strokeWidth={1.75}
                    />
                    <span>{tab.label}</span>
                  </button>
                );
              })}
            </nav>
          </aside>

          <main className="cliply-scrollbar min-w-0 flex-1 overflow-y-auto bg-[color:var(--cliply-surface)] px-6 py-5">
            <div className="mx-auto grid max-w-[740px] gap-4">
              <div className="border-b border-[color:var(--cliply-border-soft)] pb-3">
                <h3 className="cliply-title text-[15px] font-semibold text-[color:var(--cliply-text)]">
                  {activeTabMeta.label}
                </h3>
                <p className="mt-0.5 text-[12.5px] text-[color:var(--cliply-muted)]">
                  {activeTabMeta.description}
                </p>
              </div>
              <Suspense fallback={<SettingsTabFallback />}>
                {activeContent}
              </Suspense>
            </div>
          </main>
        </div>

        <footer className="relative flex h-12 shrink-0 items-center justify-end gap-2 border-t border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel)] px-4">
          {settingsFeedback ? (
            <div className="absolute bottom-[calc(100%+12px)] right-5">
              <ContextualToast
                toast={settingsFeedback}
                onClose={() => setSettingsFeedback(null)}
              />
            </div>
          ) : null}
          <button
            type="button"
            onClick={cancelSettings}
            className="cliply-btn-outline cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium"
          >
            取消
          </button>
          <button
            type="button"
            disabled={saveDisabled}
            onClick={() => void handleSaveSettings()}
            className="cliply-btn-primary cliply-interactive h-8 rounded-[6px] px-3.5 text-[12.5px] font-medium disabled:cursor-not-allowed"
          >
            {savingSettings ? "保存中…" : "保存设置"}
          </button>
        </footer>
      </section>
    </ModalOverlay>
  );
}
