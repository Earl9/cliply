import { act, cleanup, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ClipboardItem } from "@/lib/clipboardTypes";

const mock = vi.hoisted(() => ({
  list: vi.fn(), detail: vi.fn(), remove: vi.fn(), copy: vi.fn(), paste: vi.fn(),
  plain: vi.fn(), pin: vi.fn(), settings: vi.fn(), hideWindow: vi.fn(), showManager: vi.fn(), showQuick: vi.fn(),
  handlers: new Map<string, (event: { payload: unknown }) => void>(),
}));
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
    mock.handlers.set(name, handler);
    return () => mock.handlers.delete(name);
  },
}));
vi.mock("@/lib/clipboardRepository", () => ({
  listClipboardItems: mock.list, getClipboardItemDetail: mock.detail,
  deleteClipboardItem: mock.remove, copyClipboardItem: mock.copy,
  pasteClipboardItem: mock.paste, pastePlainText: mock.plain,
  togglePinClipboardItem: mock.pin, clearClipboardHistory: vi.fn(),
  dtoToClipboardItem: (value: unknown) => value,
}));
vi.mock("@/lib/settingsRepository", () => ({
  getCliplySettings: mock.settings, setMonitoringPaused: vi.fn(), updateCliplySettings: vi.fn(),
}));
vi.mock("@/lib/debugInfo", () => ({ getCliplyDebugInfo: vi.fn() }));
vi.mock("@/lib/windowAdapter", () => ({ hideMainWindow: mock.hideWindow, toggleAlwaysOnTop: vi.fn(), showMainWindow: mock.showManager, showQuickPanel: mock.showQuick, getWindowPresentation: async () => "quick" }));
vi.mock("@/lib/updateService", () => ({ checkCliplyUpdate: vi.fn() }));
vi.mock("@/components/shell/TitleBar", () => ({ TitleBar: ({ onOpenQuickPanel }: { onOpenQuickPanel?: () => void }) => <button onClick={onOpenQuickPanel}>返回快速面板</button> }));
vi.mock("@/components/clipboard/ClipboardList", () => ({ ClipboardList: () => <div data-testid="list" tabIndex={0} /> }));
vi.mock("@/components/clipboard/ClipboardDetailPane", () => ({ ClipboardDetailPane: () => null }));
const { defaultSettingsState } = await import("@/stores/settingsStore");
const { useClipboardStore } = await import("@/stores/clipboardStore");
const { AppWindow } = await import("@/components/shell/AppWindow");

function item(id = "A", overrides: Partial<ClipboardItem> = {}): ClipboardItem {
  return {
    id, type: "text", title: id, previewText: id, fullText: `detail-${id}`, sourceApp: "test",
    copiedAt: "2026-01-01T00:00:00Z", createdAt: "2026-01-01T00:00:00Z",
    sizeBytes: 1, isPinned: false, sensitiveScore: 0, tags: [], formats: [], ...overrides,
  };
}
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: Error) => void;
  const promise = new Promise<T>((done, fail) => { resolve = done; reject = fail; });
  return { promise, resolve, reject };
}
function key(target: EventTarget, key: string, init: KeyboardEventInit = {}) {
  const event = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...init });
  Object.defineProperty(event, "target", { value: target });
  return event;
}
async function ready() {
  const hook = renderHook(() => useClipboardStore());
  await waitFor(() => expect(hook.result.current.selectedItem?.id).toBe("A"));
  return hook;
}
function changed() { mock.handlers.get("clipboard-items-changed")!({ payload: null }); }
function upserted(value = item("A", { isPinned: true, fullText: undefined })) {
  mock.handlers.get("clipboard-item-upserted")!({ payload: value });
}
const shortcuts = [
  ["Delete", {}, "remove"], ["Enter", {}, "paste"],
  ["Enter", { shiftKey: true }, "plain"], ["p", { ctrlKey: true }, "pin"],
  ["c", { ctrlKey: true }, "copy"],
] as const;
beforeEach(() => {
  vi.resetAllMocks();
  mock.handlers.clear();
  mock.settings.mockResolvedValue(defaultSettingsState);
  mock.list.mockResolvedValue([item("A", { fullText: undefined })]);
  mock.detail.mockResolvedValue(item());
  for (const command of [mock.remove, mock.copy, mock.paste, mock.plain]) command.mockResolvedValue(undefined);
  mock.pin.mockResolvedValue(item("A", { isPinned: true }));
});
afterEach(() => { cleanup(); vi.restoreAllMocks(); });

describe("键盘输入隔离", () => {
  it.each(["input", "textarea", "editable", "editable-child", "editable-svg", "editable-plaintext"])("%s 中应用快捷键保持编辑行为", async (kind) => {
    const { result } = await ready();
    let target: Element = document.createElement(kind === "textarea" ? "textarea" : kind === "input" ? "input" : "div");
    if (kind.startsWith("editable")) target.setAttribute("contenteditable", kind === "editable-plaintext" ? "plaintext-only" : "true");
    if (kind === "editable-child" || kind === "editable-svg") {
      const child = kind === "editable-svg"
        ? document.createElementNS("http://www.w3.org/2000/svg", "svg")
        : document.createElement("span");
      target.append(child); target = child;
    }
    for (const [name, init] of shortcuts) {
      const event = key(target, name, init);
      await act(async () => result.current.handleGlobalKeyDown(event));
      expect(event.defaultPrevented).toBe(false);
    }
    for (const [, , command] of shortcuts) expect(mock[command]).not.toHaveBeenCalled();
  });
  it.each(["isComposing", "keyCode"])("%s 组合态不执行任何列表快捷键", async (guard) => {
    const { result } = await ready();
    for (const [name, init, command] of shortcuts) {
      const event = key(document.body, name, { ...init, isComposing: guard === "isComposing" });
      if (guard === "keyCode") Object.defineProperty(event, "keyCode", { value: 229 });
      await act(async () => result.current.handleGlobalKeyDown(event));
      expect(mock[command]).not.toHaveBeenCalled();
      expect(event.defaultPrevented).toBe(false);
    }
  });
  it.each(shortcuts)("列表快捷键 %s %j 仍然有效", async (name, init, command) => {
    const { result } = await ready();
    const event = key(document.body, name, init);
    await act(async () => result.current.handleGlobalKeyDown(event));
    expect(mock[command]).toHaveBeenCalledWith("A");
    expect(event.defaultPrevented).toBe(true);
  });
  it("原生选中文字的复制和已消费事件不会执行应用操作", async () => {
    const { result } = await ready();
    vi.spyOn(window, "getSelection").mockReturnValue({ isCollapsed: false, toString: () => "selection" } as Selection);
    const copy = key(document.body, "c", { ctrlKey: true });
    const consumed = key(document.body, "Delete");
    consumed.preventDefault();
    act(() => { result.current.handleGlobalKeyDown(copy); result.current.handleGlobalKeyDown(consumed); });
    expect(mock.copy).not.toHaveBeenCalled();
    expect(mock.remove).not.toHaveBeenCalled();
    expect(copy.defaultPrevented).toBe(false);
  });
});

describe("同一条目详情刷新", () => {
  it.each([changed, upserted])("%s 通知刷新相同 ID 的固定状态和完整内容", async (notify) => {
    const { result } = await ready();
    await waitFor(() => expect(result.current.state.detail?.fullText).toBe("detail-A"));
    const updated = item("A", { isPinned: true, fullText: "new-content" });
    mock.list.mockResolvedValue([item("A", { isPinned: true, fullText: undefined })]);
    mock.detail.mockResolvedValue(updated);
    await act(async () => notify());
    await waitFor(() => expect(result.current.selectedItem?.fullText).toBe("new-content"));
    expect(result.current.selectedItem?.isPinned).toBe(true);
  });
  it("旧请求晚返回不能覆盖新详情", async () => {
    const stale = deferred<ClipboardItem>();
    mock.detail.mockReturnValueOnce(stale.promise);
    const { result } = await ready();
    await waitFor(() => expect(mock.detail).toHaveBeenCalledTimes(1));
    mock.detail.mockResolvedValue(item("A", { isPinned: true, fullText: "latest" }));
    await act(async () => changed());
    await waitFor(() => expect(result.current.selectedItem?.fullText).toBe("latest"));
    await act(async () => stale.resolve(item()));
    expect(result.current.selectedItem?.fullText).toBe("latest");
    expect(result.current.selectedItem?.isPinned).toBe(true);
  });
  it.each([changed, upserted])("%s 同一事件轮次的旧请求也不能恢复详情", async (notify) => {
    const stale = deferred<ClipboardItem>(); const fresh = deferred<ClipboardItem>();
    mock.detail.mockReturnValueOnce(stale.promise).mockReturnValueOnce(fresh.promise);
    const { result } = await ready();
    await waitFor(() => expect(mock.detail).toHaveBeenCalledTimes(1));
    await act(async () => { notify(); stale.resolve(item("A", { fullText: "stale" })); });
    expect(result.current.state.detail).toBeNull();
    await act(async () => fresh.resolve(item("A", { fullText: "fresh" })));
    expect(result.current.selectedItem?.fullText).toBe("fresh");
  });
  it("条目消失时不会被在途详情恢复", async () => {
    const refresh = deferred<ClipboardItem>();
    const stale = deferred<ClipboardItem>();
    mock.detail.mockReturnValueOnce(stale.promise);
    const { result } = await ready();
    await waitFor(() => expect(mock.detail).toHaveBeenCalledTimes(1));
    mock.list.mockResolvedValue([]); mock.detail.mockReturnValue(refresh.promise);
    await act(async () => changed());
    await waitFor(() => expect(result.current.selectedItem).toBeNull());
    await act(async () => { refresh.resolve(item()); stale.resolve(item()); });
    expect(result.current.selectedItem).toBeNull();
  });
  it.each([changed, upserted])("%s 刷新失败不污染列表，也不保留旧正文", async (notify) => {
    const { result } = await ready();
    await waitFor(() => expect(result.current.state.detail?.fullText).toBe("detail-A"));
    mock.detail.mockRejectedValue(new Error("read failed"));
    await act(async () => notify());
    await waitFor(() => expect(result.current.state.detailErrorMessage).toBeTruthy());
    expect(result.current.state.detail).toBeNull();
    expect(result.current.state.listErrorMessage).toBeNull();
    expect(result.current.filteredItems).toHaveLength(1);
    expect(result.current.selectedItem?.fullText).toBeUndefined();
  });
  it("过期请求失败不能覆盖新详情或显示过期错误", async () => {
    const stale = deferred<ClipboardItem>();
    mock.detail.mockReturnValueOnce(stale.promise);
    const { result } = await ready();
    await waitFor(() => expect(mock.detail).toHaveBeenCalledTimes(1));
    mock.detail.mockResolvedValue(item("A", { fullText: "latest" }));
    await act(async () => changed());
    await waitFor(() => expect(result.current.selectedItem?.fullText).toBe("latest"));
    await act(async () => stale.reject(new Error("obsolete failure")));
    expect(result.current.state.detailErrorMessage).toBeNull();
    expect(result.current.state.listErrorMessage).toBeNull();
    expect(result.current.selectedItem?.fullText).toBe("latest");
  });

  it("详情已删除的响应保持列表可用且清除旧正文", async () => {
    const { result } = await ready();
    await waitFor(() => expect(result.current.state.detail).not.toBeNull());
    mock.detail.mockRejectedValue(new Error("clipboard item was not found"));
    await act(async () => changed());
    await waitFor(() => expect(mock.detail).toHaveBeenCalledTimes(2));
    expect(result.current.state.detail).toBeNull();
    expect(result.current.state.detailErrorMessage).toBeNull();
    expect(result.current.state.listErrorMessage).toBeNull();
    expect(result.current.selectedItem?.fullText).toBeUndefined();
  });
});

describe("AppWindow 实际全局键盘入口", () => {
  it("输入框/文本域/可编辑子节点事件冒泡不会触发应用命令，列表快捷键仍可用", async () => {
    render(<><AppWindow initialPresentation="manager" /><textarea aria-label="编辑正文" /><div contentEditable suppressContentEditableWarning><span data-testid="editable-child">正文</span></div></>);
    await waitFor(() => expect(mock.detail).toHaveBeenCalledWith("A"));
    for (const target of [screen.getByLabelText("搜索剪贴板"), screen.getByLabelText("编辑正文"), screen.getByTestId("editable-child")]) {
      for (const [name, init] of shortcuts) expect(fireEvent.keyDown(target, { key: name, ...init })).toBe(true);
    }
    for (const [, , command] of shortcuts) expect(mock[command]).not.toHaveBeenCalled();
    for (const [name, init, command] of shortcuts.filter(([, , command]) => command !== "remove")) {
      await act(async () => { fireEvent.keyDown(screen.getByTestId("list"), { key: name, ...init }); });
      expect(mock[command]).toHaveBeenCalledWith("A");
    }
    await act(async () => { fireEvent.keyDown(screen.getByTestId("list"), { key: "Delete" }); });
    expect(mock.remove).toHaveBeenCalledWith("A");
  });

  it.each([{ isComposing: true }, { keyCode: 229 }])("组合态 %j 在窗口入口即停止应用及窗口快捷键", async (composition) => {
    render(<AppWindow initialPresentation="manager" />);
    await waitFor(() => expect(mock.detail).toHaveBeenCalledWith("A"));
    const target = screen.getByTestId("list");
    target.focus();
    for (const [name, init] of shortcuts) {
      expect(fireEvent.keyDown(target, { key: name, ...init, ...composition })).toBe(true);
    }
    expect(fireEvent.keyDown(target, { key: "Escape", ...composition })).toBe(true);
    expect(fireEvent.keyDown(target, { key: "k", ctrlKey: true, ...composition })).toBe(true);
    expect(target).toHaveFocus();
    expect(mock.hideWindow).not.toHaveBeenCalled();
    for (const [, , command] of shortcuts) expect(mock[command]).not.toHaveBeenCalled();
  });
});

describe("AppWindow 快速面板实际入口", () => {
  it("默认快速模式不预读详情，管理入口切换并可返回", async () => {
    render(<AppWindow />);
    await screen.findByRole("button", { name: "粘贴：A" });
    expect(mock.detail).not.toHaveBeenCalled();
    expect(mock.list).toHaveBeenCalledWith(expect.objectContaining({ order: "recent", limit: 100 }));
    fireEvent.click(screen.getByRole("button", { name: "历史管理" }));
    await screen.findByTestId("list");
    expect(mock.showManager).toHaveBeenCalledOnce();
    await waitFor(() => expect(mock.detail).toHaveBeenCalledWith("A"));
    fireEvent.click(screen.getByRole("button", { name: "返回快速面板" }));
    await screen.findByRole("region", { name: "快速粘贴面板" });
    expect(mock.showQuick).toHaveBeenCalledOnce();
  });

  it("卡片动作通过真实 store 分发，快速重开事件清空搜索并回到最近", async () => {
    render(<AppWindow />);
    fireEvent.click(await screen.findByRole("button", { name: "粘贴：A" }));
    await waitFor(() => expect(mock.paste).toHaveBeenCalledWith("A"));
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "关键词" } });
    fireEvent.click(screen.getByRole("tab", { name: "固定" }));
    await act(async () => { mock.handlers.get("cliply-quick-opened")!({ payload: null }); });
    expect(screen.getByRole("textbox")).toHaveValue("");
    expect(screen.getByRole("tab", { name: "最近" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("region", { name: "快速粘贴面板" })).toHaveFocus();
    expect(mock.detail).not.toHaveBeenCalled();
  });
});
