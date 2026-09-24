import { useEffect, useState } from "react";
import { clsx } from "clsx";
import { CircleHelp, ClipboardCopy, ExternalLink, HardDrive, Logs, RefreshCw } from "lucide-react";
import { Badge } from "@/components/common/Badge";
import {
  getCliplyDebugInfo,
  openCliplyLogDirectory,
  type CliplyDebugInfo,
} from "@/lib/debugInfo";
import {
  checkCliplyUpdate,
  downloadCliplyUpdate,
  launchModernUpdateInstaller,
  openCliplyGitHubPage,
  openCliplyReleasePage,
  CLIPLY_GITHUB_PAGE_URL,
  type CliplyUpdateInfo,
} from "@/lib/updateService";
import type { CliplySettings } from "@/stores/settingsStore";
import {
  buildDiagnosticText,
  directoryOf,
  errorMessage,
  formatBytes,
  formatCount,
  formatSyncTime,
  syncStatusLabel,
  summarizeReleaseNotes,
  type UpdateSettingsDraft,
} from "@/components/settings/settingsDialogUtils";
import {
  DebugPathRow,
  DiagnosticStat,
  SettingSection,
} from "@/components/settings/settingsControls";

const CLIPLY_VERSION = "0.4.1-beta.13";

export function AboutSettingsTab({
  draft,
  updateDraft,
}: {
  draft: CliplySettings;
  updateDraft: UpdateSettingsDraft;
}) {
  const [debugInfo, setDebugInfo] = useState<CliplyDebugInfo | null>(null);
  const [diagnosticMessage, setDiagnosticMessage] = useState<string | null>(null);
  const appVersion = debugInfo?.appVersion ?? CLIPLY_VERSION;

  useEffect(() => {
    let cancelled = false;
    void getCliplyDebugInfo()
      .then((info) => {
        if (!cancelled) {
          setDebugInfo(info);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setDebugInfo(null);
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  const refreshDebugInfo = async () => {
    try {
      setDebugInfo(await getCliplyDebugInfo());
    } catch {
      setDebugInfo(null);
    }
  };

  const showDiagnosticMessage = (message: string) => {
    setDiagnosticMessage(message);
    window.setTimeout(() => setDiagnosticMessage(null), 1600);
  };

  const copyDiagnostics = async () => {
    if (!debugInfo) {
      showDiagnosticMessage("诊断信息尚未加载，请稍后重试");
      return;
    }

    try {
      await navigator.clipboard.writeText(buildDiagnosticText(debugInfo));
      showDiagnosticMessage("诊断信息已复制");
    } catch {
      showDiagnosticMessage("复制诊断信息失败");
    }
  };

  const openLogs = async () => {
    try {
      await openCliplyLogDirectory();
      showDiagnosticMessage("已打开日志目录");
    } catch (error) {
      showDiagnosticMessage(errorMessage(error, "打开日志目录失败"));
    }
  };

  return (
    <div className="grid gap-4">
      <SettingSection icon={CircleHelp} title="Cliply">
        <div className="flex items-center justify-between rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 py-2">
          <div>
            <div className="text-[15px] font-semibold text-[color:var(--cliply-text)]">Cliply</div>
            <div className="mt-1 text-xs font-medium text-[color:var(--cliply-muted)]">
              剪贴板历史管理工具
            </div>
          </div>
          <Badge tone="accent">v{appVersion}</Badge>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 py-2">
          <div className="min-w-0">
            <div className="text-[11px] font-semibold text-[color:var(--cliply-muted)]">GitHub</div>
            <div className="cliply-code-font mt-1 cursor-text select-text truncate text-[12px] font-semibold text-[color:var(--cliply-text)]">
              {CLIPLY_GITHUB_PAGE_URL}
            </div>
          </div>
          <button
            type="button"
            onClick={() => void openCliplyGitHubPage()}
            className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-2.5 text-[12px] font-semibold text-[color:var(--cliply-text)] transition-colors hover:border-[color:var(--cliply-border)] hover:bg-[color:var(--cliply-card)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[color:var(--cliply-focus-ring)]"
          >
            <ExternalLink className="size-3.5 text-[color:var(--cliply-accent)]" />
            打开
          </button>
        </div>
        <div className="grid grid-cols-2 gap-2">
          <DiagnosticStat label="数据库大小" value={formatBytes(debugInfo?.databaseSizeBytes)} />
          <DiagnosticStat label="历史记录数量" value={formatCount(debugInfo?.historyCount)} />
          <DiagnosticStat label="最近同步时间" value={formatSyncTime(debugInfo?.lastSyncedAt)} />
          <DiagnosticStat label="最近同步状态" value={syncStatusLabel(debugInfo?.lastSyncStatus)} />
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void openLogs()}
            className="inline-flex h-9 items-center gap-2 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-3 text-[13px] font-semibold text-[color:var(--cliply-text)] transition-colors hover:border-[color:var(--cliply-border)] hover:bg-[color:var(--cliply-card)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[color:var(--cliply-focus-ring)]"
          >
            <ExternalLink className="size-4 text-[color:var(--cliply-accent)]" />
            打开日志目录
          </button>
          <button
            type="button"
            onClick={() => void copyDiagnostics()}
            className="inline-flex h-9 items-center gap-2 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-3 text-[13px] font-semibold text-[color:var(--cliply-text)] transition-colors hover:border-[color:var(--cliply-border)] hover:bg-[color:var(--cliply-card)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[color:var(--cliply-focus-ring)]"
          >
            <ClipboardCopy className="size-4 text-[color:var(--cliply-accent)]" />
            复制诊断信息
          </button>
          <button
            type="button"
            onClick={() => void refreshDebugInfo()}
            className="inline-flex h-9 items-center gap-2 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-3 text-[13px] font-semibold text-[color:var(--cliply-text)] transition-colors hover:border-[color:var(--cliply-border)] hover:bg-[color:var(--cliply-card)] focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[color:var(--cliply-focus-ring)]"
          >
            <RefreshCw className="size-4 text-[color:var(--cliply-accent)]" />
            刷新
          </button>
        </div>
        {diagnosticMessage ? (
          <p className="rounded-[6px] bg-[color:var(--cliply-accent-soft)] px-3 py-2 text-xs font-semibold text-[color:var(--cliply-accent)]">
            {diagnosticMessage}
          </p>
        ) : null}
      </SettingSection>
      <SettingSection icon={HardDrive} title="本地数据">
        <DebugPathRow label="数据目录" value={debugInfo?.dataDir} />
        <DebugPathRow label="日志目录" value={debugInfo?.logDir ?? directoryOf(debugInfo?.logPath)} />
        <DebugPathRow label="数据库文件" value={debugInfo?.databasePath} />
      </SettingSection>
      <SettingSection icon={Logs} title="最近错误">
        <div className="rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 py-2">
          <div className="text-xs font-medium text-[color:var(--cliply-muted)]">同步错误</div>
          <div className="cliply-code-font mt-1 cursor-text select-text break-all text-[12px] font-semibold text-[color:var(--cliply-text)]">
            {debugInfo?.lastSyncError || "暂无"}
          </div>
        </div>
        <div className="rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 py-2">
          <div className="text-xs font-medium text-[color:var(--cliply-muted)]">日志中的最近错误</div>
          <div className="cliply-code-font mt-1 max-h-28 cursor-text select-text overflow-auto break-all text-[12px] font-semibold text-[color:var(--cliply-text)]">
            {debugInfo?.recentError || "暂无"}
          </div>
        </div>
      </SettingSection>
      <UpdatePanel appVersion={appVersion} draft={draft} updateDraft={updateDraft} />
    </div>
  );
}

type UpdatePanelStatus =
  | "idle"
  | "checking"
  | "current"
  | "available"
  | "downloading"
  | "installing"
  | "failed";

function UpdatePanel({
  appVersion,
  draft,
  updateDraft,
}: {
  appVersion: string;
  draft: CliplySettings;
  updateDraft: UpdateSettingsDraft;
}) {
  const [status, setStatus] = useState<UpdatePanelStatus>("idle");
  const [updateInfo, setUpdateInfo] = useState<CliplyUpdateInfo | null>(null);
  const [downloadProgress, setDownloadProgress] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  const runUpdateCheck = async () => {
    setStatus("checking");
    setError(null);
    setDownloadProgress(null);
    const checkedAt = new Date().toISOString();
    try {
      const result = await checkCliplyUpdate();
      setUpdateInfo(result);
      setStatus(result ? "available" : "current");
    } catch (updateError) {
      setStatus("failed");
      setError(errorMessage(updateError, "无法检查更新"));
    } finally {
      updateDraft("update", {
        ...draft.update,
        lastCheckedAt: checkedAt,
      });
    }
  };

  const downloadUpdate = async () => {
    setStatus("downloading");
    setError(null);
    setDownloadProgress(0);
    try {
      await downloadCliplyUpdate(setDownloadProgress);
      setDownloadProgress(1);
      await installUpdate();
    } catch (updateError) {
      setStatus("failed");
      setError(errorMessage(updateError, "无法下载更新"));
    }
  };

  const installUpdate = async () => {
    setStatus("installing");
    setError(null);
    try {
      await launchModernUpdateInstaller();
    } catch (updateError) {
      setStatus("failed");
      setError(errorMessage(updateError, "无法安装更新。请前往发布页面下载完整安装程序后手动更新。"));
    }
  };

  const statusLabel = {
    idle: "尚未检查",
    checking: "正在检查更新",
    current: "当前已是最新版本",
    available: "发现新版本",
    downloading: "正在下载更新",
    installing: "正在启动安装程序",
    failed: "无法完成更新",
  }[status];
  const updateChannelLabel = draft.update.channel === "stable" ? "稳定版" : "测试版";
  const knownProgress = typeof downloadProgress === "number";

  return (
    <SettingSection icon={RefreshCw} title="更新">
      <div className="grid gap-3 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 py-3">
        <div className="grid grid-cols-[repeat(auto-fit,minmax(170px,1fr))] gap-2">
          <DiagnosticStat label="当前版本" value={`v${appVersion}`} />
          <DiagnosticStat label="更新通道" value={updateChannelLabel} />
          <DiagnosticStat label="最近检查" value={formatSyncTime(draft.update.lastCheckedAt)} />
          <DiagnosticStat label="状态" value={statusLabel} />
        </div>

        <div className="grid grid-cols-[repeat(auto-fit,minmax(150px,1fr))] gap-2">
          <label className="flex min-h-9 items-center justify-between gap-3 rounded-[6px] bg-[color:var(--cliply-muted-bg)] px-3 py-2 text-[13px] font-medium text-[color:var(--cliply-muted)]">
            自动检查
            <input
              type="checkbox"
              checked={draft.update.autoCheck}
              onChange={(event) =>
                updateDraft("update", {
                  ...draft.update,
                  autoCheck: event.target.checked,
                })
              }
              className="size-4 accent-[color:var(--cliply-accent)]"
            />
          </label>
          <select
            value={draft.update.checkInterval}
            onChange={(event) =>
              updateDraft("update", {
                ...draft.update,
                checkInterval: event.target.value as CliplySettings["update"]["checkInterval"],
              })
            }
            className="h-9 min-w-0 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-2.5 text-[13px] font-semibold text-[color:var(--cliply-text)] outline-none focus:border-[color:var(--cliply-accent)]"
          >
            <option value="manual">手动</option>
            <option value="daily">每天</option>
            <option value="weekly">每周</option>
          </select>
          <select
            value={draft.update.channel}
            onChange={(event) =>
              updateDraft("update", {
                ...draft.update,
                channel: event.target.value as CliplySettings["update"]["channel"],
              })
            }
            className="h-9 min-w-0 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-2.5 text-[13px] font-semibold text-[color:var(--cliply-text)] outline-none focus:border-[color:var(--cliply-accent)]"
          >
            <option value="beta">测试版</option>
            <option value="stable">稳定版</option>
          </select>
        </div>

        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            disabled={status === "checking" || status === "downloading" || status === "installing"}
            onClick={() => void runUpdateCheck()}
            className="inline-flex h-9 items-center gap-2 rounded-[6px] bg-[color:var(--cliply-accent-strong)] px-3 text-[13px] font-semibold text-[color:var(--cliply-primary-text)] transition-colors hover:bg-[color:var(--cliply-accent-dark)] disabled:cursor-not-allowed disabled:bg-[color:var(--cliply-muted-bg)] disabled:text-[color:var(--cliply-disabled-text)]"
          >
            <RefreshCw className={clsx("size-4", status === "checking" && "animate-spin")} />
            {status === "checking" ? "正在检查…" : "检查更新"}
          </button>
          {status === "failed" ? (
            <button
              type="button"
              onClick={() => void openCliplyReleasePage()}
              className="inline-flex h-9 items-center gap-2 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-card)] px-3 text-[13px] font-semibold text-[color:var(--cliply-text)] transition-colors hover:border-[color:var(--cliply-border)] hover:bg-[color:var(--cliply-muted-bg)]"
            >
              <ExternalLink className="size-4" />
              打开发布页面
            </button>
          ) : null}
        </div>

        {status === "current" ? (
          <p className="rounded-[6px] bg-[color:var(--cliply-success-soft)] px-3 py-2 text-xs font-semibold text-[color:var(--cliply-success)]">
            当前已安装最新版本。
          </p>
        ) : null}

        {status === "failed" ? (
          <p className="rounded-[6px] bg-[color:var(--cliply-danger-soft)] px-3 py-2 text-xs font-semibold text-[color:var(--cliply-danger)]">
            {error || "无法完成更新"}
          </p>
        ) : null}

        {status === "failed" ? (
          <p className="rounded-[6px] bg-[color:var(--cliply-muted-bg)] px-3 py-2 text-xs font-medium leading-5 text-[color:var(--cliply-muted)]">
            如无法自动安装，请从发布页面下载完整安装程序并手动更新。
          </p>
        ) : null}

        {status === "available" && updateInfo ? (
          <div className="grid gap-2 rounded-[6px] border border-[color:var(--cliply-accent-border)] bg-[color:var(--cliply-accent-50)] px-3 py-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="text-sm font-semibold text-[color:var(--cliply-text)]">
                  可用版本 v{updateInfo.version}
                </div>
                <div className="mt-1 text-xs font-medium text-[color:var(--cliply-muted)]">
                  发布时间：{formatSyncTime(updateInfo.date)}
                </div>
              </div>
              <Badge tone="accent">GitHub Release</Badge>
            </div>
            <p className="line-clamp-4 whitespace-pre-line text-xs leading-5 text-[color:var(--cliply-muted)]">
              {summarizeReleaseNotes(updateInfo.body)}
            </p>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => void downloadUpdate()}
                className="inline-flex h-9 items-center gap-2 rounded-[6px] bg-[color:var(--cliply-accent-strong)] px-3 text-[13px] font-semibold text-[color:var(--cliply-primary-text)] transition-colors hover:bg-[color:var(--cliply-accent-dark)]"
              >
                立即更新
              </button>
              <span className="text-xs text-[color:var(--cliply-muted)]">
                将自动下载更新包并启动安装程序，期间 Cliply 会自动关闭
              </span>
            </div>
          </div>
        ) : null}

        {status === "downloading" ? (
          <div className="grid gap-2 rounded-[6px] bg-[color:var(--cliply-muted-bg)] px-3 py-2">
            <div className="flex items-center justify-between text-xs font-semibold text-[color:var(--cliply-muted)]">
              <span>{knownProgress ? "下载进度" : "正在下载更新包"}</span>
              <span>{knownProgress ? `${Math.round((downloadProgress ?? 0) * 100)}%` : "正在连接"}</span>
            </div>
            <div className="h-2 overflow-hidden rounded-full bg-[color:var(--cliply-border-soft)]">
              <div
                className={clsx(
                  "h-full rounded-full bg-[color:var(--cliply-accent-strong)] transition-[width] duration-200 ease-out",
                  !knownProgress && "w-1/2 animate-pulse",
                )}
                style={knownProgress ? { width: `${Math.round((downloadProgress ?? 0) * 100)}%` } : undefined}
              />
            </div>
          </div>
        ) : null}

        {status === "installing" ? (
          <p className="rounded-[6px] bg-[color:var(--cliply-success-soft)] px-3 py-2 text-xs font-semibold leading-5 text-[color:var(--cliply-success)]">
            更新包已下载并通过完整性校验，正在启动 Cliply 安装程序。Cliply 将自动关闭，剪贴板历史记录和应用设置不会更改。
          </p>
        ) : null}

        <div className="text-xs leading-5 text-[color:var(--cliply-muted)]">
          更新包来自 GitHub Releases，安装前会核对 SHA-256 校验值。
        </div>
      </div>
    </SettingSection>
  );
}
