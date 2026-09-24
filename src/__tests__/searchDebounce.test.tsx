import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ClipboardSearchBar } from "@/components/clipboard/ClipboardSearchBar";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("an external query replaces pending input while later typing stays debounced", () => {
  vi.useFakeTimers();
  const onQueryChange = vi.fn();
  const { rerender } = render(<ClipboardSearchBar query="" onQueryChange={onQueryChange} />);
  const input = screen.getByLabelText("搜索剪贴板");

  fireEvent.change(input, { target: { value: "pending input" } });
  rerender(<ClipboardSearchBar query="source app" onQueryChange={onQueryChange} />);
  expect(input).toHaveValue("source app");
  act(() => vi.advanceTimersByTime(150));
  expect(onQueryChange).not.toHaveBeenCalled();

  fireEvent.change(input, { target: { value: "new input" } });
  expect(input).toHaveValue("new input");
  expect(onQueryChange).not.toHaveBeenCalled();
  act(() => vi.advanceTimersByTime(150));
  expect(onQueryChange).toHaveBeenCalledExactlyOnceWith("new input");
});
