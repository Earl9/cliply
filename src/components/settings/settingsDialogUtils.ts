import type { KeyboardEvent as ReactKeyboardEvent } from "react";
import type { CliplyDebugInfo } from "@/lib/debugInfo";
import type {
  RemoteSyncResult,
  RemoteSyncStatus,
  SyncImportResult,
  SyncProviderConfig,
} from "@/lib/settingsRepository";
import type { CliplySettings } from "@/stores/settingsStore";
import { DEFAULT_THEME_NAME, isCliplyThemeName, type CliplyThemeName } from "@/theme/theme";

export type FtpProviderConfig = Extract<SyncProviderConfig, { type: "ftp" }>;
export type WebdavProviderConfig = Extract<SyncProviderConfig, { type: "webdav" }>;

export type UpdateSettingsDraft = <K extends keyof CliplySettings>(
  key: K,
  value: CliplySettings[K],
) => void;

export function getDraftThemeName(value: string): CliplyThemeName {
  return isCliplyThemeName(value) ? value : DEFAULT_THEME_NAME;
}

export function getAppearanceAccentColor(value: string | undefined, fallback: string) {
  const color = value?.trim();
  return /^#[0-9a-f]{6}$/i.test(color ?? "") ? color!.toUpperCase() : fallback.toUpperCase();
}

export function getAccentToneWarning(hex: string) {
  const rgb = hexToRgb(hex);
  if (!rgb) {
    return null;
  }

  const luminance = (0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b) / 255;
  if (luminance < 0.16 || luminance > 0.86) {
    return "该颜色过暗或过亮，可能影响界面文字的可读性。";
  }

  return null;
}

export function getSystemPrefersDark() {
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
}

function hexToRgb(hex: string) {
  const normalized = /^#[0-9a-f]{6}$/i.test(hex) ? hex : null;
  if (!normalized) {
    return null;
  }

  return {
    r: Number.parseInt(normalized.slice(1, 3), 16),
    g: Number.parseInt(normalized.slice(3, 5), 16),
    b: Number.parseInt(normalized.slice(5, 7), 16),
  };
}

export function defaultWebdavConfig(): WebdavProviderConfig {
  return {
    type: "webdav",
    url: "",
    username: "",
    password: "",
    remotePath: "cliply",
  };
}

export function normalizeWebdavConfig(config: WebdavProviderConfig): WebdavProviderConfig {
  return {
    ...config,
    url: config.url.trim(),
    username: config.username.trim(),
    remotePath: normalizeWebdavRemotePath(config.remotePath),
  };
}

export function hasWebdavDraft(config: WebdavProviderConfig) {
  return Boolean(config.url.trim() || config.username.trim() || config.password || config.remotePath.trim());
}

export function defaultFtpConfig(): FtpProviderConfig {
  return {
    type: "ftp",
    host: "",
    port: 21,
    username: "",
    password: "",
    secure: false,
    remotePath: "cliply",
  };
}

export function normalizeFtpConfig(config: FtpProviderConfig): FtpProviderConfig {
  return {
    ...config,
    host: config.host.trim(),
    port: config.port || (config.secure ? 21 : 21),
    username: config.username.trim(),
    remotePath: normalizeRemotePath(config.remotePath),
  };
}

export function hasFtpDraft(config: FtpProviderConfig) {
  return Boolean(config.host.trim() || config.username.trim() || config.password || config.remotePath.trim());
}

export function normalizeWebdavRemotePath(value: string) {
  return value
    .replace(/\\/g, "/")
    .trim()
    .split("/")
    .map((part) => part.trim())
    .filter((part) => part && part !== "." && part !== "..")
    .join("/");
}

export function normalizeRemotePath(value: string) {
  const normalized = value.replace(/\\/g, "/").trim();
  const isAbsolute = normalized.startsWith("/");
  const path = normalized
    .split("/")
    .map((part) => part.trim())
    .filter((part) => part && part !== "." && part !== "..")
    .join("/");
  if (path.startsWith("mnt/")) {
    return `/${path}`;
  }
  return isAbsolute && path ? `/${path}` : path;
}

export function normalizePort(value: string) {
  const port = Number.parseInt(value, 10);
  if (!Number.isFinite(port)) {
    return 21;
  }
  return Math.min(Math.max(port, 1), 65535);
}

export function clampNumber(value: number, min: number, max: number) {
  if (!Number.isFinite(value)) {
    return min;
  }
  return Math.min(Math.max(Math.round(value), min), max);
}

export function canUseRemoteProvider(provider: SyncProviderConfig) {
  if (provider.type === "local-folder") {
    return Boolean(provider.path.trim());
  }
  if (provider.type === "webdav") {
    return Boolean(provider.url.trim() && provider.username.trim());
  }
  if (provider.type === "ftp") {
    return Boolean(provider.host.trim() && provider.username.trim() && provider.port > 0);
  }
  return false;
}

export function providerConfigSignature(config: SyncProviderConfig | null | undefined): string {
  if (!config) {
    return "";
  }
  switch (config.type) {
    case "disabled":
      return "disabled";
    case "local-folder":
      return `local-folder:${config.path}`;
    case "webdav":
      return `webdav:${config.url}|${config.username}|${config.remotePath}`;
    case "ftp":
      return `ftp:${config.host}|${config.port}|${config.username}|${config.secure}|${config.remotePath}`;
    default:
      return "";
  }
}

export function remoteSyncActionLabel(type: SyncProviderConfig["type"], action: "export" | "import") {
  if (type === "webdav") {
    return action === "export" ? "导出到 WebDAV" : "从 WebDAV 导入";
  }
  if (type === "ftp") {
    return action === "export" ? "导出到 FTP/FTPS" : "从 FTP/FTPS 导入";
  }
  return action === "export" ? "导出到同步文件夹" : "从同步文件夹导入";
}

export function remoteSyncProviderLabel(type: SyncProviderConfig["type"]) {
  if (type === "webdav") {
    return "WebDAV";
  }
  if (type === "ftp") {
    return "FTP/FTPS";
  }
  return "远程同步";
}

export function syncProviderLabel(type: SyncProviderConfig["type"]) {
  if (type === "disabled") {
    return "关闭同步";
  }
  if (type === "local-folder") {
    return "本地文件夹";
  }
  if (type === "webdav") {
    return "WebDAV";
  }
  return "FTP/FTPS";
}

export function syncProviderDescription(provider: SyncProviderConfig) {
  if (provider.type === "disabled") {
    return "未启用远程目录同步；仍可手动导出或导入加密同步包。";
  }
  if (provider.type === "local-folder") {
    return provider.path.trim() || "尚未选择同步文件夹";
  }
  if (provider.type === "webdav") {
    const remotePath = provider.remotePath.trim() || "根目录";
    return provider.url.trim()
      ? `${provider.url.trim()} · ${remotePath}`
      : `WebDAV 地址未填写 · ${remotePath}`;
  }

  const scheme = provider.secure ? "FTPS" : "FTP";
  const remotePath = provider.remotePath.trim() || "根目录";
  return provider.host.trim()
    ? `${scheme} ${provider.host.trim()}:${provider.port || 21} · ${remotePath}`
    : `${scheme} 主机未填写 · ${remotePath}`;
}

export function syncProviderOptionStateLabel(
  type: SyncProviderConfig["type"],
  selectedType: SyncProviderConfig["type"],
  status: RemoteSyncStatus,
) {
  if (status.provider.type === type) {
    return type === "disabled" ? "已关闭" : "已启用";
  }
  if (selectedType === type) {
    return "正在编辑";
  }
  if (type === "disabled") {
    return "未启用";
  }
  return syncProviderConfigSaved(type, status) ? "已配置" : "未配置";
}

export function syncProviderConfigSaved(
  type: SyncProviderConfig["type"],
  status: RemoteSyncStatus,
) {
  if (type === "local-folder") {
    return Boolean(status.savedProviderConfigs.localFolder?.path.trim());
  }
  if (type === "webdav") {
    const config = status.savedProviderConfigs.webdav;
    return Boolean(config?.url.trim() && config.username.trim());
  }
  if (type === "ftp") {
    const config = status.savedProviderConfigs.ftp;
    return Boolean(config?.host.trim() && config.username.trim());
  }
  return false;
}

export function directoryOf(path?: string | null) {
  if (!path) {
    return null;
  }

  const normalized = path.replace(/\\/g, "/");
  const index = normalized.lastIndexOf("/");
  if (index <= 0) {
    return path;
  }

  return normalized.slice(0, index);
}

export function formatBytes(value?: number | null) {
  if (!value || value <= 0) {
    return "0 B";
  }

  const units = ["B", "KB", "MB", "GB"];
  let size = value;
  let unitIndex = 0;
  while (size >= 1024 && unitIndex < units.length - 1) {
    size /= 1024;
    unitIndex += 1;
  }

  return `${size >= 10 || unitIndex === 0 ? size.toFixed(0) : size.toFixed(1)} ${units[unitIndex]}`;
}

export function formatCount(value?: number | null) {
  return typeof value === "number" ? value.toLocaleString("zh-CN") : "读取中";
}

export function syncStatusLabel(value?: string | null) {
  if (!value) {
    return "暂无";
  }

  const labels: Record<string, string> = {
    success: "成功",
    error: "失败",
    syncing: "同步中",
  };
  return labels[value] ?? value;
}

export function buildDiagnosticText(info: CliplyDebugInfo) {
  const lines = [
    "Cliply 诊断信息",
    `应用版本：${info.appVersion}`,
    `数据目录：${info.dataDir}`,
    `日志目录：${info.logDir}`,
    `数据库路径：${info.databasePath}`,
    `数据库大小：${formatBytes(info.databaseSizeBytes)}`,
    `历史记录数量：${formatCount(info.historyCount)}`,
    `最近同步时间：${info.lastSyncedAt || "无"}`,
    `最近同步状态：${info.lastSyncStatus || "无"}`,
    `最近同步错误：${redactDiagnosticLine(info.lastSyncError) || "无"}`,
    `最近错误：${redactDiagnosticLine(info.recentError) || "无"}`,
  ];
  return lines.join("\n");
}

export function redactDiagnosticLine(value?: string | null) {
  if (!value) {
    return "";
  }

  const lower = value.toLowerCase();
  if (
    lower.includes("password") ||
    lower.includes("authorization") ||
    lower.includes("token") ||
    lower.includes("private key") ||
    lower.includes("secret")
  ) {
    return "[已隐藏]";
  }

  return value;
}

export function shortcutFromKeyboardEvent(event: ReactKeyboardEvent<HTMLButtonElement>) {
  if (event.key === "Tab") {
    return null;
  }

  const key = normalizeShortcutKey(event.key, event.code);
  if (!key) {
    return null;
  }

  return [
    event.ctrlKey ? "Ctrl" : null,
    event.altKey ? "Alt" : null,
    event.shiftKey ? "Shift" : null,
    event.metaKey ? "Win" : null,
    key,
  ]
    .filter(Boolean)
    .join("+");
}

export function normalizeShortcutKey(key: string, code: string) {
  if (["Control", "Shift", "Alt", "Meta"].includes(key)) {
    return null;
  }

  if (/^Key[A-Z]$/.test(code)) {
    return code.slice(3);
  }

  if (/^Digit[0-9]$/.test(code)) {
    return code.slice(5);
  }

  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(key)) {
    return key;
  }

  if (key.length === 1) {
    return key.toUpperCase();
  }

  const knownKeys: Record<string, string> = {
    ArrowDown: "ArrowDown",
    ArrowLeft: "ArrowLeft",
    ArrowRight: "ArrowRight",
    ArrowUp: "ArrowUp",
    Backspace: "Backspace",
    Delete: "Delete",
    End: "End",
    Enter: "Enter",
    Escape: "Escape",
    Home: "Home",
    Insert: "Insert",
    PageDown: "PageDown",
    PageUp: "PageUp",
    Space: "Space",
    Tab: "Tab",
  };

  return knownKeys[key] ?? null;
}

export function formatSyncTime(value?: string | null) {
  if (!value) {
    return "暂无";
  }

  try {
    return new Intl.DateTimeFormat("zh-CN", {
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
    }).format(new Date(value));
  } catch {
    return value;
  }
}

export function syncImportResultMessage(result: SyncImportResult) {
  return `导入完成：新增 ${result.importedCount}，更新 ${result.updatedCount}，删除 ${result.deletedCount}，跳过 ${result.skippedCount}，冲突 ${result.conflictedCount}`;
}

export function summarizeReleaseNotes(value?: string | null) {
  const normalized = value
    ?.replace(/\r\n/g, "\n")
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .slice(0, 4)
    .join("\n");

  return normalized || "该版本未提供更新说明。";
}

export function remoteSyncResultMessage(result: RemoteSyncResult, prefix: string) {
  return `${prefix}：快照 ${result.snapshotCount}，新增 ${result.importedCount}，更新 ${result.updatedCount}，删除 ${result.deletedCount}，冲突 ${result.conflictedCount}`;
}

export function errorMessage(error: unknown, fallback: string) {
  if (typeof error === "string") {
    return error || fallback;
  }

  if (error instanceof Error) {
    return error.message || fallback;
  }

  return fallback;
}
