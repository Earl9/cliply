import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { ClipboardPreview } from "@/components/clipboard/ClipboardPreview";
import { getCodePreview } from "@/lib/codePreview";
import type { ClipboardItem } from "@/lib/clipboardTypes";

it("long code creates a bounded DOM while retaining the complete item", () => {
  const fullText = Array.from({ length: 10_000 }, (_, index) => `const value${index} = ${index};`).join("\n");
  const item: ClipboardItem = {
    id: "long", type: "code", title: "code", previewText: "code", fullText,
    sourceApp: "test", copiedAt: "2026-09-23", createdAt: "2026-09-23",
    sizeBytes: fullText.length, isPinned: false, sensitiveScore: 0, tags: [], formats: [],
  };
  const { container } = render(<ClipboardPreview item={item} onOpenImage={() => { }} />);
  expect(container.querySelectorAll("code > span")).toHaveLength(300);
  expect(container.querySelectorAll("code span").length).toBeLessThanOrEqual(900);
  expect(screen.getByText("仅预览部分代码，复制或粘贴可获取完整内容。")).toBeTruthy();
  expect(item.fullText).toBe(fullText);
});

it("short code is complete and a minified line is capped without breaking a character", () => {
  expect(getCodePreview("first\n\nlast")).toEqual({ lines: ["first", "", "last"], truncated: false });
  const preview = getCodePreview("x".repeat(32_767) + "😀" + "x".repeat(100_000));
  expect(preview.truncated).toBe(true);
  expect(preview.lines).toEqual(["x".repeat(32_767)]);
});
