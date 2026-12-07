import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { GlobalToast } from "@/components/common/Toast";

describe("Toast effect 依赖与计时器", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => { cleanup(); vi.useRealTimers(); });

  it("同内容新引用不会无限延长提示，关闭时调用最新回调", () => {
    const previousClose = vi.fn();
    const latestClose = vi.fn();
    const toast = { id: "same", title: "已复制", durationMs: 1000 };
    const { rerender } = render(<GlobalToast toast={toast} onClose={previousClose} />);
    act(() => vi.advanceTimersByTime(600));
    rerender(<GlobalToast toast={{ ...toast }} onClose={latestClose} />);
    act(() => vi.advanceTimersByTime(400));
    expect(screen.getByRole("status")).toHaveAttribute("data-phase", "closing");
    act(() => vi.advanceTimersByTime(200));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(previousClose).not.toHaveBeenCalled();
    expect(latestClose).toHaveBeenCalledTimes(1);
  });

  it("相同 ID 的新内容会更新，并取消旧提示的退出计时器", () => {
    const onClose = vi.fn();
    const { rerender } = render(<GlobalToast toast={{ id: "same", title: "旧提示", durationMs: 100 }} onClose={onClose} />);
    act(() => vi.advanceTimersByTime(100));
    rerender(<GlobalToast toast={{ id: "same", title: "新提示", tone: "error", durationMs: 1000 }} onClose={onClose} />);
    expect(screen.getByRole("alert")).toHaveTextContent("新提示");
    expect(screen.getByRole("alert")).toHaveAttribute("data-phase", "open");
    act(() => vi.advanceTimersByTime(200));
    expect(onClose).not.toHaveBeenCalled();
    expect(screen.getByRole("alert")).toBeInTheDocument();
  });

  it("卸载时取消尚未完成的退出回调", () => {
    const onClose = vi.fn();
    const { unmount } = render(<GlobalToast toast={{ title: "失败", tone: "error" }} onClose={onClose} />);
    fireEvent.click(screen.getByRole("button", { name: "关闭提示" }));
    unmount();
    act(() => vi.advanceTimersByTime(6000));
    expect(onClose).not.toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);
  });
});
