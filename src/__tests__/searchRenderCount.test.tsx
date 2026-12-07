import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

// 统计各面板被渲染的次数：每次进入组件函数体就 +1。
const counts = vi.hoisted(() => ({ titleBar: 0, list: 0, detail: 0, footer: 0 }));

vi.mock("@/components/shell/TitleBar", () => ({
  TitleBar: () => {
    counts.titleBar += 1;
    return null;
  },
}));
vi.mock("@/components/clipboard/ClipboardList", () => ({
  ClipboardList: () => {
    counts.list += 1;
    return null;
  },
}));
vi.mock("@/components/clipboard/ClipboardDetailPane", () => ({
  ClipboardDetailPane: () => {
    counts.detail += 1;
    return null;
  },
}));
vi.mock("@/components/shell/FooterShortcuts", () => ({
  FooterShortcuts: () => {
    counts.footer += 1;
    return null;
  },
}));
vi.mock("@/components/shell/PrivacyBanner", () => ({ PrivacyBanner: () => null }));
vi.mock("@/components/common/ContextMenu", () => ({ ContextMenu: () => null }));
vi.mock("@/components/common/ImageViewer", () => ({ ImageViewer: () => null }));
vi.mock("@/components/common/Toast", () => ({ GlobalToast: () => null }));
vi.mock("@/components/common/ConfirmDialog", () => ({ ConfirmDialog: () => null }));

const repository = vi.hoisted(() => ({
  listClipboardItems: vi.fn(),
  getClipboardItemDetail: vi.fn(),
  deleteClipboardItem: vi.fn(),
  togglePinClipboardItem: vi.fn(),
  clearClipboardHistory: vi.fn(),
  copyClipboardItem: vi.fn(),
  pasteClipboardItem: vi.fn(),
  pastePlainText: vi.fn(),
  dtoToClipboardItem: vi.fn(),
}));

vi.mock("@/lib/clipboardRepository", () => repository);
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
vi.mock("@/lib/mockClipboardItems", () => ({ mockClipboardItems: [] }));
vi.mock("@/lib/debugInfo", () => ({ getCliplyDebugInfo: vi.fn() }));
vi.mock("@/lib/updateService", () => ({ checkCliplyUpdate: vi.fn(async () => null) }));
vi.mock("@/lib/windowAdapter", () => ({
  hideMainWindow: vi.fn(async () => {}),
  toggleAlwaysOnTop: vi.fn(async () => {}),
  showMainWindow: vi.fn(async () => {}),
  minimizeMainWindow: vi.fn(async () => {}),
  isMainWindowMaximized: vi.fn(async () => false),
  toggleMainWindowMaximize: vi.fn(async () => {}),
  hideCurrentWindowFallback: vi.fn(async () => {}),
}));

const settingsRepo = vi.hoisted(() => ({
  getCliplySettings: vi.fn(),
  setMonitoringPaused: vi.fn(),
  updateCliplySettings: vi.fn(),
}));
vi.mock("@/lib/settingsRepository", () => settingsRepo);

const { defaultSettingsState } = await import("@/stores/settingsStore");
const { AppWindow } = await import("@/components/shell/AppWindow");

describe("E1 store 细粒度更新", () => {
  it("输入一个搜索字符不会连带重渲染标题栏/列表/详情/底栏", async () => {
    repository.listClipboardItems.mockResolvedValue([]);
    repository.getClipboardItemDetail.mockResolvedValue(null);
    settingsRepo.getCliplySettings.mockResolvedValue(defaultSettingsState);

    render(<AppWindow initialPresentation="manager" />);
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });

    const input = screen.getByLabelText("搜索剪贴板") as HTMLInputElement;

    // 第一次按键，并让所有已排队的微任务落定，作为计数基线。
    fireEvent.change(input, { target: { value: "a" } });
    await act(async () => {
      await Promise.resolve();
    });

    const baseline = { ...counts };

    // 再输入一个字符。
    fireEvent.change(input, { target: { value: "ab" } });

    // 输入框自身立即回显……
    expect(input.value).toBe("ab");
    // ……但其他面板没有被牵连重渲染（这正是原来每次按键都发生的开销）。
    expect(counts.titleBar).toBe(baseline.titleBar);
    expect(counts.list).toBe(baseline.list);
    expect(counts.detail).toBe(baseline.detail);
    expect(counts.footer).toBe(baseline.footer);
  });
});
