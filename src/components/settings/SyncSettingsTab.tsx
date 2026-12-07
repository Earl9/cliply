import { Badge } from "@/components/common/Badge";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import {
  NumberRow,
  SettingSection,
  SyncStat,
  ToggleRow
} from "@/components/settings/settingsControls";
import {
  canUseRemoteProvider,
  formatSyncTime,
  remoteSyncActionLabel,
  syncProviderDescription,
  syncProviderLabel,
  syncProviderOptionStateLabel,
  syncStatusLabel,
  type UpdateSettingsDraft
} from "@/components/settings/settingsDialogUtils";
import type { CliplySettings } from "@/stores/settingsStore";
import { clsx } from "clsx";
import { History, RefreshCw, Shield } from "lucide-react";

import { ImageSyncSettingsSection } from "@/components/settings/ImageSyncSettingsSection";
import { FtpSyncForm, LocalFolderSyncForm, WebdavSyncForm } from "@/components/settings/SyncProviderForms";
import { useSyncSettings } from "@/components/settings/useSyncSettings";

const SYNC_PROVIDER_OPTIONS: Array<{
  type: "disabled" | "local-folder" | "webdav" | "ftp";
  label: string;
}> = [
    { type: "disabled", label: "关闭同步" },
    { type: "local-folder", label: "本地文件夹" },
    { type: "webdav", label: "WebDAV" },
    { type: "ftp", label: "FTP/FTPS" },
  ];

export function SyncSettingsTab({
  draft,
  updateDraft,
}: {
  draft: CliplySettings;
  updateDraft: UpdateSettingsDraft;
}) {
  const sync = useSyncSettings();
  const {
    syncPassword,
    syncStatus,
    remoteSyncStatus,
    selectedSyncProviderType,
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
    handleSyncProviderChange,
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
  } = sync;

  return (
    <div className="grid gap-4">
      <SettingSection icon={RefreshCw} title="同步总览">
        <div
          className={clsx(
            "rounded-[6px] border px-3 py-2.5",
            activeProvider.type === "disabled"
              ? "border-[color:var(--cliply-border)] bg-[color:var(--cliply-muted-bg)]"
              : activeProviderUsable
                ? "border-[color:var(--cliply-accent-border)] bg-[color:var(--cliply-accent-50)]"
                : "border-[color:var(--cliply-warning)]/40 bg-[color:var(--cliply-warning-soft)]",
          )}
        >
          <div className="flex min-w-0 items-start justify-between gap-3">
            <div className="min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-[13.5px] font-medium text-[color:var(--cliply-text)]">
                  当前启用：{syncProviderLabel(activeProvider.type)}
                </span>
                <Badge
                  tone={
                    activeProvider.type === "disabled"
                      ? "neutral"
                      : activeProviderUsable
                        ? "teal"
                        : "amber"
                  }
                >
                  {activeProvider.type === "disabled"
                    ? "未启用"
                    : activeProviderUsable
                      ? "可用"
                      : "配置不完整"}
                </Badge>
              </div>
              <div className="cliply-code-font mt-1 break-all text-[12px] text-[color:var(--cliply-muted)]">
                {syncProviderDescription(activeProvider)}
              </div>
            </div>
            <Badge
              tone={
                autoSyncActive
                  ? "accent"
                  : remoteSyncStatus.autoSyncEnabled && !autoSyncReady
                    ? "amber"
                    : "neutral"
              }
              className="shrink-0"
            >
              {autoSyncLabel}
            </Badge>
          </div>
        </div>
        {editingProvider ? (
          <p className="rounded-[6px] border border-[color:var(--cliply-info)]/25 bg-[color:var(--cliply-info-soft)] px-3 py-2 text-[12px] font-medium text-[color:var(--cliply-info)]">
            正在编辑 {selectedProviderLabel}。保存后将设为当前同步方式。
          </p>
        ) : null}
        <p className="rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-3 py-2 text-[12px] leading-5 text-[color:var(--cliply-muted)]">
          同步包使用密码加密。远程目录仅存储加密数据，不存储明文剪贴板内容。
        </p>
        <div className="grid grid-cols-3 gap-2 text-xs font-medium text-[color:var(--cliply-muted)]">
          <SyncStat label="同步清单" value={remoteSyncStatus.manifestExists ? "已检测" : "未检测"} />
          <SyncStat label="快照" value={String(remoteSyncStatus.snapshotCount)} />
          <SyncStat label="状态" value={syncStatusLabel(remoteSyncStatus.lastStatus)} />
        </div>
      </SettingSection>

      <SettingSection icon={History} title="同步队列">
        <div className="grid grid-cols-4 gap-2 text-xs font-medium text-[color:var(--cliply-muted)]">
          <SyncStat label="记录" value={String(remoteSyncStatus.pendingItemCount)} />
          <SyncStat label="删除记录" value={String(remoteSyncStatus.pendingTombstoneCount)} />
          <SyncStat label="事件" value={String(remoteSyncStatus.pendingEventCount)} />
          <SyncStat label="图片" value={String(remoteSyncStatus.pendingBlobCount)} />
        </div>
        <div className="flex items-center justify-between gap-3 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-surface)] px-3 py-2.5">
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[13px] font-medium text-[color:var(--cliply-text)]">
                {pendingQueueCount > 0
                  ? `${pendingQueueCount} 项更改等待同步`
                  : remoteSyncStatus.fullExportRequired
                    ? "等待创建完整快照"
                    : "没有待同步更改"}
              </span>
              {remoteSyncStatus.fullExportRequired ? (
                <Badge tone="amber">需完整快照</Badge>
              ) : null}
            </div>
            <p className="mt-1 text-[12px] leading-5 text-[color:var(--cliply-muted)]">
              {remoteSyncStatus.fullExportRequired
                ? "恢复同步后，Cliply 会先写入完整快照，再清理已放弃的队列状态。"
                : "无法继续使用当前远程服务时，可以放弃这批待同步更改；本机剪贴板历史记录不会删除。"}
            </p>
            {remoteSyncStatus.lastQueueAbandonedAt ? (
              <p className="mt-1 text-[11px] font-medium tabular-nums text-[color:var(--cliply-muted)]">
                上次放弃：{formatSyncTime(remoteSyncStatus.lastQueueAbandonedAt)}
                {lastAbandonedCount > 0 ? ` · ${lastAbandonedCount} 项` : ""}
              </p>
            ) : null}
          </div>
          <button
            type="button"
            disabled={queueBusy || pendingQueueCount === 0}
            onClick={() => setConfirmAbandonQueue(true)}
            className="cliply-interactive h-8 shrink-0 rounded-[6px] border border-[color:var(--cliply-danger)]/45 bg-transparent px-3 text-[12px] font-medium text-[color:var(--cliply-danger)] transition-colors hover:border-[color:var(--cliply-danger)] hover:bg-[color:var(--cliply-danger-soft)] disabled:cursor-not-allowed disabled:border-[color:var(--cliply-border)] disabled:text-[color:var(--cliply-disabled-text)] disabled:hover:bg-transparent"
          >
            {queueBusy ? "处理中…" : "放弃当前队列"}
          </button>
        </div>
      </SettingSection>

      <SettingSection icon={RefreshCw} title="同步方式">
        <div className="grid grid-cols-4 gap-2">
          {SYNC_PROVIDER_OPTIONS.map((option) => {
            const selected = selectedSyncProviderType === option.type;
            const enabled = activeProvider.type === option.type;
            const stateLabel = syncProviderOptionStateLabel(
              option.type,
              selectedSyncProviderType,
              remoteSyncStatus,
            );
            return (
              <button
                key={option.type}
                type="button"
                onClick={() => void handleSyncProviderChange(option.type)}
                className={clsx(
                  "cliply-interactive flex min-h-[54px] min-w-0 flex-col items-center justify-center gap-1 rounded-[6px] border px-2 text-center transition-[border-color,background-color,color]",
                  enabled
                    ? "border-[color:var(--cliply-accent)] bg-[color:var(--cliply-accent-50)] text-[color:var(--cliply-text)]"
                    : selected
                      ? "border-[color:var(--cliply-border-strong)] bg-[color:var(--cliply-muted-bg)] text-[color:var(--cliply-text)]"
                      : "border-[color:var(--cliply-border)] bg-[color:var(--cliply-surface)] text-[color:var(--cliply-text)] hover:border-[color:var(--cliply-border-strong)]",
                )}
              >
                <span className="truncate text-[13px] font-medium">{option.label}</span>
                <span
                  className={clsx(
                    "rounded-[4px] px-1.5 py-0.5 text-[10.5px] font-medium",
                    enabled &&
                      "bg-[color:var(--cliply-accent-soft)] text-[color:var(--cliply-accent-strong)]",
                    !enabled && selected && "bg-[color:var(--cliply-info-soft)] text-[color:var(--cliply-info)]",
                    !enabled &&
                      !selected &&
                      "text-[color:var(--cliply-muted)]",
                  )}
                >
                  {stateLabel}
                </span>
              </button>
            );
          })}
        </div>
      </SettingSection>

      {selectedSyncProviderType === "local-folder" ? (
        <LocalFolderSyncForm sync={sync} />
      ) : null}

      {selectedSyncProviderType === "webdav" ? (
        <WebdavSyncForm sync={sync} />
      ) : null}

      {selectedSyncProviderType === "ftp" ? (
        <FtpSyncForm sync={sync} />
      ) : null}

      {selectedSyncProviderType !== "disabled" ? (
        <SettingSection icon={RefreshCw} title="自动同步">
          <div className="flex items-center justify-between gap-3">
            <ToggleRow
              label="启用自动同步"
              checked={autoSyncEnabled}
              onChange={handleAutoSyncEnabledChange}
            />
            <Badge tone={remoteSyncStatus.syncPasswordSaved ? "teal" : "neutral"}>
              {remoteSyncStatus.syncPasswordSaved ? "已保存密码" : "未保存密码"}
            </Badge>
          </div>
          <NumberRow
            label="同步间隔（分钟）"
            value={autoSyncIntervalMinutes}
            min={1}
            max={1440}
            onChange={handleAutoSyncIntervalChange}
          />
          <div className="flex min-w-0 items-center justify-between gap-3 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-2.5 py-1.5 text-[12px] text-[color:var(--cliply-muted)]">
            <span>自动同步：{remoteSyncStatus.autoSyncEnabled ? "已开启" : "已关闭"}</span>
            <span className="truncate tabular-nums">最近自动同步：{formatSyncTime(remoteSyncStatus.lastAutoSyncAt)}</span>
          </div>
        </SettingSection>
      ) : null}

      <ImageSyncSettingsSection draft={draft} updateDraft={updateDraft} />

      <SettingSection icon={Shield} title="加密">
        <div className="flex items-center justify-between gap-3 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-3 py-2">
          <span className="text-[12px] text-[color:var(--cliply-muted)]">
            该密码用于同步包加密和自动同步。
          </span>
          <Badge tone={remoteSyncStatus.syncPasswordSaved ? "teal" : "neutral"}>
            {remoteSyncStatus.syncPasswordSaved ? "已保存密码" : "未保存密码"}
          </Badge>
        </div>
        <label className="grid gap-1.5 text-[13px] font-medium text-[color:var(--cliply-muted)]">
          同步密码
          <input
            type="password"
            value={syncPassword}
            onChange={(event) => setSyncPassword(event.target.value)}
            placeholder={
              remoteSyncStatus.syncPasswordSaved
                ? "留空则继续使用已保存密码"
                : "用于加密 .cliply-sync 文件；保存后可用于自动同步"
            }
            className="h-8 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-input-bg)] px-2.5 text-[13px] text-[color:var(--cliply-text)] outline-none transition-[border-color,box-shadow] focus:border-[color:var(--cliply-accent)] focus:shadow-[0_0_0_2px_var(--cliply-focus-ring)]"
          />
        </label>
        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            disabled={providerBusy}
            onClick={() => void handleSaveAutoSync()}
            className="cliply-btn-primary cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
          >
            {providerBusy ? "保存中…" : "保存同步配置"}
          </button>
          <button
            type="button"
            disabled={providerBusy || !remoteSyncStatus.syncPasswordSaved}
            onClick={() => void handleClearAutoSyncPassword()}
            className="cliply-btn-outline cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
          >
            清除已保存密码
          </button>
        </div>
      </SettingSection>

      <SettingSection icon={RefreshCw} title="手动同步">
        <div className="grid grid-cols-3 gap-2">
          <button
            type="button"
            disabled={
              remoteSyncActionDisabled ||
              selectedSyncProviderType !== remoteSyncStatus.provider.type ||
              !canUseRemoteProvider(remoteSyncStatus.provider)
            }
            onClick={() => void handleSyncWithRemoteNow()}
            className="cliply-btn-primary cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
          >
            {syncBusy === "sync" ? "同步中…" : "立即同步"}
          </button>
          <button
            type="button"
            disabled={syncActionDisabled}
            onClick={() => void handleExportSyncPackage()}
            className="cliply-btn-outline cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
          >
            {syncBusy === "export" ? "导出中…" : "导出同步包"}
          </button>
          <button
            type="button"
            disabled={syncActionDisabled}
            onClick={() => void handleImportSyncPackage()}
            className="cliply-btn-outline cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
          >
            {syncBusy === "import" ? "导入中…" : "导入同步包"}
          </button>
        </div>
        {selectedSyncProviderType !== "disabled" ? (
          <div className="grid grid-cols-2 gap-2">
            <button
              type="button"
              disabled={
                syncActionDisabled ||
                selectedSyncProviderType !== remoteSyncStatus.provider.type ||
                !canUseRemoteProvider(remoteSyncStatus.provider)
              }
              onClick={() => void handleExportToRemoteFolder()}
              className="cliply-btn-outline cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
            >
              {syncBusy === "export"
                ? "导出中…"
                : remoteSyncActionLabel(selectedSyncProviderType, "export")}
            </button>
            <button
              type="button"
              disabled={
                syncActionDisabled ||
                selectedSyncProviderType !== remoteSyncStatus.provider.type ||
                !canUseRemoteProvider(remoteSyncStatus.provider)
              }
              onClick={() => void handleImportFromRemoteFolder()}
              className="cliply-btn-outline cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium disabled:cursor-not-allowed disabled:opacity-45"
            >
              {syncBusy === "import"
                ? "导入中…"
                : remoteSyncActionLabel(selectedSyncProviderType, "import")}
            </button>
          </div>
        ) : null}
      </SettingSection>

      <SettingSection icon={History} title="最近同步状态">
        <div className="grid gap-1 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-3 py-2 text-[12px] tabular-nums text-[color:var(--cliply-muted)]">
          <span>最近导出：{formatSyncTime(syncStatus.lastExportedAt)}</span>
          <span>最近导入：{formatSyncTime(syncStatus.lastImportedAt)}</span>
          <span>最近同步：{formatSyncTime(remoteSyncStatus.lastSyncedAt)}</span>
        </div>
        {syncMessage ? (
          <p className="rounded-[6px] border border-[color:var(--cliply-success)]/25 bg-[color:var(--cliply-success-soft)] px-3 py-2 text-[12px] font-medium text-[color:var(--cliply-success)]">
            {syncMessage}
          </p>
        ) : null}
        {syncError ? (
          <p className="rounded-[6px] border border-[color:var(--cliply-danger)]/25 bg-[color:var(--cliply-danger-soft)] px-3 py-2 text-[12px] font-medium text-[color:var(--cliply-danger)]">
            {syncError}
          </p>
        ) : null}
      </SettingSection>

      <ConfirmDialog
        open={confirmAbandonQueue}
        title="放弃当前同步队列"
        description={`将关闭自动同步，并放弃当前 ${remoteSyncStatus.pendingItemCount +
          remoteSyncStatus.pendingTombstoneCount +
          remoteSyncStatus.pendingEventCount +
          remoteSyncStatus.pendingBlobCount
          } 项待同步更改。本机剪贴板历史记录不会删除；以后恢复同步时，Cliply 会先创建完整快照。`}
        confirmLabel={queueBusy ? "处理中…" : "放弃同步队列"}
        cancelLabel="取消"
        danger
        onConfirm={() => void handleAbandonSyncQueue()}
        onClose={() => {
          if (!queueBusy) {
            setConfirmAbandonQueue(false);
          }
        }}
      />
    </div>
  );
}
