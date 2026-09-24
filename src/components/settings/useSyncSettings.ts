import {
  canUseRemoteProvider,
  defaultFtpConfig,
  defaultWebdavConfig,
  errorMessage,
  hasFtpDraft,
  hasWebdavDraft,
  normalizeFtpConfig,
  normalizeWebdavConfig,
  providerConfigSignature,
  remoteSyncProviderLabel,
  remoteSyncResultMessage,
  syncImportResultMessage,
  syncProviderConfigSaved,
  syncProviderLabel,
  type FtpProviderConfig,
  type WebdavProviderConfig
} from "@/components/settings/settingsDialogUtils";
import {
  abandonSyncQueue,
  clearAutoSyncPassword,
  exportSyncPackage,
  exportToRemoteSyncFolder,
  getRemoteSyncStatus,
  getSyncPackageStatus,
  importFromRemoteSyncFolder,
  importSyncPackage,
  setRemoteSyncProvider,
  syncWithRemoteNow,
  updateAutoSyncConfig,
  type RemoteSyncResult,
  type RemoteSyncStatus,
  type SyncPackageStatus,
  type SyncProviderConfig,
} from "@/lib/settingsRepository";
import { open as openFileDialog, save as saveFileDialog } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";

type SyncBusy = "export" | "import" | "sync" | null;

const INITIAL_REMOTE_SYNC_STATUS: RemoteSyncStatus = {
  provider: { type: "disabled" },
  savedProviderConfigs: {},
  manifestExists: false,
  snapshotCount: 0,
  autoSyncEnabled: false,
  autoSyncIntervalMinutes: 5,
  syncPasswordSaved: false,
  pendingItemCount: 0,
  pendingTombstoneCount: 0,
  pendingEventCount: 0,
  pendingBlobCount: 0,
  fullExportRequired: false,
  lastAbandonedItemCount: 0,
  lastAbandonedTombstoneCount: 0,
  lastAbandonedEventCount: 0,
  lastAbandonedBlobCount: 0,
};

let sessionSyncPassword = "";

export function useSyncSettings() {
  const [syncPassword, setSyncPasswordState] = useState(sessionSyncPassword);
  const [syncStatus, setSyncStatus] = useState<SyncPackageStatus>({});
  const [remoteSyncStatus, setRemoteSyncStatus] = useState<RemoteSyncStatus>(
    INITIAL_REMOTE_SYNC_STATUS,
  );
  const [selectedSyncProviderType, setSelectedSyncProviderType] = useState<
    SyncProviderConfig["type"]
  >("disabled");
  const [webdavDraft, setWebdavDraft] = useState<WebdavProviderConfig>(defaultWebdavConfig());
  const [ftpDraft, setFtpDraft] = useState<FtpProviderConfig>(defaultFtpConfig());
  const [webdavDirty, setWebdavDirty] = useState(false);
  const [ftpDirty, setFtpDirty] = useState(false);
  const [autoSyncDirty, setAutoSyncDirty] = useState(false);
  const [syncBusy, setSyncBusy] = useState<SyncBusy>(null);
  const [providerBusy, setProviderBusy] = useState(false);
  const [queueBusy, setQueueBusy] = useState(false);
  const [confirmAbandonQueue, setConfirmAbandonQueue] = useState(false);
  const [syncMessage, setSyncMessage] = useState<string | null>(null);
  const [syncError, setSyncError] = useState<string | null>(null);

  const activeProvider = remoteSyncStatus.provider;
  const autoSyncEnabled = remoteSyncStatus.autoSyncEnabled;
  const autoSyncIntervalMinutes = remoteSyncStatus.autoSyncIntervalMinutes || 5;
  const syncActionDisabled = syncBusy !== null || !syncPassword.trim();
  const remoteSyncActionDisabled =
    syncBusy !== null || (!syncPassword.trim() && !remoteSyncStatus.syncPasswordSaved);

  const refreshSyncStatus = async () => {
    try {
      const [packageStatus, remoteStatus] = await Promise.all([
        getSyncPackageStatus(),
        getRemoteSyncStatus(),
      ]);
      setSyncStatus(packageStatus);
      setRemoteSyncStatus((current) =>
        autoSyncDirty
          ? {
            ...remoteStatus,
            autoSyncEnabled: current.autoSyncEnabled,
            autoSyncIntervalMinutes: current.autoSyncIntervalMinutes,
          }
          : remoteStatus,
      );
      if (remoteStatus.lastError) {
        setSyncError(remoteStatus.lastError);
      }
    } catch {
      setSyncStatus({});
      setSyncError("同步配置读取失败");
    }
  };

  const applyRemoteSyncResult = (result: RemoteSyncResult) => {
    setRemoteSyncStatus((current) => ({
      ...current,
      manifestExists: true,
      snapshotCount: result.snapshotCount,
      lastSyncedAt: result.syncedAt,
      lastStatus: "success",
      lastError: "",
    }));
  };

  const updateWebdavDraft = (
    updater:
      | Partial<WebdavProviderConfig>
      | ((current: WebdavProviderConfig) => Partial<WebdavProviderConfig>),
  ) => {
    setWebdavDirty(true);
    setWebdavDraft((current) => ({
      ...current,
      ...(typeof updater === "function" ? updater(current) : updater),
    }));
  };

  const updateFtpDraft = (
    updater: Partial<FtpProviderConfig> | ((current: FtpProviderConfig) => Partial<FtpProviderConfig>),
  ) => {
    setFtpDirty(true);
    setFtpDraft((current) => ({
      ...current,
      ...(typeof updater === "function" ? updater(current) : updater),
    }));
  };

  // C3：effect 依赖全部是标量（provider.type / 配置签名 / dirty 标记），
  // 状态刷新产生的新对象引用不会再触发草稿重置。
  const savedWebdavSignature = providerConfigSignature(remoteSyncStatus.savedProviderConfigs.webdav);
  const savedFtpSignature = providerConfigSignature(remoteSyncStatus.savedProviderConfigs.ftp);
  const activeWebdavSignature =
    remoteSyncStatus.provider.type === "webdav"
      ? providerConfigSignature(remoteSyncStatus.provider)
      : "";
  const activeFtpSignature =
    remoteSyncStatus.provider.type === "ftp" ? providerConfigSignature(remoteSyncStatus.provider) : "";

  useEffect(() => {
    setSelectedSyncProviderType(remoteSyncStatus.provider.type);
  }, [remoteSyncStatus.provider.type]);

  useEffect(() => {
    if (webdavDirty) {
      return;
    }
    if (remoteSyncStatus.provider.type === "webdav") {
      setWebdavDraft(normalizeWebdavConfig(remoteSyncStatus.provider));
      return;
    }
    const saved = remoteSyncStatus.savedProviderConfigs.webdav;
    if (saved) {
      setWebdavDraft(normalizeWebdavConfig(saved));
    }
  }, [activeWebdavSignature, savedWebdavSignature, webdavDirty]);

  useEffect(() => {
    if (ftpDirty) {
      return;
    }
    if (remoteSyncStatus.provider.type === "ftp") {
      setFtpDraft(normalizeFtpConfig(remoteSyncStatus.provider));
      return;
    }
    const saved = remoteSyncStatus.savedProviderConfigs.ftp;
    if (saved) {
      setFtpDraft(normalizeFtpConfig(saved));
    }
  }, [activeFtpSignature, ftpDirty, savedFtpSignature]);

  useEffect(() => {
    void refreshSyncStatus();
    // 打开同步页时刷新一次同步状态；refreshSyncStatus 只做 setState，无需作为依赖。
    // eslint 未启用。
  }, []);

  const handleSyncProviderChange = async (type: SyncProviderConfig["type"]) => {
    setSelectedSyncProviderType(type);
    if (type === "webdav") {
      const cachedWebdav = remoteSyncStatus.savedProviderConfigs.webdav;
      const nextWebdav =
        remoteSyncStatus.provider.type === "webdav"
          ? normalizeWebdavConfig(remoteSyncStatus.provider)
          : cachedWebdav
            ? normalizeWebdavConfig(cachedWebdav)
            : hasWebdavDraft(webdavDraft)
              ? webdavDraft
              : defaultWebdavConfig();
      setWebdavDraft(nextWebdav);
      setWebdavDirty(false);
      setSyncMessage("请填写 WebDAV 配置并保存。");
      setSyncError(null);
      return;
    }

    if (type === "ftp") {
      const cachedFtp = remoteSyncStatus.savedProviderConfigs.ftp;
      const nextFtp =
        remoteSyncStatus.provider.type === "ftp"
          ? normalizeFtpConfig(remoteSyncStatus.provider)
          : cachedFtp
            ? normalizeFtpConfig(cachedFtp)
            : hasFtpDraft(ftpDraft)
              ? ftpDraft
              : defaultFtpConfig();
      setFtpDraft(nextFtp);
      setFtpDirty(false);
      setSyncMessage("请填写 FTP/FTPS 配置并保存。");
      setSyncError(null);
      return;
    }

    if (type === "local-folder") {
      const nextProvider =
        remoteSyncStatus.provider.type === "local-folder"
          ? remoteSyncStatus.provider
          : (remoteSyncStatus.savedProviderConfigs.localFolder ?? {
            type: "local-folder",
            path: "",
          } as const);
      if (!nextProvider.path) {
        setSyncMessage("请选择本地同步文件夹。");
        setSyncError(null);
        return;
      }
      try {
        const status = await setRemoteSyncProvider(nextProvider);
        setRemoteSyncStatus(status);
        setSyncMessage("本地同步文件夹已启用。");
        setSyncError(null);
      } catch (error) {
        setSyncError(errorMessage(error, "本地同步文件夹启用失败"));
      }
      return;
    }

    const nextProvider = { type: "disabled" as const };

    try {
      const status = await setRemoteSyncProvider(nextProvider);
      setRemoteSyncStatus(status);
      setSyncMessage("同步已关闭。");
      setSyncError(null);
    } catch (error) {
      setSyncError(errorMessage(error, "同步方式保存失败"));
    }
  };

  const handleChooseSyncFolder = async () => {
    const selectedPath = await openFileDialog({
      title: "选择 Cliply 同步文件夹",
      directory: true,
      multiple: false,
    });
    if (!selectedPath || Array.isArray(selectedPath)) {
      return;
    }

    setProviderBusy(true);
    setSyncMessage(null);
    setSyncError(null);
    try {
      const status = await setRemoteSyncProvider({ type: "local-folder", path: selectedPath });
      setRemoteSyncStatus(status);
      setSelectedSyncProviderType("local-folder");
      setSyncMessage("本地同步文件夹已设置并启用。");
    } catch (error) {
      setSyncError(errorMessage(error, "同步文件夹设置失败"));
    } finally {
      setProviderBusy(false);
    }
  };

  const handleSaveWebdavProvider = async () => {
    const nextConfig = normalizeWebdavConfig(webdavDraft);
    const hasSavedPassword = syncProviderConfigSaved("webdav", remoteSyncStatus);
    if (!nextConfig.url.trim() || !nextConfig.username.trim() || (!nextConfig.password && !hasSavedPassword)) {
      setSyncMessage(null);
      setSyncError("请填写 WebDAV 地址、用户名和密码。");
      return;
    }
    if (!/^https?:\/\//i.test(nextConfig.url)) {
      setSyncMessage(null);
      setSyncError("WebDAV 地址必须以 http:// 或 https:// 开头。");
      return;
    }

    setProviderBusy(true);
    setSyncMessage(null);
    setSyncError(null);
    try {
      const status = await setRemoteSyncProvider(nextConfig);
      const savedProvider =
        status.provider.type === "webdav" ? normalizeWebdavConfig(status.provider) : nextConfig;
      setWebdavDraft(savedProvider);
      setWebdavDirty(false);
      setRemoteSyncStatus(status);
      setSelectedSyncProviderType("webdav");
      setSyncMessage("WebDAV 配置已保存并启用。");
      setSyncError(null);
    } catch (error) {
      setSyncError(errorMessage(error, "WebDAV 同步配置保存失败"));
    } finally {
      setProviderBusy(false);
    }
  };

  const handleSaveFtpProvider = async () => {
    const nextConfig = normalizeFtpConfig(ftpDraft);
    const hasSavedPassword = syncProviderConfigSaved("ftp", remoteSyncStatus);
    if (!nextConfig.host.trim() || !nextConfig.username.trim() || (!nextConfig.password && !hasSavedPassword)) {
      setSyncMessage(null);
      setSyncError("请填写 FTP 主机、用户名和密码。");
      return;
    }

    setProviderBusy(true);
    setSyncMessage(null);
    setSyncError(null);
    try {
      const status = await setRemoteSyncProvider(nextConfig);
      const savedProvider =
        status.provider.type === "ftp" ? normalizeFtpConfig(status.provider) : nextConfig;
      setFtpDraft(savedProvider);
      setFtpDirty(false);
      setRemoteSyncStatus(status);
      setSelectedSyncProviderType("ftp");
      setSyncMessage(
        `${nextConfig.secure ? "FTPS" : "FTP"} 配置已保存并启用。`,
      );
      setSyncError(null);
    } catch (error) {
      setSyncError(errorMessage(error, "FTP 同步配置保存失败"));
    } finally {
      setProviderBusy(false);
    }
  };

  const handleExportToRemoteFolder = async () => {
    if (!syncPassword.trim()) {
      setSyncError("请输入同步密码。");
      return;
    }

    setSyncBusy("export");
    setSyncMessage(null);
    setSyncError(null);
    try {
      const result = await exportToRemoteSyncFolder(syncPassword);
      setSyncMessage(
        remoteSyncResultMessage(
          result,
          `${remoteSyncProviderLabel(selectedSyncProviderType)}导出完成`,
        ),
      );
      applyRemoteSyncResult(result);
      await refreshSyncStatus();
    } catch (error) {
      setSyncError(errorMessage(error, "导出到同步文件夹失败"));
    } finally {
      setSyncBusy(null);
    }
  };

  const handleImportFromRemoteFolder = async () => {
    if (!syncPassword.trim()) {
      setSyncError("请输入同步密码。");
      return;
    }

    setSyncBusy("import");
    setSyncMessage(null);
    setSyncError(null);
    try {
      const result = await importFromRemoteSyncFolder(syncPassword);
      setSyncMessage(
        remoteSyncResultMessage(
          result,
          `${remoteSyncProviderLabel(selectedSyncProviderType)}导入完成`,
        ),
      );
      applyRemoteSyncResult(result);
      await refreshSyncStatus();
    } catch (error) {
      setSyncError(errorMessage(error, "从同步文件夹导入失败"));
    } finally {
      setSyncBusy(null);
    }
  };

  const handleSaveAutoSync = async () => {
    if (autoSyncEnabled && selectedSyncProviderType !== remoteSyncStatus.provider.type) {
      setSyncMessage(null);
      setSyncError(
        `当前正在编辑 ${syncProviderLabel(selectedSyncProviderType)}。请保存该配置后再执行同步，或选择当前启用的 ${syncProviderLabel(remoteSyncStatus.provider.type)}。`,
      );
      return;
    }

    if (
      autoSyncEnabled &&
      (remoteSyncStatus.provider.type === "disabled" ||
        !canUseRemoteProvider(remoteSyncStatus.provider))
    ) {
      setSyncMessage(null);
      setSyncError("请先保存并启用本地文件夹、WebDAV 或 FTP/FTPS 配置。");
      return;
    }

    setProviderBusy(true);
    setSyncMessage(null);
    setSyncError(null);
    try {
      const status = await updateAutoSyncConfig(
        autoSyncEnabled,
        autoSyncIntervalMinutes,
        syncPassword,
      );
      setRemoteSyncStatus(status);
      setAutoSyncDirty(false);
      setSyncMessage(autoSyncEnabled ? "自动同步已启用。" : "自动同步已关闭。");
    } catch (error) {
      setSyncError(errorMessage(error, "自动同步配置保存失败"));
    } finally {
      setProviderBusy(false);
    }
  };

  const handleClearAutoSyncPassword = async () => {
    setProviderBusy(true);
    setSyncMessage(null);
    setSyncError(null);
    try {
      const status = await clearAutoSyncPassword();
      setRemoteSyncStatus({ ...status, autoSyncEnabled: false });
      setAutoSyncDirty(false);
      setSyncMessage("已清除保存的同步密码，并关闭自动同步。");
    } catch (error) {
      setSyncError(errorMessage(error, "清除同步密码失败"));
    } finally {
      setProviderBusy(false);
    }
  };

  const handleAbandonSyncQueue = async () => {
    if (queueBusy) {
      return;
    }

    setQueueBusy(true);
    setSyncMessage(null);
    setSyncError(null);
    try {
      const status = await abandonSyncQueue();
      const abandonedCount =
        status.lastAbandonedItemCount +
        status.lastAbandonedTombstoneCount +
        status.lastAbandonedEventCount +
        status.lastAbandonedBlobCount;
      setRemoteSyncStatus({ ...status, autoSyncEnabled: false });
      setAutoSyncDirty(false);
      setConfirmAbandonQueue(false);
      setSyncMessage(
        abandonedCount > 0
          ? `已放弃 ${abandonedCount} 项待同步更改。自动同步已关闭，本机剪贴板历史记录未删除。`
          : "当前同步队列为空。自动同步已关闭，本机剪贴板历史记录未删除。",
      );
    } catch (error) {
      setConfirmAbandonQueue(false);
      setSyncError(errorMessage(error, "无法放弃当前同步队列"));
    } finally {
      setQueueBusy(false);
    }
  };

  const handleSyncWithRemoteNow = async () => {
    if (!syncPassword.trim() && !remoteSyncStatus.syncPasswordSaved) {
      setSyncError("请输入同步密码，或先保存同步密码。");
      return;
    }

    setSyncBusy("sync");
    setSyncMessage(null);
    setSyncError(null);
    try {
      const result = await syncWithRemoteNow(syncPassword);
      setSyncMessage(remoteSyncResultMessage(result, "同步完成"));
      applyRemoteSyncResult(result);
      await refreshSyncStatus();
    } catch (error) {
      setSyncError(errorMessage(error, "同步失败"));
    } finally {
      setSyncBusy(null);
    }
  };

  const handleExportSyncPackage = async () => {
    if (!syncPassword.trim()) {
      setSyncError("请输入同步密码。");
      return;
    }

    const selectedPath = await saveFileDialog({
      title: "导出 Cliply 同步包",
      defaultPath: `Cliply-${new Date().toISOString().slice(0, 10)}.cliply-sync`,
      filters: [{ name: "Cliply Sync Package", extensions: ["cliply-sync"] }],
    });
    if (!selectedPath) {
      return;
    }

    setSyncBusy("export");
    setSyncMessage(null);
    setSyncError(null);
    try {
      await exportSyncPackage(selectedPath, syncPassword);
      setSyncMessage("同步包已导出。");
      await refreshSyncStatus();
    } catch (error) {
      setSyncError(errorMessage(error, "同步包导出失败"));
    } finally {
      setSyncBusy(null);
    }
  };

  const handleImportSyncPackage = async () => {
    if (!syncPassword.trim()) {
      setSyncError("请输入同步密码。");
      return;
    }

    const selectedPath = await openFileDialog({
      title: "导入 Cliply 同步包",
      multiple: false,
      filters: [{ name: "Cliply Sync Package", extensions: ["cliply-sync"] }],
    });
    if (!selectedPath || Array.isArray(selectedPath)) {
      return;
    }

    setSyncBusy("import");
    setSyncMessage(null);
    setSyncError(null);
    try {
      const result = await importSyncPackage(selectedPath, syncPassword);
      setSyncMessage(syncImportResultMessage(result));
      await refreshSyncStatus();
    } catch (error) {
      setSyncError(errorMessage(error, "导入失败，已回滚"));
    } finally {
      setSyncBusy(null);
    }
  };

  const setSyncPassword = (value: string) => {
    sessionSyncPassword = value;
    setSyncPasswordState(value);
    setSyncError(null);
  };

  const activeProviderUsable = canUseRemoteProvider(activeProvider);
  const editingProvider = selectedSyncProviderType !== activeProvider.type;
  const selectedProviderLabel = syncProviderLabel(selectedSyncProviderType);
  const autoSyncReady =
    activeProvider.type !== "disabled" &&
    activeProviderUsable &&
    remoteSyncStatus.syncPasswordSaved;
  const autoSyncActive = autoSyncReady && remoteSyncStatus.autoSyncEnabled;
  const autoSyncLabel = autoSyncActive
    ? `自动 ${remoteSyncStatus.autoSyncIntervalMinutes || 5} 分钟`
    : remoteSyncStatus.autoSyncEnabled && !autoSyncReady
      ? "自动同步待配置"
      : "自动同步关闭";
  const pendingQueueCount =
    remoteSyncStatus.pendingItemCount +
    remoteSyncStatus.pendingTombstoneCount +
    remoteSyncStatus.pendingEventCount +
    remoteSyncStatus.pendingBlobCount;
  const lastAbandonedCount =
    remoteSyncStatus.lastAbandonedItemCount +
    remoteSyncStatus.lastAbandonedTombstoneCount +
    remoteSyncStatus.lastAbandonedEventCount +
    remoteSyncStatus.lastAbandonedBlobCount;

  const handleAutoSyncEnabledChange = (value: boolean) => {
    setAutoSyncDirty(true);
    setRemoteSyncStatus((current) => ({ ...current, autoSyncEnabled: value }));
  };

  const handleAutoSyncIntervalChange = (value: number) => {
    setAutoSyncDirty(true);
    setRemoteSyncStatus((current) => ({ ...current, autoSyncIntervalMinutes: value }));
  };

  return {
    syncPassword,
    syncStatus,
    remoteSyncStatus,
    selectedSyncProviderType,
    webdavDraft,
    ftpDraft,
    syncBusy,
    providerBusy,
    queueBusy,
    confirmAbandonQueue,
    setConfirmAbandonQueue,
    syncMessage,
    syncError,
    activeProvider,
    autoSyncEnabled,
    autoSyncIntervalMinutes,
    syncActionDisabled,
    remoteSyncActionDisabled,
    updateWebdavDraft,
    updateFtpDraft,
    handleSyncProviderChange,
    handleChooseSyncFolder,
    handleSaveWebdavProvider,
    handleSaveFtpProvider,
    handleExportToRemoteFolder,
    handleImportFromRemoteFolder,
    handleSaveAutoSync,
    handleClearAutoSyncPassword,
    handleAbandonSyncQueue,
    handleSyncWithRemoteNow,
    handleExportSyncPackage,
    handleImportSyncPackage,
    setSyncPassword,
    activeProviderUsable,
    editingProvider,
    selectedProviderLabel,
    autoSyncReady,
    autoSyncActive,
    autoSyncLabel,
    pendingQueueCount,
    lastAbandonedCount,
    handleAutoSyncEnabledChange,
    handleAutoSyncIntervalChange,
  };
}

export type SyncSettingsModel = ReturnType<typeof useSyncSettings>;
