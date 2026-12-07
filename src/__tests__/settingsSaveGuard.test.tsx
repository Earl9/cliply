import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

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
const debugInfo = vi.hoisted(() => ({
  getCliplyDebugInfo: vi.fn(),
  openCliplyLogDirectory: vi.fn(),
}));
const updateService = vi.hoisted(() => ({
  checkForUpdates: vi.fn(),
  downloadAndInstallUpdate: vi.fn(),
  restartApp: vi.fn(),
}));
const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
const tauriCore = vi.hoisted(() => ({ isTauri: vi.fn(() => true) }));

vi.mock("@/lib/settingsRepository", () => settingsRepo);
vi.mock("@/lib/debugInfo", () => debugInfo);
vi.mock("@/lib/updateService", () => updateService);
vi.mock("@tauri-apps/plugin-dialog", () => dialog);
vi.mock("@tauri-apps/api/core", () => tauriCore);

// vitest 未开启 globals，@testing-library/react 不会自动清理 DOM，显式清理避免跨用例残留。
afterEach(cleanup);

const { defaultSettingsState } = await import("@/stores/settingsStore");
const { SettingsDialog } = await import("@/components/settings/SettingsDialog");

describe("SettingsDialog 缺陷回归", () => {
  it.each(["quick", "manager"] as const)("从 %s 切换默认唤起窗口时仅在保存后提交", async (initial) => {
    const onSave = vi.fn(async () => {});
    render(
      <SettingsDialog open settings={{ ...defaultSettingsState, defaultWindowPresentation: initial }}
        onSave={onSave} onClose={vi.fn()} onClearHistory={vi.fn()} />,
    );

    const toggle = screen.getByRole("checkbox", { name: "默认唤起历史管理大窗" });
    expect(toggle).toHaveProperty("checked", initial === "manager");
    fireEvent.click(toggle);
    expect(onSave).not.toHaveBeenCalled();
    await act(async () => { fireEvent.click(screen.getByRole("button", { name: "保存设置" })); });
    expect(onSave).toHaveBeenCalledWith(expect.objectContaining({
      defaultWindowPresentation: initial === "quick" ? "manager" : "quick",
    }));
  });

  it("设置窗口可以关闭后重新打开", () => {
    const props = {
      settings: defaultSettingsState,
      onClose: vi.fn(),
      onSave: vi.fn(async () => {}),
      onClearHistory: vi.fn(),
    };
    const { rerender } = render(<SettingsDialog {...props} open={false} />);
    expect(screen.queryByRole("button", { name: "保存设置" })).not.toBeInTheDocument();
    rerender(<SettingsDialog {...props} open />);
    expect(screen.getByRole("button", { name: "保存设置" })).toBeEnabled();
    rerender(<SettingsDialog {...props} open={false} />);
    expect(screen.queryByRole("button", { name: "保存设置" })).not.toBeInTheDocument();
    rerender(<SettingsDialog {...props} open />);
    expect(screen.getByRole("button", { name: "保存设置" })).toBeEnabled();
  });

  it("C6：同一个同步块内连续两次点击保存只触发一次 onSave", async () => {
    const onSave = vi.fn<() => Promise<void>>(() => new Promise<void>(() => {}));
    const onClose = vi.fn();

    render(
      <SettingsDialog
        open
        settings={defaultSettingsState}
        onClose={onClose}
        onSave={onSave}
        onClearHistory={vi.fn()}
      />,
    );

    const saveButton = screen.getByRole("button", { name: "保存设置" });

    // 两次点击放在同一个 act 作用域内：第一次点击的 setSavingSettings(true) 尚未提交，
    // 第二次点击仍会进入 handleSaveSettings，此时唯一能拦住重复保存的就是 savingRef。
    act(() => {
      fireEvent.click(saveButton);
      fireEvent.click(saveButton);
    });

    expect(onSave).toHaveBeenCalledTimes(1);
    expect(onClose).not.toHaveBeenCalled();
  });

  it("C6：保存完成后可以再次保存（守卫不会永久锁死）", async () => {
    let resolveSave: () => void = () => {};
    const onSave = vi.fn<() => Promise<void>>(
      () =>
        new Promise<void>((resolve) => {
          resolveSave = resolve;
        }),
    );

    render(
      <SettingsDialog
        open
        settings={defaultSettingsState}
        onClose={vi.fn()}
        onSave={onSave}
        onClearHistory={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "保存设置" }));
    expect(onSave).toHaveBeenCalledTimes(1);

    resolveSave();
    await waitFor(() => expect(screen.getByRole("button", { name: "保存设置" })).toBeEnabled());

    fireEvent.click(screen.getByRole("button", { name: "保存设置" }));
    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(2));
  });
});
