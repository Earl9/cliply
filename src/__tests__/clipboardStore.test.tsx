import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ClipboardItem } from "@/lib/clipboardTypes";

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
const eventApi = vi.hoisted(() => ({ listen: vi.fn() }));
const tauriCore = vi.hoisted(() => ({ isTauri: vi.fn(() => true) }));
const settingsRepo = vi.hoisted(() => ({
  getCliplySettings: vi.fn(),
  setMonitoringPaused: vi.fn(),
  updateCliplySettings: vi.fn(),
}));

vi.mock("@/lib/clipboardRepository", () => repository);
vi.mock("@tauri-apps/api/event", () => eventApi);
vi.mock("@tauri-apps/api/core", () => tauriCore);
vi.mock("@/lib/settingsRepository", () => settingsRepo);
vi.mock("@/lib/debugInfo", () => ({ getCliplyDebugInfo: vi.fn() }));
// 避免把 254 行的开发用假数据带进测试。
vi.mock("@/lib/mockClipboardItems", () => ({ mockClipboardItems: [] }));

const { defaultSettingsState } = await import("@/stores/settingsStore");
const { useClipboardStore } = await import("@/stores/clipboardStore");

function item(id: string, overrides: Partial<ClipboardItem> = {}): ClipboardItem {
  return {
    id,
    type: "text",
    title: `title-${id}`,
    previewText: `preview-${id}`,
    sourceApp: "app",
    copiedAt: "2026-01-01T00:00:00.000Z",
    createdAt: "2026-01-01T00:00:00.000Z",
    sizeBytes: 1,
    isPinned: false,
    sensitiveScore: 0,
    tags: [],
    formats: [],
    ...overrides,
  };
}

/** 捕获事件监听回调，便于模拟后端推送。 */
function captureListeners() {
  const handlers = new Map<string, (event: { payload: unknown }) => void>();
  eventApi.listen.mockImplementation(
    async (name: string, handler: (event: { payload: unknown }) => void) => {
      handlers.set(name, handler);
      return () => {};
    },
  );
  return handlers;
}

function beforeEachSetup() {
  vi.clearAllMocks();
  eventApi.listen.mockResolvedValue(() => {});
  settingsRepo.getCliplySettings.mockResolvedValue(defaultSettingsState);
  settingsRepo.updateCliplySettings.mockImplementation(async (next) => next);
  repository.listClipboardItems.mockResolvedValue([]);
  repository.getClipboardItemDetail.mockResolvedValue(null);
  repository.deleteClipboardItem.mockResolvedValue(undefined);
  repository.dtoToClipboardItem.mockImplementation((dto: unknown) => dto);
}

describe("clipboardStore 缺陷回归", () => {
  it("C1：切换选中项后不会显示上一条记录的详情", async () => {
    beforeEachSetup();
    repository.listClipboardItems.mockResolvedValue([item("A"), item("B")]);
    let resolveB: (value: ClipboardItem) => void = () => {};
    repository.getClipboardItemDetail.mockImplementation((id: string) =>
      id === "A"
        ? Promise.resolve(item("A", { fullText: "detail-A" }))
        : new Promise<ClipboardItem>((resolve) => {
            resolveB = resolve;
          }),
    );

    const { result } = renderHook(() => useClipboardStore());
    await waitFor(() => expect(result.current.state.detail?.id).toBe("A"));

    act(() => result.current.selectItem("B"));

    // B 的详情仍在请求中：必须显示 B（列表里的条目），不能继续显示 A。
    expect(result.current.selectedItem?.id).toBe("B");

    await act(async () => {
      resolveB(item("B", { fullText: "detail-B" }));
    });
    await waitFor(() => expect(result.current.state.detail?.id).toBe("B"));
  });

  it("C2：详情读取失败不清空历史列表，也不写入列表错误", async () => {
    beforeEachSetup();
    repository.listClipboardItems.mockResolvedValue([item("A"), item("B")]);
    repository.getClipboardItemDetail.mockImplementation((id: string) =>
      id === "A"
        ? Promise.resolve(item("A"))
        : Promise.reject(new Error("detail boom")),
    );

    const { result } = renderHook(() => useClipboardStore());
    await waitFor(() => expect(result.current.filteredItems).toHaveLength(2));

    act(() => result.current.selectItem("B"));

    await waitFor(() =>
      expect(result.current.state.detailErrorMessage).toBe("无法读取记录详情"),
    );
    expect(result.current.state.listErrorMessage).toBeNull();
    expect(result.current.filteredItems).toHaveLength(2);
  });

  it("C4：删除失败回滚不丢弃删除期间并发到达的新记录", async () => {
    beforeEachSetup();
    const handlers = captureListeners();
    repository.listClipboardItems.mockResolvedValue([item("A"), item("B")]);
    let rejectDelete: (error: Error) => void = () => {};
    repository.deleteClipboardItem.mockImplementation(
      () =>
        new Promise<void>((_resolve, reject) => {
          rejectDelete = reject;
        }),
    );

    const { result } = renderHook(() => useClipboardStore());
    await waitFor(() => expect(result.current.filteredItems).toHaveLength(2));
    await waitFor(() => expect(handlers.has("clipboard-item-upserted")).toBe(true));

    await act(async () => {
      void result.current.runMockAction("delete", "A");
    });

    // 删除请求仍在飞行时，事件推送了一条新记录。
    await act(async () => {
      handlers.get("clipboard-item-upserted")?.({ payload: item("C") });
    });
    expect(result.current.filteredItems.map((entry) => entry.id)).toContain("C");

    await act(async () => {
      rejectDelete(new Error("db boom"));
    });

    const ids = result.current.filteredItems.map((entry) => entry.id);
    expect(ids).toContain("A"); // 回滚：被删掉的 A 回来了
    expect(ids).toContain("C"); // 关键：删除期间到达的 C 没有被快照覆盖
  });

  it("C5：事件监听注册失败会明确提示，而不是被静默吞掉", async () => {
    beforeEachSetup();
    eventApi.listen.mockRejectedValue(new Error("listen boom"));

    const { result } = renderHook(() => useClipboardStore());

    await waitFor(() => expect(result.current.actionStatus?.tone).toBe("error"));
    expect(result.current.actionStatus?.label).toBe("无法监听剪贴板更新");
  });

  it("个别监听注册失败时，卸载仍会释放其余监听", async () => {
    beforeEachSetup();
    const dispose = vi.fn();
    eventApi.listen.mockResolvedValue(dispose).mockRejectedValueOnce(new Error("listen boom"));
    const { result, unmount } = renderHook(() => useClipboardStore());
    await waitFor(() => expect(result.current.actionStatus?.tone).toBe("error"));
    unmount();
    expect(dispose).toHaveBeenCalledTimes(3);
  });
});
