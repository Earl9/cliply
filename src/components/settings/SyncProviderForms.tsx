import {
  SettingSection,
  TextInput,
  ToggleRow
} from "@/components/settings/settingsControls";
import {
  normalizePort,
  normalizeRemotePath,
  syncProviderConfigSaved
} from "@/components/settings/settingsDialogUtils";
import { RefreshCw } from "lucide-react";

import type { SyncSettingsModel } from "@/components/settings/useSyncSettings";

export function LocalFolderSyncForm({ sync }: {
  sync: Pick<SyncSettingsModel, "remoteSyncStatus" | "providerBusy" | "handleChooseSyncFolder">;
}) {
  const { remoteSyncStatus, providerBusy, handleChooseSyncFolder } = sync;
  return (
    <SettingSection icon={RefreshCw} title="本地文件夹配置">
      <div className="flex items-center justify-between gap-3 rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-card)] px-3 py-2">
        <div className="min-w-0">
          <div className="text-xs font-medium text-[color:var(--cliply-muted)]">同步文件夹</div>
          <div className="cliply-code-font mt-1 truncate text-[13px] font-semibold text-[color:var(--cliply-text)]">
            {remoteSyncStatus.provider.type === "local-folder"
              ? remoteSyncStatus.provider.path
              : "尚未选择"}
          </div>
        </div>
        <button
          type="button"
          disabled={providerBusy}
          onClick={() => void handleChooseSyncFolder()}
          className="h-8 shrink-0 rounded-[6px] bg-[color:var(--cliply-accent-strong)] px-3 text-xs font-semibold text-[color:var(--cliply-primary-text)] transition-colors hover:bg-[color:var(--cliply-accent-dark)] disabled:cursor-not-allowed disabled:bg-[color:var(--cliply-muted-bg)] disabled:text-[color:var(--cliply-disabled-text)]"
        >
          选择文件夹
        </button>
      </div>
    </SettingSection>
  );
}

export function WebdavSyncForm({ sync }: {
  sync: Pick<SyncSettingsModel, "remoteSyncStatus" | "webdavDraft" | "providerBusy" | "updateWebdavDraft" | "handleSaveWebdavProvider">;
}) {
  const { remoteSyncStatus, webdavDraft, providerBusy, updateWebdavDraft, handleSaveWebdavProvider } = sync;
  return (
    <SettingSection icon={RefreshCw} title="WebDAV 配置">
      <TextInput
        label="WebDAV 地址"
        value={webdavDraft.url}
        placeholder="https://example.com/remote.php/dav/files/user/"
        onChange={(value) => updateWebdavDraft({ url: value })}
      />
      <div className="grid grid-cols-2 gap-3">
        <TextInput
          label="用户名"
          value={webdavDraft.username}
          placeholder="WebDAV 用户名"
          onChange={(value) => updateWebdavDraft({ username: value })}
        />
        <TextInput
          label="密码"
          type="password"
          value={webdavDraft.password}
          placeholder={
            syncProviderConfigSaved("webdav", remoteSyncStatus)
              ? "留空则继续使用已保存密码"
              : "WebDAV 密码"
          }
          onChange={(value) => updateWebdavDraft({ password: value })}
        />
      </div>
      <div className="grid grid-cols-[1fr_auto] items-end gap-3">
        <TextInput
          label="远程目录"
          value={webdavDraft.remotePath}
          placeholder="cliply"
          onChange={(value) => updateWebdavDraft({ remotePath: value })}
        />
        <button
          type="button"
          disabled={providerBusy}
          onClick={() => void handleSaveWebdavProvider()}
          className="h-8 rounded-[6px] bg-[color:var(--cliply-accent-strong)] px-3 text-xs font-semibold text-[color:var(--cliply-primary-text)] transition-colors hover:bg-[color:var(--cliply-accent-dark)] disabled:cursor-not-allowed disabled:bg-[color:var(--cliply-muted-bg)] disabled:text-[color:var(--cliply-disabled-text)]"
        >
          {providerBusy ? "保存中…" : "保存 WebDAV"}
        </button>
      </div>
    </SettingSection>
  );
}

export function FtpSyncForm({ sync }: {
  sync: Pick<SyncSettingsModel, "remoteSyncStatus" | "ftpDraft" | "providerBusy" | "updateFtpDraft" | "handleSaveFtpProvider">;
}) {
  const { remoteSyncStatus, ftpDraft, providerBusy, updateFtpDraft, handleSaveFtpProvider } = sync;
  return (
    <SettingSection icon={RefreshCw} title="FTP/FTPS 配置">
      <div className="grid grid-cols-[1fr_96px] gap-3">
        <TextInput
          label="主机"
          value={ftpDraft.host}
          placeholder="example.com"
          onChange={(value) => updateFtpDraft({ host: value })}
        />
        <TextInput
          label="端口"
          value={String(ftpDraft.port || 21)}
          placeholder="21"
          onChange={(value) => updateFtpDraft({ port: normalizePort(value) })}
        />
      </div>
      <div className="grid grid-cols-2 gap-3">
        <TextInput
          label="用户名"
          value={ftpDraft.username}
          placeholder="FTP 用户名"
          onChange={(value) => updateFtpDraft({ username: value })}
        />
        <TextInput
          label="密码"
          type="password"
          value={ftpDraft.password}
          placeholder={
            syncProviderConfigSaved("ftp", remoteSyncStatus)
              ? "留空则继续使用已保存密码"
              : "FTP 密码"
          }
          onChange={(value) => updateFtpDraft({ password: value })}
        />
      </div>
      <div className="grid grid-cols-[1fr_auto] items-end gap-3">
        <TextInput
          label="远程目录"
          value={ftpDraft.remotePath}
          placeholder="/mnt/user/sync"
          onChange={(value) => updateFtpDraft({ remotePath: value })}
          onBlur={() =>
            updateFtpDraft((current) => ({
              remotePath: normalizeRemotePath(current.remotePath),
            }))
          }
        />
        <button
          type="button"
          disabled={providerBusy}
          onClick={() => void handleSaveFtpProvider()}
          className="h-8 rounded-[6px] bg-[color:var(--cliply-accent-strong)] px-3 text-xs font-semibold text-[color:var(--cliply-primary-text)] transition-colors hover:bg-[color:var(--cliply-accent-dark)] disabled:cursor-not-allowed disabled:bg-[color:var(--cliply-muted-bg)] disabled:text-[color:var(--cliply-disabled-text)]"
        >
          {providerBusy ? "保存中…" : "保存 FTP"}
        </button>
      </div>
      <ToggleRow
        label="使用 FTPS"
        checked={ftpDraft.secure}
        onChange={(value) => updateFtpDraft({ secure: value })}
      />
    </SettingSection>
  );
}
