import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ClipboardList } from "@/components/clipboard/ClipboardList";
import type { ClipboardFilter, ClipboardItem } from "@/lib/clipboardTypes";

// 与 ClipboardList 内部保持一致的虚拟化行距。
const ROW_STRIDE = 76;

function makeItems(count: number, { pinned = false, prefix = "item" } = {}): ClipboardItem[] {
  return Array.from({ length: count }, (_, index) => ({
    id: `${prefix}-${index}`,
    type: "text" as const,
    title: `title ${index}`,
    previewText: `preview ${index}`,
    sourceApp: "app",
    copiedAt: "2026-01-01T00:00:00.000Z",
    createdAt: "2026-01-01T00:00:00.000Z",
    sizeBytes: 1,
    isPinned: pinned,
    sensitiveScore: 0,
    tags: [],
    formats: [],
  }));
}

type ListProps = {
  items: ClipboardItem[];
  selectedId?: string | null;
  hasQuery?: boolean;
  filter?: ClipboardFilter;
};

function renderList({ items, selectedId = null, hasQuery = false, filter = "all" }: ListProps) {
  const handlers = {
    onFilterChange: vi.fn(),
    onSelectItem: vi.fn(),
    onTogglePin: vi.fn(),
    onPasteItem: vi.fn(),
    onItemContextMenu: vi.fn(),
  };

  const view = render(
    <ClipboardList
      items={items}
      selectedId={selectedId}
      hasQuery={hasQuery}
      filter={filter}
      {...handlers}
    />,
  );

  return { ...view, handlers };
}

function getViewport(container: HTMLElement): HTMLDivElement {
  const viewport = container.querySelector<HTMLDivElement>(".cliply-history-list");
  if (!viewport) {
    throw new Error("未找到列表视口元素");
  }
  return viewport;
}

describe("列表滚动回归", () => {
  afterEach(cleanup);

  it("切换筛选后视口回到顶部：不会停在旧滚动位置（即“蹦到最后一条”）", () => {
    const { container, rerender } = renderList({ items: makeItems(40) });
    const viewport = getViewport(container);

    // 用户先在“全部”里滚到很下面。
    viewport.scrollTop = ROW_STRIDE * 30;
    expect(viewport.scrollTop).toBe(ROW_STRIDE * 30);

    // 切到“固定”：列表内容整套替换。
    rerender(
      <ClipboardList
        items={makeItems(6, { pinned: true, prefix: "pinned" })}
        selectedId={null}
        hasQuery={false}
        filter="pinned"
        onFilterChange={vi.fn()}
        onSelectItem={vi.fn()}
        onTogglePin={vi.fn()}
        onPasteItem={vi.fn()}
        onItemContextMenu={vi.fn()}
      />,
    );

    // 修复前：旧 scrollTop 被保留，浏览器按新内容高度把它夹到底部，
    // 用户看到的就是“整个视图蹦到最后一条”。
    expect(viewport.scrollTop).toBe(0);
  });

  it("列表内容更新（取消固定/删除/事件推送）不会把视口强行拉回选中项", () => {
    const items = makeItems(40);
    const selectedId = items[35].id;

    const { container, rerender } = renderList({ items, selectedId });
    const viewport = getViewport(container);

    // 挂载/选中变化时把选中项滚入视口是预期行为。
    expect(viewport.scrollTop).toBeGreaterThan(0);

    // 用户随后自己滚回顶部。
    viewport.scrollTop = 0;

    // 列表内容更新：某条记录的字段变化（新数组引用），选中项没变。
    const updated = items.map((item, index) =>
      index === 0 ? { ...item, title: "updated title" } : item,
    );
    rerender(
      <ClipboardList
        items={updated}
        selectedId={selectedId}
        hasQuery={false}
        filter="all"
        onFilterChange={vi.fn()}
        onSelectItem={vi.fn()}
        onTogglePin={vi.fn()}
        onPasteItem={vi.fn()}
        onItemContextMenu={vi.fn()}
      />,
    );

    // 修复前：effect 依赖整个 items，内容一变就把视口拉回选中项（第 36 条）。
    expect(viewport.scrollTop).toBe(0);
  });

  it("选中项变化时仍会把该项滚入视口（不因上面的修复而丢失）", () => {
    const items = makeItems(40);

    const { container, rerender } = renderList({ items, selectedId: null });
    const viewport = getViewport(container);
    expect(viewport.scrollTop).toBe(0);

    rerender(
      <ClipboardList
        items={items}
        selectedId={items[35].id}
        hasQuery={false}
        filter="all"
        onFilterChange={vi.fn()}
        onSelectItem={vi.fn()}
        onTogglePin={vi.fn()}
        onPasteItem={vi.fn()}
        onItemContextMenu={vi.fn()}
      />,
    );

    // 第 36 条的行底部 = 36 * 76；视口高度为 0，因此视口滚到该处。
    expect(viewport.scrollTop).toBe(ROW_STRIDE * 36);
  });

  it("取消固定一条记录后视口停在原处：不会跟着被移动的那条跑（更不会蹦到最后一条）", () => {
    // 前 10 条固定、其余未固定，选中第 21 条（未固定区）。
    const items = makeItems(40).map((item, index) =>
      index < 10 ? { ...item, isPinned: true } : item,
    );
    const { container, rerender } = renderList({ items, selectedId: items[20].id });
    const viewport = getViewport(container);

    // 用户滚到中部，然后取消固定固定区的第 6 条。
    viewport.scrollTop = ROW_STRIDE * 20;
    const cancelled = items[5];
    const reordered = [
      ...items.slice(0, 5),
      ...items.slice(6, 10),
      { ...cancelled, isPinned: false },
      ...items.slice(10),
    ];

    rerender(
      <ClipboardList
        items={reordered}
        selectedId={items[20].id}
        hasQuery={false}
        filter="all"
        onFilterChange={vi.fn()}
        onSelectItem={vi.fn()}
        onTogglePin={vi.fn()}
        onPasteItem={vi.fn()}
        onItemContextMenu={vi.fn()}
      />,
    );

    // jsdom 没有布局，虚拟范围停留在初始的 0..8（这几条都没移动），锚点补偿的结果是
    // 视口完全不动。真实浏览器里可见行整体上移一格、视口跟随上移一行，屏幕上原本
    // 可见的内容位置不变——同样不会“蹦到最后一条”。
    expect(viewport.scrollTop).toBe(ROW_STRIDE * 20);
  });

  it("停在顶部时列表新增记录：视口留在顶部（用户直接看到新记录）", () => {
    const items = makeItems(20);
    const { container, rerender } = renderList({ items, selectedId: null });
    const viewport = getViewport(container);
    expect(viewport.scrollTop).toBe(0);

    const [fresh] = makeItems(1, { prefix: "fresh" });
    rerender(
      <ClipboardList
        items={[fresh, ...items]}
        selectedId={null}
        hasQuery={false}
        filter="all"
        onFilterChange={vi.fn()}
        onSelectItem={vi.fn()}
        onTogglePin={vi.fn()}
        onPasteItem={vi.fn()}
        onItemContextMenu={vi.fn()}
      />,
    );

    expect(viewport.scrollTop).toBe(0);
  });
});