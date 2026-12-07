import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, expect, it, vi } from "vitest";
import { ConfirmDialog } from "@/components/common/ConfirmDialog";
import { AboutDialog } from "@/components/settings/AboutDialog";

vi.mock("@/lib/debugInfo", () => ({ getCliplyDebugInfo: vi.fn(async () => null) }));

// jsdom 尚未实现模态接口，测试应用对原生打开、关闭和键盘事件的处理。
const showModal = vi.fn(function (this: HTMLDialogElement) { this.open = true; });
const close = vi.fn(function (this: HTMLDialogElement) { this.open = false; });
beforeAll(() => {
  Object.assign(HTMLDialogElement.prototype, { showModal, close });
});
afterEach(() => { cleanup(); vi.clearAllMocks(); });
afterAll(() => {
  Reflect.deleteProperty(HTMLDialogElement.prototype, "showModal");
  Reflect.deleteProperty(HTMLDialogElement.prototype, "close");
});

it("清空提示聚焦取消，按 Escape 只取消当前操作", () => {
  const onClose = vi.fn();
  const onConfirm = vi.fn();
  const backgroundKey = vi.fn();
  const { unmount } = render(
    <div onKeyDown={backgroundKey}>
      <ConfirmDialog open danger title="清空历史？" description="保留固定记录。"
        onConfirm={onConfirm} onClose={onClose} />
    </div>,
  );
  expect(showModal).toHaveBeenCalledOnce();
  expect(screen.getByRole("alertdialog", { name: "清空历史？" })).toHaveAccessibleDescription("保留固定记录。");
  const cancel = screen.getByRole("button", { name: "取消" });
  expect(cancel).toHaveFocus();
  fireEvent.keyDown(cancel, { key: "Escape", isComposing: true });
  expect(onClose).not.toHaveBeenCalled();
  fireEvent.keyDown(cancel, { key: "Escape" });
  expect(onClose).toHaveBeenCalledOnce();
  expect(onConfirm).not.toHaveBeenCalled();
  expect(backgroundKey).not.toHaveBeenCalled();
  unmount();
  expect(close).toHaveBeenCalledOnce();
});

it("关于窗口响应原生取消请求", () => {
  const onClose = vi.fn();
  render(<AboutDialog open onClose={onClose} />);
  const dialog = screen.getByRole("dialog", { name: "Cliply" });
  fireEvent(dialog, new Event("cancel", { cancelable: true }));
  expect(onClose).toHaveBeenCalledOnce();
});
