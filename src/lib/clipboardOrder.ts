import type { ClipboardItem } from "@/lib/clipboardTypes";

export type ClipboardSortOrder = "pinned" | "recent";

export function sortClipboardItems(items: ClipboardItem[], order: ClipboardSortOrder) {
  return [...items].sort((left, right) => {
    if (order === "pinned" && left.isPinned !== right.isPinned) return left.isPinned ? -1 : 1;
    const leftTime = Date.parse(left.copiedAt);
    const rightTime = Date.parse(right.copiedAt);
    return Number.isFinite(leftTime) && Number.isFinite(rightTime) && leftTime !== rightTime
      ? rightTime - leftTime
      : right.copiedAt.localeCompare(left.copiedAt);
  });
}
