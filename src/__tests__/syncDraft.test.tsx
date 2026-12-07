import { act, cleanup, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { RemoteSyncStatus } from "@/lib/settingsRepository";

const settingsRepo = vi.hoisted(() => ({
  getSyncPackageStatus: vi.fn(),
  getRemoteSyncStatus: vi.fn(),
  setRemoteSyncProvider: vi.fn(),
  updateAutoSyncConfig: vi.fn(),
  clearAutoSyncPassword: vi.fn(),
  syncWithRemoteNow: vi.fn(),
  abandonSyncQueue: vi.fn(),
  importSyncPackage: vi.fn(),
  exportSyncPackage: vi.fn(),
  importFromRemoteSyncFolder: vi.fn(),
  exportToRemoteSyncFolder: vi.fn(),
  checkGlobalShortcut: vi.fn(),
}));
const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
const tauriCore = vi.hoisted(() => ({ isTauri: vi.fn(() => true) }));
const debugInfo = vi.hoisted(() => ({
  getCliplyDebugInfo: vi.fn(),
  openCliplyLogDirectory: vi.fn(),
}));

vi.mock("@/lib/settingsRepository", () => settingsRepo);
vi.mock("@tauri-apps/plugin-dialog", () => dialog);
vi.mock("@tauri-apps/api/core", () => tauriCore);
vi.mock("@/lib/debugInfo", () => debugInfo);

// vitest 未开启 globals，@testing-library/react 不会自动清理 DOM，显式清理避免跨用例残留。
afterEach(cleanup);

const { defaultSettingsState } = await import("@/stores/settingsStore");
const { SyncSettingsTab } = await import("@/components/settings/SyncSettingsTab");
const { useSyncSettings } = await import("@/components/settings/useSyncSettings");

/**
 * 后端已经保存过一份 WebDAV / FTP 配置：状态刷新时如果草稿重置逻辑被重新触发，
 * 用户刚输入的内容会被这份旧配置覆盖——这正是 C3 要防住的回归。
 */
const SAVED_WEBDAV_URL = "https://saved.example.com/dav";
const SAVED_FTP_HOST = "saved.example.com";

function savedProviderConfigs(): RemoteSyncStatus["savedProviderConfigs"] {
  return {
    webdav: {
      type: "webdav",
      url: SAVED_WEBDAV_URL,
      username: "saved-user",
      password: "",
      remotePath: "cliply",
    },
    ftp: {
      type: "ftp",
      host: SAVED_FTP_HOST,
      port: 21,
      username: "saved-user",
      password: "",
      secure: false,
      remotePath: "cliply",
    },
  };
}

/** 每次调用都返回一个全新对象引用（嵌套对象也是新的），内容与上一次相同。 */
function remoteStatus(snapshotCount: number): RemoteSyncStatus {
  return {
    provider: { type: "disabled" },
    savedProviderConfigs: savedProviderConfigs(),
    manifestExists: false,
    snapshotCount,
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
}

let statusCalls = 0;

function renderTab() {
  return render(<SyncSettingsTab draft={defaultSettingsState} updateDraft={vi.fn()} />);
}

/**
 * 走「导出同步包」路径触发 refreshSyncStatus：它会再次调用 getRemoteSyncStatus，
 * 并把返回的新状态对象写入组件状态（与真实的定期刷新路径等价）。
 * 第二次返回的 snapshotCount 变成 7，只用于确认刷新的结果已经提交到 UI，
 * 该字段不参与草稿重置的 effect 依赖。
 */
async function triggerStatusRefresh() {
  fireEvent.click(screen.getByRole("button", { name: "导出同步包" }));
  await waitFor(() => expect(settingsRepo.getRemoteSyncStatus).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(screen.getByText("7")).toBeInTheDocument());
}

describe("SyncSettingsTab 缺陷回归", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    statusCalls = 0;
    settingsRepo.getRemoteSyncStatus.mockImplementation(async () => {
      statusCalls += 1;
      return remoteStatus(statusCalls === 1 ? 0 : 7);
    });
    settingsRepo.getSyncPackageStatus.mockResolvedValue({});
    settingsRepo.exportSyncPackage.mockResolvedValue(undefined);
    dialog.save.mockResolvedValue("C:/tmp/Cliply.cliply-sync");
  });

  it("C3：WebDAV 草稿不会被状态刷新（新的同内容状态对象）冲掉", async () => {
    renderTab();
    await waitFor(() => expect(settingsRepo.getRemoteSyncStatus).toHaveBeenCalledTimes(1));

    fireEvent.click(screen.getByRole("button", { name: /^WebDAV/ }));
    const urlInput = await screen.findByLabelText("WebDAV 地址");
    // 已保存的配置先被填进表单。
    expect(urlInput).toHaveValue(SAVED_WEBDAV_URL);

    fireEvent.change(urlInput, { target: { value: "https://dav.example.com/remote" } });
    fireEvent.change(screen.getByLabelText("同步密码"), { target: { value: "s3cret" } });
    expect(urlInput).toHaveValue("https://dav.example.com/remote");

    await triggerStatusRefresh();

    // 刷新完成后用户正在编辑的地址必须保持不变。
    expect(urlInput).toHaveValue("https://dav.example.com/remote");
  });

  it("C3：FTP 草稿不会被状态刷新（新的同内容状态对象）冲掉", async () => {
    renderTab();
    await waitFor(() => expect(settingsRepo.getRemoteSyncStatus).toHaveBeenCalledTimes(1));

    fireEvent.click(screen.getByRole("button", { name: /^FTP\/FTPS/ }));
    const hostInput = await screen.findByLabelText("主机");
    expect(hostInput).toHaveValue(SAVED_FTP_HOST);

    fireEvent.change(hostInput, { target: { value: "ftp.example.com" } });
    fireEvent.change(screen.getByLabelText("同步密码"), { target: { value: "s3cret" } });
    expect(hostInput).toHaveValue("ftp.example.com");

    await triggerStatusRefresh();

    expect(hostInput).toHaveValue("ftp.example.com");
  });

  it("在途状态读取不会覆盖随后编辑的自动同步配置，也不会因 dirty 改变重复读取", async () => {
    let resolve!: (value: RemoteSyncStatus) => void;
    settingsRepo.getRemoteSyncStatus.mockReturnValueOnce(new Promise<RemoteSyncStatus>((done) => { resolve = done; }));
    const { result } = renderHook(() => useSyncSettings());
    await waitFor(() => expect(settingsRepo.getRemoteSyncStatus).toHaveBeenCalledTimes(1));
    act(() => {
      result.current.handleAutoSyncEnabledChange(true);
      result.current.handleAutoSyncIntervalChange(17);
    });
    await act(async () => resolve(remoteStatus(7)));
    expect(result.current.remoteSyncStatus.snapshotCount).toBe(7);
    expect(result.current.autoSyncEnabled).toBe(true);
    expect(result.current.autoSyncIntervalMinutes).toBe(17);
    expect(settingsRepo.getRemoteSyncStatus).toHaveBeenCalledTimes(1);
  });
});