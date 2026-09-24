import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ClipboardList } from "@/components/clipboard/ClipboardList";
import { formatFullCopiedTime } from "@/lib/formatTime";
import type { ClipboardItem } from "@/lib/clipboardTypes";

// 统一后的时间格式：`2026/09/06 19:47:56`——固定 19 个字符，配合等宽数字列宽一致。
const FULL_TIME_PATTERN = /^\d{4}\/\d{2}\/\d{2} \d{2}:\d{2}:\d{2}$/;
// 旧实现会输出「刚刚 / 5 分钟前 / 3 小时前」这类相对时间，这里断言它彻底消失。
const RELATIVE_TIME_PATTERN = /刚刚|几秒前|秒前|分钟前|小时前|天前|周前|个月前|年前|昨天|前天/;

function makeItem(id: string, copiedAt: string): ClipboardItem {
  return {
    id,
    type: "text",
    title: `记录 ${id}`,
    previewText: `内容 ${id}`,
    sourceApp: "chrome",
    copiedAt,
    createdAt: copiedAt,
    sizeBytes: 1024,
    isPinned: false,
    sensitiveScore: 0,
    tags: [],
    formats: [],
  };
}

function renderList(items: ClipboardItem[]) {
  return render(
    <ClipboardList
      items={items}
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
}

function rowsOf(container: HTMLElement) {
  return [...container.querySelectorAll<HTMLElement>('[role="listitem"]')];
}

describe("列表时间显示（统一为完整时间）", () => {
  afterEach(cleanup);

  it("记录再新也显示完整时间：不出现「刚刚 / 几分钟前」这类相对时间", () => {
    const now = Date.now();
    const items = [
      makeItem("seconds", new Date(now - 3_000).toISOString()),
      makeItem("minutes", new Date(now - 5 * 60_000).toISOString()),
      makeItem("hours", new Date(now - 3 * 3_600_000).toISOString()),
      makeItem("days", new Date(now - 3 * 86_400_000).toISOString()),
    ];

    const { container } = renderList(items);
    const rows = rowsOf(container);
    expect(rows).toHaveLength(items.length);

    for (const row of rows) {
      const text = row.textContent ?? "";
      expect(text).not.toMatch(RELATIVE_TIME_PATTERN);
      // 整行文本里先取出时间串，再断言它就是统一后的完整格式（19 字符）。
      const timeText = text.match(/\d{4}\/\d{2}\/\d{2} \d{2}:\d{2}:\d{2}/)?.[0];
      expect(timeText).toBeDefined();
      expect(FULL_TIME_PATTERN.test(timeText ?? "")).toBe(true);
      expect(timeText).toHaveLength(19);
    }
  });

  it("时间贴右边缘：来源名占剩余空间并截断，时间列等宽数字且不收缩", () => {
    const items = [
      makeItem("a", "2026-09-06T11:47:56.000Z"),
      makeItem("b", "2026-01-02T03:04:05.000Z"),
    ];

    const { container } = renderList(items);
    const rows = rowsOf(container);
    expect(rows).toHaveLength(items.length);

    for (const row of rows) {
      const spans = [...row.querySelectorAll<HTMLElement>("span")];
      const timeSpan = spans.find((node) => FULL_TIME_PATTERN.test(node.textContent?.trim() ?? ""));
      const sourceSpan = spans.find((node) => node.textContent?.trim() === "chrome");

      // 来源名占据剩余空间：名字再长也只截断自己，不会把时间推来推去。
      expect(sourceSpan?.className).toContain("flex-1");
      expect(sourceSpan?.className).toContain("truncate");

      expect(timeSpan).toBeDefined();
      // 时间列不收缩 + 等宽数字 + 长度固定 19 ⇒ 各行时间串的右边缘对齐。
      expect(timeSpan?.className).toContain("shrink-0");
      expect(timeSpan?.className).toContain("tabular-nums");
      expect(timeSpan?.textContent?.trim()).toHaveLength(19);
    }
  });
});

describe("时间格式化函数", () => {
  it("formatFullCopiedTime 对任何时间都输出同一格式（含补零）", () => {
    const samples = [
      "2026-09-06T11:47:56.000Z",
      "2026-01-02T03:04:05.000Z",
      new Date().toISOString(),
    ];

    for (const sample of samples) {
      const formatted = formatFullCopiedTime(sample);
      expect(formatted).toMatch(FULL_TIME_PATTERN);
      expect(formatted).toHaveLength(19);
    }
  });
});
