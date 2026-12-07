import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { ClipboardItem } from "@/lib/clipboardTypes";
const mock = vi.hoisted(() => ({ list: vi.fn(), detail: vi.fn(), settings: vi.fn(), pin: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false }));
vi.mock("@/lib/clipboardRepository", () => ({ listClipboardItems: mock.list, getClipboardItemDetail: mock.detail, togglePinClipboardItem: mock.pin, copyClipboardItem: vi.fn(), pasteClipboardItem: vi.fn(), pastePlainText: vi.fn(), deleteClipboardItem: vi.fn(), clearClipboardHistory: vi.fn(), dtoToClipboardItem: (x: unknown) => x }));
vi.mock("@/lib/settingsRepository", () => ({ getCliplySettings: mock.settings, setMonitoringPaused: vi.fn(), updateCliplySettings: vi.fn() }));
import { useClipboardStore } from "@/stores/clipboardStore";
import { defaultSettingsState } from "@/stores/settingsStore";
const item = (id: string, isPinned: boolean, copiedAt: string): ClipboardItem => ({ id, isPinned, copiedAt, createdAt: copiedAt, type: "text", title: id, previewText: id, sourceApp: "synthetic", sizeBytes: 1, sensitiveScore: 0, tags: [], formats: [] });
const old = item("old-pin", true, "2026-01-01T00:00:00Z"), recent = item("recent", false, "2026-11-11T00:00:00Z");
beforeEach(() => { vi.resetAllMocks(); mock.list.mockResolvedValue([old, recent]); mock.settings.mockResolvedValue(defaultSettingsState); mock.detail.mockResolvedValue(recent); mock.pin.mockResolvedValue({ ...recent, isPinned: true }); });
afterEach(cleanup);

it("quick view requests recent-first and avoids hidden full-detail reads", async () => {
  const { result } = renderHook(() => useClipboardStore({ order: "recent", loadDetail: false }));
  await waitFor(() => expect(result.current.filteredItems).toHaveLength(2));
  expect(result.current.filteredItems.map(x => x.id)).toEqual(["recent", "old-pin"]);
  expect(mock.list).toHaveBeenCalledWith(expect.objectContaining({ order: "recent", limit: 100 }));
  expect(mock.detail).not.toHaveBeenCalled();
  await act(async () => result.current.runMockAction("togglePin", "recent"));
  expect(result.current.filteredItems.map(x => x.id)).toEqual(["recent", "old-pin"]);
});

it("switching to management restores pinned-first and details; reopening quick resets filters", async () => {
  const { result, rerender } = renderHook(({ quick }) => useClipboardStore({ order: quick ? "recent" : "pinned", loadDetail: !quick }), { initialProps: { quick: true } });
  await waitFor(() => expect(result.current.filteredItems).toHaveLength(2));
  rerender({ quick: false });
  await waitFor(() => expect(result.current.filteredItems[0].id).toBe("old-pin"));
  await waitFor(() => expect(mock.detail).toHaveBeenCalled());
  act(() => { result.current.setQuery("match"); result.current.setFilter("pinned"); });
  rerender({ quick: true });
  act(() => result.current.resetQuickView());
  await waitFor(() => expect(result.current.filteredItems[0].id).toBe("recent"));
  expect(result.current.state.query).toBe(""); expect(result.current.state.filter).toBe("all");
});
