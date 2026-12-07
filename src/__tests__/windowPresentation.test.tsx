import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { WindowPresentation } from "@/lib/windowAdapter";
const mock = vi.hoisted(() => ({ get: vi.fn(), manager: vi.fn(), quick: vi.fn(), handler: null as null | ((event: { payload: string }) => void), unlisten: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async (_name: string, handler: typeof mock.handler) => { mock.handler = handler; return mock.unlisten; } }));
vi.mock("@/lib/windowAdapter", () => ({ getWindowPresentation: mock.get, showMainWindow: mock.manager, showQuickPanel: mock.quick }));
import { useWindowPresentation } from "@/stores/useWindowPresentation";
beforeEach(() => { vi.resetAllMocks(); mock.get.mockResolvedValue("quick"); mock.manager.mockResolvedValue(undefined); mock.quick.mockResolvedValue(undefined); });
afterEach(cleanup);

it("defaults to quick and switches manager/back without replacing the window", async () => {
  const { result } = renderHook(() => useWindowPresentation());
  await waitFor(() => expect(mock.get).toHaveBeenCalled());
  expect(result.current.presentation).toBe("quick");
  await act(async () => { await result.current.requestPresentation("manager"); });
  expect(mock.manager).toHaveBeenCalledOnce(); expect(result.current.presentation).toBe("manager");
  await act(async () => { await result.current.requestPresentation("quick"); });
  expect(mock.quick).toHaveBeenCalledOnce(); expect(result.current.presentation).toBe("quick");
});

it("a late initial read cannot undo a newer native mode event", async () => {
  let resolve!: (mode: WindowPresentation) => void;
  mock.get.mockReturnValue(new Promise<WindowPresentation>((done) => { resolve = done; }));
  const { result } = renderHook(() => useWindowPresentation());
  await waitFor(() => expect(mock.get).toHaveBeenCalled());
  await act(async () => { mock.handler!({ payload: "manager" }); resolve("quick"); });
  expect(result.current.presentation).toBe("manager");
});

it("failed resizing keeps the current presentation and displays an error", async () => {
  mock.manager.mockRejectedValue(new Error("resize"));
  const { result, unmount } = renderHook(() => useWindowPresentation());
  await waitFor(() => expect(mock.get).toHaveBeenCalled());
  await act(async () => { expect(await result.current.requestPresentation("manager")).toBe(false); });
  expect(result.current.presentation).toBe("quick"); expect(result.current.presentationError).toBeTruthy();
  unmount(); expect(mock.unlisten).toHaveBeenCalledOnce();
});
