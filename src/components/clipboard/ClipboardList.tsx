import { memo, useCallback, useLayoutEffect, useRef, useState, type MouseEvent } from "react";
import { ClipboardListItem } from "@/components/clipboard/ClipboardListItem";
import { ClipboardFilterTabs } from "@/components/clipboard/ClipboardFilterTabs";
import { EmptyState } from "@/components/clipboard/EmptyState";
import {
  OverlayScrollArea,
  type OverlayScrollMetrics,
} from "@/components/common/OverlayScrollArea";
import type { ClipboardFilter, ClipboardItem } from "@/lib/clipboardTypes";

const ROW_HEIGHT = 68;
const ROW_GAP = 8;
const ROW_STRIDE = ROW_HEIGHT + ROW_GAP;
const OVERSCAN_ROWS = 8;

type VirtualRange = {
  start: number;
  end: number;
};

type ClipboardListProps = {
  items: ClipboardItem[];
  selectedId: string | null;
  hasQuery: boolean;
  filter: ClipboardFilter;
  loading?: boolean;
  errorMessage?: string | null;
  onFilterChange: (filter: ClipboardFilter) => void;
  onResetFilters?: () => void;
  onSelectItem: (id: string) => void;
  onTogglePin: (id: string) => void;
  onPasteItem: (id: string) => void;
  onItemContextMenu: (event: MouseEvent<HTMLElement>, item: ClipboardItem) => void;
};

function calculateVirtualRange(
  itemCount: number,
  { clientHeight, scrollTop }: Pick<OverlayScrollMetrics, "clientHeight" | "scrollTop">,
): VirtualRange {
  if (itemCount === 0) {
    return { start: 0, end: 0 };
  }

  const viewportHeight = Math.max(clientHeight, ROW_STRIDE);
  const start = Math.max(0, Math.floor(scrollTop / ROW_STRIDE) - OVERSCAN_ROWS);
  const end = Math.min(
    itemCount,
    Math.ceil((scrollTop + viewportHeight) / ROW_STRIDE) + OVERSCAN_ROWS,
  );
  return { start, end };
}

function ClipboardListComponent({
  items,
  selectedId,
  hasQuery,
  filter,
  loading = false,
  errorMessage = null,
  onFilterChange,
  onResetFilters,
  onSelectItem,
  onTogglePin,
  onPasteItem,
  onItemContextMenu,
}: ClipboardListProps) {
  const viewportRef = useRef<HTMLDivElement>(null);
  const initialVirtualRange = useRef<VirtualRange>({
    start: 0,
    end: Math.min(items.length, OVERSCAN_ROWS * 2 + 1),
  });
  const virtualRangeRef = useRef(initialVirtualRange.current);
  const [virtualRange, setVirtualRange] = useState<VirtualRange>(initialVirtualRange.current);

  // 虚拟范围要在 layout effect 与滚动回调里读到最新的条目与条目数，
  // 但这些地方都不该因为「条目数变化」而重建回调引用。
  const itemsRef = useRef(items);

  // 记录「筛选/搜索态」上一次的值：只有它真正变化时才把视口带回顶部，
  // 首次挂载不重置（挂载时若已有选中项，仍应把选中项滚入视口）。
  const scrollResetKeyRef = useRef(`${filter}|${hasQuery}`);

  // 上一次的选中项：用来区分「用户主动换选中」与「列表变化顶掉选中后的兜底回落」。
  const previousSelectedIdRef = useRef<string | null | undefined>(undefined);

  // 视口锚点：列表内容变化时用它把「原本可见的那些行」留在原位。必须在渲染阶段采集
  // ——此刻 DOM 还是旧内容，viewport.scrollTop 也仍是变化前的值（浏览器把列表变短后
  // 的夹取还没发生）。改用 scroll 事件采集会在快速滚动/程序化滚动时滞后，反而制造跳动。
  const anchorRef = useRef<{ id: string; index: number; offset: number }[]>([]);
  const itemsChangedRef = useRef(false);

  // 变化前的滚动位置：停在整个列表顶部时，内容变化后要留在顶部（新记录插在顶部时
  // 用户就该直接看到它），这种情况下不做任何锚点补偿。
  const scrollTopBeforeRef = useRef(0);
  if (itemsRef.current !== items) {
    const scrollTop = viewportRef.current?.scrollTop ?? 0;
    scrollTopBeforeRef.current = scrollTop;
    const { start, end } = virtualRangeRef.current;
    const anchors: { id: string; index: number; offset: number }[] = [];
    for (let index = start; index < end; index += 1) {
      const previousItem = itemsRef.current[index];
      if (!previousItem) {
        break;
      }
      // index 一并记下：补偿时要挑「位置几乎没动」的那一行当锚点。
      anchors.push({ id: previousItem.id, index, offset: index * ROW_STRIDE - scrollTop });
    }
    anchorRef.current = anchors;
    itemsRef.current = items;
    itemsChangedRef.current = true;
  }

  const updateVirtualRange = useCallback(
    (metrics: Pick<OverlayScrollMetrics, "clientHeight" | "scrollTop">) => {
      const currentRange = virtualRangeRef.current;
      const nextRange = calculateVirtualRange(itemsRef.current.length, metrics);
      if (currentRange.start === nextRange.start && currentRange.end === nextRange.end) {
        return;
      }

      virtualRangeRef.current = nextRange;
      setVirtualRange(nextRange);
    },
    [],
  );

  // 列表内容变化（取消固定、删除、新记录插入）时，把「原本可见的那些行」钉在原位。
  // 浏览器在列表变短时会直接把 scrollTop 夹到底部（用户看到的「整个视图蹦到最后一条」），
  // 所以这里按锚点显式重算滚动位置。整套替换（切筛选/搜索）没有共同锚点，交给下面
  // 的筛选重置逻辑处理。
  useLayoutEffect(() => {
    if (!itemsChangedRef.current) {
      return;
    }
    itemsChangedRef.current = false;
    if (!items.length) {
      return;
    }

    const viewport = viewportRef.current;
    if (!viewport) {
      return;
    }

    // 变化前停在整个列表顶部 ⇒ 内容变化后留在顶部。
    if (scrollTopBeforeRef.current === 0) {
      if (viewport.scrollTop !== 0) {
        viewport.scrollTop = 0;
      }
      return;
    }

    const anchors = anchorRef.current;
    if (!anchors.length) {
      return;
    }

    // 挑「位移最小」的锚点：取消固定、置顶这类重排里，位置真正没动的那几行才代表
    // 用户正在看的地方。若一律取第一个仍存在的项，一旦它恰好是被移动到别处的那一条，
    // 视口就会跟着它跑。
    const nextIndexById = new Map(items.map((item, index) => [item.id, index]));
    let bestAnchor: { index: number; offset: number } | null = null;
    let bestNextIndex = 0;
    let bestShift = Number.POSITIVE_INFINITY;
    for (const entry of anchors) {
      const nextIndex = nextIndexById.get(entry.id);
      if (nextIndex === undefined) {
        continue;
      }
      const shift = Math.abs(nextIndex - entry.index);
      if (shift < bestShift) {
        bestShift = shift;
        bestAnchor = entry;
        bestNextIndex = nextIndex;
      }
    }
    if (!bestAnchor) {
      return;
    }

    const nextScrollTop = Math.max(0, bestNextIndex * ROW_STRIDE - bestAnchor.offset);
    if (nextScrollTop === viewport.scrollTop) {
      return;
    }

    viewport.scrollTop = nextScrollTop;
    updateVirtualRange({
      clientHeight: viewport.clientHeight,
      scrollTop: nextScrollTop,
    });
  }, [items, updateVirtualRange]);

  useLayoutEffect(() => {
    const viewport = viewportRef.current;
    if (!viewport) {
      return;
    }

    updateVirtualRange({
      clientHeight: viewport.clientHeight,
      scrollTop: viewport.scrollTop,
    });
  }, [items.length, updateVirtualRange]);

  useLayoutEffect(() => {
    const previousSelectedId = previousSelectedIdRef.current;
    previousSelectedIdRef.current = selectedId;
    if (previousSelectedId === selectedId) {
      return;
    }

    const viewport = viewportRef.current;
    if (!viewport || !selectedId) {
      return;
    }

    // 上一个选中项已不在列表里 ⇒ 本次选中变化是「列表内容变化顶掉选中项」之后的
    // 兜底回落（例如在「固定」视图里取消固定当前选中的记录），不是用户主动选择。
    // 这时把视口拽向回落出来的那一条，用户看到的就是视图自己蹦走。
    if (previousSelectedId && !items.some((item) => item.id === previousSelectedId)) {
      return;
    }

    const selectedIndex = items.findIndex((item) => item.id === selectedId);
    if (selectedIndex === -1) {
      return;
    }

    const rowTop = selectedIndex * ROW_STRIDE;
    const rowBottom = rowTop + ROW_STRIDE;
    const viewportTop = viewport.scrollTop;
    const viewportBottom = viewportTop + viewport.clientHeight;

    let nextScrollTop = viewportTop;
    if (rowTop < viewportTop) {
      nextScrollTop = rowTop;
    } else if (rowBottom > viewportBottom) {
      nextScrollTop = Math.max(0, rowBottom - viewport.clientHeight);
    }

    if (nextScrollTop !== viewportTop) {
      viewport.scrollTop = nextScrollTop;
      updateVirtualRange({
        clientHeight: viewport.clientHeight,
        scrollTop: nextScrollTop,
      });
    }
    // 依赖完整的列表快照；上面的 ID 检查保证仅首次挂载或主动换选中时滚动，
    // 内容/顺序变化仍只执行锚点补偿，不把视口强行拉回选中项。
  }, [items, selectedId, updateVirtualRange]);

  // 切换筛选（或从「搜索中」回到「未搜索」）时列表内容整套替换，必须把视口
  // 带回顶部：否则旧的 scrollTop 会被保留，浏览器再按新内容高度把它夹到底部，
  // 也就是用户看到的「整个视图蹦到最后一条」。
  useLayoutEffect(() => {
    const key = `${filter}|${hasQuery}`;
    if (scrollResetKeyRef.current === key) {
      return;
    }
    scrollResetKeyRef.current = key;

    const viewport = viewportRef.current;
    if (!viewport) {
      return;
    }

    if (viewport.scrollTop !== 0) {
      viewport.scrollTop = 0;
    }

    const nextRange = calculateVirtualRange(items.length, {
      clientHeight: viewport.clientHeight,
      scrollTop: 0,
    });
    const currentRange = virtualRangeRef.current;
    if (currentRange.start !== nextRange.start || currentRange.end !== nextRange.end) {
      virtualRangeRef.current = nextRange;
      setVirtualRange(nextRange);
    }
  }, [filter, hasQuery, items.length]);

  const visibleItems = items.slice(virtualRange.start, virtualRange.end);

  return (
    <section className="cliply-list-pane grid min-h-0 min-w-0 grid-rows-[44px_minmax(0,1fr)] overflow-hidden border-r border-[color:var(--cliply-border)]">
      <header className="cliply-history-toolbar min-w-0 overflow-hidden px-2">
        <ClipboardFilterTabs filter={filter} onFilterChange={onFilterChange} />
      </header>
      <OverlayScrollArea
        scrollbarLabel="滚动历史记录"
        className="min-h-0"
        viewportClassName="cliply-history-list px-1.5 py-1.5 pr-2.5"
        viewportRef={viewportRef}
        onViewportMetricsChange={updateVirtualRange}
      >
        {loading ? (
          <div className="space-y-1 pt-0.5">
            {Array.from({ length: 7 }).map((_, index) => (
              <div key={index} className="flex h-[68px] items-center gap-2.5 rounded-[7px] px-3">
                <div className="size-6 shrink-0 animate-pulse rounded-[5px] bg-[color:var(--cliply-muted-bg)]" />
                <div className="min-w-0 flex-1">
                  <div className="mb-2 h-3 w-4/5 animate-pulse rounded-sm bg-[color:var(--cliply-muted-bg)]" />
                  <div className="h-2.5 w-28 animate-pulse rounded-sm bg-[color:var(--cliply-muted-bg)]" />
                </div>
              </div>
            ))}
          </div>
        ) : errorMessage ? (
          <EmptyState title="无法读取剪贴板历史记录" description={errorMessage} />
        ) : items.length ? (
          <div
            role="list"
            className="relative min-w-0"
            // 绝对定位的虚拟行 + 每行 top 由下标算出：浏览器的 scroll anchoring
            // 会对「行位置变化」做自己的 scrollTop 修正，与列表的显式滚动逻辑
            // 叠加后就是用户看到的「视图自己蹦到最后一条」。这里整体关掉，
            // 滚动位置只由下面的 layout effect 决定。
            style={{ height: items.length * ROW_STRIDE, overflowAnchor: "none" }}
          >
            {visibleItems.map((item, offset) => {
              const index = virtualRange.start + offset;
              return (
                <ClipboardListItem
                  key={item.id}
                  item={item}
                  selected={item.id === selectedId}
                  position={index + 1}
                  setSize={items.length}
                  virtualOffset={index * ROW_STRIDE}
                  onSelectItem={onSelectItem}
                  onTogglePin={onTogglePin}
                  onPasteItem={onPasteItem}
                  onItemContextMenu={onItemContextMenu}
                />
              );
            })}
          </div>
        ) : (
          <EmptyState
            title={hasQuery ? "未找到匹配的记录" : filter === "pinned" ? "暂无固定记录" : filter !== "all" ? "此分类暂无记录" : "暂无剪贴板记录"}
            description={
              hasQuery || filter !== "all" ? "" : "复制文本、链接、图片或代码后，记录将显示在此处。"
            }
            onResetFilters={hasQuery || filter !== "all" ? onResetFilters : undefined}
          />
        )}
      </OverlayScrollArea>
    </section>
  );
}

export const ClipboardList = memo(ClipboardListComponent);
