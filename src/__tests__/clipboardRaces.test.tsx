import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  list: vi.fn(),
  detail: vi.fn(),
  settings: vi.fn(),
  remove: vi.fn(),
  handlers: new Map<string, (event: { payload: unknown }) => void>(),
}));

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: (event: { payload: unknown }) => void) => {
    mocks.handlers.set(name, handler);
    return () => mocks.handlers.delete(name);
  }),
}));
vi.mock("@/lib/clipboardRepository", () => ({
  listClipboardItems: mocks.list,
  getClipboardItemDetail: mocks.detail,
  dtoToClipboardItem: (value: unknown) => value,
  clearClipboardHistory: vi.fn(),
  copyClipboardItem: vi.fn(),
  deleteClipboardItem: mocks.remove,
  pasteClipboardItem: vi.fn(),
  pastePlainText: vi.fn(),
  togglePinClipboardItem: vi.fn(),
}));
vi.mock("@/lib/settingsRepository", () => ({
  getCliplySettings: mocks.settings,
  setMonitoringPaused: vi.fn(),
  updateCliplySettings: vi.fn(),
}));
vi.mock("@/lib/debugInfo", () => ({ getCliplyDebugInfo: vi.fn() }));

const { defaultSettingsState } = await import("@/stores/settingsStore");
const { useClipboardStore } = await import("@/stores/clipboardStore");

function item(id: string) {
  return {
    id, type: "text" as const, title: id, previewText: id, sourceApp: "audit",
    copiedAt: "2026-09-23T00:00:00Z", createdAt: "2026-09-23T00:00:00Z",
    sizeBytes: 1, isPinned: false, sensitiveScore: 0, tags: [], formats: [],
  };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((res) => { resolve = res; });
  return { promise, resolve };
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.handlers.clear();
  mocks.list.mockReset();
  mocks.detail.mockResolvedValue(null);
  mocks.remove.mockReset().mockResolvedValue(undefined);
  mocks.settings.mockResolvedValue(defaultSettingsState);
});
afterEach(cleanup);

it("clearing an in-flight search must stop showing the loading skeleton", async () => {
  const search = deferred<ReturnType<typeof item>[]>();
  mocks.list.mockResolvedValueOnce([item("A")]).mockReturnValueOnce(search.promise);
  const { result } = renderHook(() => useClipboardStore());
  await waitFor(() => expect(result.current.state.loading).toBe(false));

  act(() => result.current.setQuery("pending"));
  expect(result.current.state.loading).toBe(true);
  act(() => result.current.setQuery(""));
  expect(result.current.state.loading).toBe(false);
  await act(async () => { search.resolve([item("A")]); });

  expect(result.current.state.loading).toBe(false);
});

it("a stale full refresh must preserve newer clipboard upsert events", async () => {
  const refresh = deferred<ReturnType<typeof item>[]>();
  mocks.list.mockResolvedValueOnce([item("A")]).mockReturnValueOnce(refresh.promise);
  const { result } = renderHook(() => useClipboardStore());
  await waitFor(() => expect(result.current.state.items).toHaveLength(1));

  act(() => mocks.handlers.get("clipboard-items-changed")!({ payload: null }));
  await waitFor(() => expect(mocks.list).toHaveBeenCalledTimes(2));
  act(() => mocks.handlers.get("clipboard-item-upserted")!({ payload: item("C") }));
  expect(result.current.state.items.map((entry) => entry.id)).toContain("C");
  await act(async () => { refresh.resolve([item("A")]); });

  expect(result.current.state.items.map((entry) => entry.id)).toContain("C");
});

it.each(["pending", "committed"])("refresh started during a %s deletion cannot resurrect the item", async (state) => {
  const refresh = deferred<ReturnType<typeof item>[]>();
  const deletion = deferred<void>();
  mocks.remove.mockReturnValueOnce(deletion.promise);
  mocks.list.mockResolvedValueOnce([item("A"), item("B")]).mockReturnValueOnce(refresh.promise);
  const { result } = renderHook(() => useClipboardStore());
  await waitFor(() => expect(result.current.state.items).toHaveLength(2));

  act(() => result.current.runMockAction("delete", "A"));
  act(() => mocks.handlers.get("clipboard-items-changed")!({ payload: null }));
  await waitFor(() => expect(mocks.list).toHaveBeenCalledTimes(2));
  if (state === "committed") await act(async () => { deletion.resolve(); });
  act(() => mocks.handlers.get("clipboard-item-upserted")!({ payload: item("C") }));
  await act(async () => { refresh.resolve([item("A"), item("B")]); });
  expect(result.current.state.items.map((entry) => entry.id).sort()).toEqual(["B", "C"]);
  await act(async () => { deletion.resolve(); });
  expect(result.current.state.items.map((entry) => entry.id).sort()).toEqual(["B", "C"]);
});

it("stale full refresh preserves a newer pin state", async () => {
  const refresh = deferred<ReturnType<typeof item>[]>();
  mocks.list.mockResolvedValueOnce([item("A")]).mockReturnValueOnce(refresh.promise);
  const { result } = renderHook(() => useClipboardStore());
  await waitFor(() => expect(result.current.state.items).toHaveLength(1));
  act(() => mocks.handlers.get("clipboard-items-changed")!({ payload: null }));
  await waitFor(() => expect(mocks.list).toHaveBeenCalledTimes(2));
  act(() => mocks.handlers.get("clipboard-item-upserted")!({ payload: { ...item("A"), isPinned: true } }));
  await act(async () => { refresh.resolve([item("A")]); });
  expect(result.current.state.items[0].isPinned).toBe(true);
});

it("completion of the initial list does not end an active search", async () => {
  const initial = deferred<ReturnType<typeof item>[]>();
  const search = deferred<ReturnType<typeof item>[]>();
  mocks.list.mockReturnValueOnce(initial.promise).mockReturnValueOnce(search.promise);
  const { result } = renderHook(() => useClipboardStore());
  act(() => result.current.setQuery("search"));
  await act(async () => { initial.resolve([item("A")]); });
  expect(result.current.state.loading).toBe(true);
  await act(async () => { search.resolve([item("S")]); });
  expect(result.current.state.loading).toBe(false);
  expect(result.current.filteredItems[0].id).toBe("S");
});

it("切换搜索条件时不会删除上一次查询的选中项", async () => {
  const search = deferred<ReturnType<typeof item>[]>();
  mocks.list.mockResolvedValueOnce([]).mockResolvedValueOnce([item("A")]).mockReturnValueOnce(search.promise);
  const { result } = renderHook(() => useClipboardStore());
  await waitFor(() => expect(result.current.state.loading).toBe(false));
  act(() => result.current.setQuery("A"));
  await waitFor(() => expect(result.current.selectedItem?.id).toBe("A"));

  act(() => result.current.setQuery("B"));
  act(() => result.current.handleGlobalKeyDown(new KeyboardEvent("keydown", { key: "Delete" })));
  expect(mocks.remove).not.toHaveBeenCalled();
  expect(result.current.selectedItem).toBeNull();

  await act(async () => { search.resolve([item("B")]); });
  expect(result.current.selectedItem?.id).toBe("B");
});
