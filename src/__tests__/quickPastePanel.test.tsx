import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { QuickPastePanel, type QuickPastePanelProps } from "@/components/clipboard/QuickPastePanel";
import type { ClipboardItem } from "@/lib/clipboardTypes";
import { startMainWindowDragging, startMainWindowResizing } from "@/lib/windowAdapter";

vi.mock("@/lib/windowAdapter", () => ({
  startMainWindowDragging: vi.fn().mockResolvedValue(undefined),
  startMainWindowResizing: vi.fn().mockResolvedValue(undefined),
}));

const item = (id: string, extra: Partial<ClipboardItem> = {}): ClipboardItem => ({
  id, title: id, previewText: `内容 ${id}`, type: "text", sourceApp: "测试编辑器",
  copiedAt: "2026-11-11T08:00:00Z", createdAt: "2026-11-11T08:00:00Z",
  isPinned: false, sizeBytes: 10, sensitiveScore: 0, formats: [], tags: [], ...extra,
});
const items = [item("A"), item("B", { isPinned: true }), item("图片", { type: "image", previewText: "" })];
function setup(overrides: Partial<QuickPastePanelProps> = {}) {
  const props: QuickPastePanelProps = {
    items, selectedId: "A", query: "", filter: "all", loading: false,
    errorMessage: null, monitoringPaused: false, shortcut: "Alt+V",
    onQueryChange: vi.fn(), onFilterChange: vi.fn(), onSelectItem: vi.fn(), onAction: vi.fn(),
    onOpenManager: vi.fn(), onOpenSettings: vi.fn(), onHide: vi.fn(),
    onToggleMonitoring: vi.fn(), onClearHistory: vi.fn(), ...overrides,
  };
  return { props, ...render(<QuickPastePanel {...props} />) };
}
afterEach(() => { cleanup(); vi.clearAllMocks(); });

it("点击卡片粘贴；固定和菜单按钮不冒泡粘贴", () => {
  const { props } = setup();
  fireEvent.click(screen.getByRole("button", { name: "粘贴：A" }));
  expect(props.onAction).toHaveBeenLastCalledWith("paste", "A");
  vi.mocked(props.onAction).mockClear();
  fireEvent.click(screen.getByRole("button", { name: "固定：A" }));
  expect(props.onAction).toHaveBeenCalledExactlyOnceWith("togglePin", "A");
  fireEvent.click(screen.getByRole("button", { name: "更多操作：A" }));
  expect(props.onAction).toHaveBeenCalledTimes(1);
  fireEvent.click(screen.getByRole("menuitem", { name: "复制" }));
  expect(props.onAction).toHaveBeenLastCalledWith("copy", "A");
  fireEvent.click(screen.getByRole("button", { name: "更多操作：A" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "无格式粘贴" }));
  expect(props.onAction).toHaveBeenLastCalledWith("pastePlain", "A");
  fireEvent.click(screen.getByRole("button", { name: "更多操作：B" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "删除记录" }));
  expect(props.onAction).toHaveBeenLastCalledWith("delete", "B");
});

it("列表支持方向键和快捷键，搜索框保留原生编辑键", () => {
  const { props } = setup();
  const panel = screen.getByRole("region", { name: "快速粘贴面板" });
  expect(panel).toHaveFocus();
  fireEvent.keyDown(panel, { key: "ArrowDown" });
  expect(props.onSelectItem).toHaveBeenLastCalledWith("B");
  expect(screen.getByRole("button", { name: "粘贴：B" })).toHaveFocus();
  for (const [key, modifier, action] of [
    ["Enter", {}, "paste"], ["Enter", { shiftKey: true }, "pastePlain"],
    ["c", { ctrlKey: true }, "copy"], ["p", { ctrlKey: true }, "togglePin"], ["Delete", {}, "delete"],
  ] as const) {
    fireEvent.keyDown(panel, { key, ...modifier });
    expect(props.onAction).toHaveBeenLastCalledWith(action, "A");
  }
  vi.mocked(props.onAction).mockClear();
  const search = screen.getByRole("textbox", { name: "搜索剪贴板" });
  search.focus();
  for (const key of ["Enter", "Delete", "c", "p", "ArrowLeft", "ArrowUp"]) {
    expect(fireEvent.keyDown(search, { key, ctrlKey: key === "c" || key === "p" })).toBe(true);
  }
  expect(props.onAction).not.toHaveBeenCalled();
  fireEvent.keyDown(search, { key: "ArrowDown" });
  expect(screen.getByRole("button", { name: "粘贴：A" })).toHaveFocus();
  fireEvent.keyDown(panel, { key: "k", ctrlKey: true });
  expect(search).toHaveFocus();
});

it.each([{ isComposing: true }, { keyCode: 229 }])("IME %j 不执行粘贴、删除、切换焦点或隐藏", composition => {
  const { props } = setup();
  const panel = screen.getByRole("region", { name: "快速粘贴面板" });
  const search = screen.getByRole("textbox");
  for (const target of [panel, search]) {
    for (const key of ["Enter", "Delete", "Escape", "ArrowDown", "k"]) {
      expect(fireEvent.keyDown(target, { key, ctrlKey: key === "k", ...composition })).toBe(true);
    }
  }
  expect(props.onAction).not.toHaveBeenCalled();
  expect(props.onSelectItem).not.toHaveBeenCalled();
  expect(props.onHide).not.toHaveBeenCalled();
  expect(panel).toHaveFocus();
});

it("Escape 先关闭菜单、再清搜索，空搜索才隐藏", () => {
  const { props, rerender } = setup({ query: "关键词" });
  const panel = screen.getByRole("region", { name: "快速粘贴面板" });
  fireEvent.click(screen.getByRole("button", { name: "更多操作：A" }));
  fireEvent.keyDown(panel, { key: "Escape" });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(props.onQueryChange).not.toHaveBeenCalled();
  fireEvent.keyDown(panel, { key: "Escape" });
  expect(props.onQueryChange).toHaveBeenCalledWith("");
  expect(props.onHide).not.toHaveBeenCalled();
  rerender(<QuickPastePanel {...props} query="" />);
  fireEvent.keyDown(panel, { key: "Escape" });
  expect(props.onHide).toHaveBeenCalledOnce();
});

it("标签、历史管理、设置和清空确认均转交给现有入口", () => {
  const { props } = setup();
  fireEvent.click(screen.getByRole("tab", { name: "固定" }));
  expect(props.onFilterChange).toHaveBeenCalledWith("pinned");
  fireEvent.click(screen.getByRole("tab", { name: "最近" }));
  expect(props.onFilterChange).toHaveBeenCalledWith("all");
  fireEvent.click(screen.getByRole("button", { name: "历史管理" }));
  expect(props.onOpenManager).toHaveBeenCalledOnce();
  for (const [name, callback] of [["设置", props.onOpenSettings], ["清空未固定记录…", props.onClearHistory], ["暂停监听", props.onToggleMonitoring]] as const) {
    fireEvent.click(screen.getByRole("button", { name: "面板菜单" }));
    fireEvent.click(screen.getByRole("menuitem", { name }));
    expect(callback).toHaveBeenCalledOnce();
  }
  expect(props.onAction).not.toHaveBeenCalled();
});

it("空列表、搜索无结果、固定空态、加载、失败和暂停状态可见", () => {
  const { props, rerender } = setup({ items: [] });
  expect(screen.getByText("剪贴板还没有内容")).toBeInTheDocument();
  rerender(<QuickPastePanel {...props} query="none" />);
  expect(screen.getByText("没有找到匹配记录")).toBeInTheDocument();
  rerender(<QuickPastePanel {...props} filter="pinned" />);
  expect(screen.getByText("还没有固定记录")).toBeInTheDocument();
  rerender(<QuickPastePanel {...props} loading />);
  expect(within(screen.getByRole("status")).getByText("正在读取剪贴板…")).toBeInTheDocument();
  rerender(<QuickPastePanel {...props} errorMessage="测试读取失败" />);
  expect(screen.getByRole("alert")).toHaveTextContent("测试读取失败");
  rerender(<QuickPastePanel {...props} monitoringPaused />);
  expect(screen.getByText("监听已暂停")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "恢复" }));
  expect(props.onToggleMonitoring).toHaveBeenCalledOnce();
});

it("图片无缩略图时给出占位并使用图片路径粘贴文案", () => {
  setup();
  expect(screen.getByText("图片暂未下载")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "更多操作：图片" }));
  expect(screen.getByRole("menuitem", { name: "粘贴图片路径" })).toBeInTheDocument();
});

it("更多菜单不会改变选中项并引发自动滚动，主动滚动会关闭菜单", () => {
  const { props } = setup();
  fireEvent.click(screen.getByRole("button", { name: "更多操作：B" }));
  expect(props.onSelectItem).not.toHaveBeenCalled();
  expect(screen.getByRole("menu", { name: "记录操作" })).toBeInTheDocument();
  fireEvent.scroll(screen.getByLabelText("剪贴板记录"));
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
});

it("更多菜单将焦点移到首个可用项，允许方向键选择并在 Escape 后返回按钮", () => {
  const { props } = setup();
  const trigger = screen.getByRole("button", { name: "更多操作：B" });
  fireEvent.click(trigger);
  const copy = screen.getByRole("menuitem", { name: "复制" });
  const pastePlain = screen.getByRole("menuitem", { name: "无格式粘贴" });
  const remove = screen.getByRole("menuitem", { name: "删除记录" });
  expect(copy).toHaveFocus();
  fireEvent.keyDown(copy, { key: "ArrowDown" });
  expect(pastePlain).toHaveFocus();
  fireEvent.keyDown(pastePlain, { key: "End" });
  expect(remove).toHaveFocus();
  fireEvent.keyDown(remove, { key: "ArrowDown" });
  expect(copy).toHaveFocus();
  fireEvent.keyDown(copy, { key: "Escape" });
  expect(trigger).toHaveFocus();
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(props.onAction).not.toHaveBeenCalled();
  expect(props.onHide).not.toHaveBeenCalled();
});

it("清空搜索后可以继续输入，菜单中按 Ctrl+K 会关闭菜单并聚焦搜索", () => {
  const { props } = setup({ query: "查找" });
  const search = screen.getByRole("textbox");
  const clear = screen.getByRole("button", { name: "清空搜索" });
  clear.focus();
  fireEvent.click(clear);
  expect(props.onQueryChange).toHaveBeenCalledWith("");
  expect(search).toHaveFocus();
  fireEvent.click(screen.getByRole("button", { name: "面板菜单" }));
  fireEvent.keyDown(screen.getByRole("menuitem", { name: "历史管理" }), { key: "k", ctrlKey: true });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(search).toHaveFocus();
  fireEvent.keyDown(search, { key: "Escape" });
  expect(search).toHaveFocus();
});

it("标题、图标和空白处可左键拖动，按钮和右键不触发拖动", () => {
  const { props, container } = setup();
  const header = container.querySelector("header")!;
  fireEvent.mouseDown(header, { button: 0 });
  fireEvent.mouseDown(screen.getByText("剪贴板"), { button: 0 });
  fireEvent.mouseDown(header.querySelector("svg path")!, { button: 0 });
  expect(startMainWindowDragging).toHaveBeenCalledTimes(3);
  fireEvent.mouseDown(header, { button: 2 });
  const manager = screen.getByRole("button", { name: "历史管理" });
  fireEvent.mouseDown(manager.querySelector("svg")!, { button: 0 });
  fireEvent.click(manager);
  expect(startMainWindowDragging).toHaveBeenCalledTimes(3);
  expect(props.onOpenManager).toHaveBeenCalledOnce();
  expect(props.onAction).not.toHaveBeenCalled();
});

it("右下角左键调整尺寸，缩放会关闭菜单且不执行粘贴", () => {
  const { props } = setup();
  const handle = screen.getByRole("button", { name: "调整窗口大小" });
  fireEvent.mouseDown(handle, { button: 2 });
  expect(startMainWindowResizing).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "面板菜单" }));
  fireEvent.mouseDown(handle, { button: 0 });
  expect(startMainWindowResizing).toHaveBeenCalledOnce();
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "更多操作：A" }));
  fireEvent.resize(window);
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(props.onAction).not.toHaveBeenCalled();
});
