import { useEffect, useState } from "react";
import { Code2, FileText, Image as ImageIcon, Link2 } from "lucide-react";
import type { ClipboardItem, ClipboardItemType } from "@/lib/clipboardTypes";
import { getCodePreview } from "@/lib/codePreview";

type ClipboardPreviewProps = {
  item: ClipboardItem;
  onOpenImage: (item: ClipboardItem) => void;
};

const previewLabels: Record<ClipboardItemType, string> = {
  code: "代码",
  image: "图片",
  link: "链接",
  text: "文本",
};

const previewIcons = {
  code: Code2,
  image: ImageIcon,
  link: Link2,
  text: FileText,
};

export function ClipboardPreview({ item, onOpenImage }: ClipboardPreviewProps) {
  const [imageLoadFailed, setImageLoadFailed] = useState(false);

  useEffect(() => {
    setImageLoadFailed(false);
  }, [item.id]);

  const PreviewIcon = previewIcons[item.type];

  const content = (() => {
    if (item.type === "code") {
      const { lines, truncated } = getCodePreview(item.fullText ?? item.previewText);

      return (
        <div>
          <pre className="cliply-code-surface cliply-code-font cliply-scrollbar max-h-[320px] overflow-auto py-3 text-[12.5px] leading-[1.65] text-[color:var(--cliply-body-text)]">
            <code>
              {lines.map((line, index) => (
                <span key={index} className="block pr-4">
                  <span className="mr-3.5 inline-block w-10 select-none border-r border-[color:var(--cliply-border-soft)] pr-2.5 text-right text-[11px] tabular-nums text-[color:var(--cliply-placeholder)]">
                    {index + 1}
                  </span>
                  <span>{line || " "}</span>
                </span>
              ))}
            </code>
          </pre>
          {truncated && (
            <p className="border-t border-[color:var(--cliply-border-soft)] px-3.5 py-2 text-[11.5px] text-[color:var(--cliply-muted)]">
              仅预览部分代码，复制或粘贴可获取完整内容。
            </p>
          )}
        </div>
      );
    }

    if (item.type === "link") {
      const url = item.fullText ?? item.previewText;
      const domain = getDomain(url);

      return (
        <div className="cliply-link-preview px-4 py-3.5">
          <div className="mb-1 text-[13.5px] font-medium text-[color:var(--cliply-text)]">{domain}</div>
          <p className="cliply-code-font break-all text-[12.5px] leading-5 text-[color:var(--cliply-accent-on-soft)]">
            {url}
          </p>
        </div>
      );
    }

    if (item.type === "image") {
      const imageUrl = item.imageUrl ?? item.thumbnailUrl;
      const canOpenImage = Boolean(imageUrl && !imageLoadFailed);

      return (
        <button
          type="button"
          disabled={!canOpenImage}
          aria-label="查看图片"
          onClick={() => {
            if (canOpenImage) {
              onOpenImage(item);
            }
          }}
          className="cliply-image-checker grid h-[290px] w-full place-items-center overflow-hidden p-3 text-left disabled:cursor-default"
        >
          {imageUrl && !imageLoadFailed ? (
            <img
              src={imageUrl}
              alt={item.imageAlt ?? item.title}
              className="max-h-full max-w-full cursor-zoom-in rounded-[4px] object-contain"
              onError={() => setImageLoadFailed(true)}
            />
          ) : (
            <div className="grid place-items-center gap-2 text-[12.5px] text-[color:var(--cliply-muted)]">
              <ImageIcon className="size-6" strokeWidth={1.6} />
              <span>{imageUrl ? "图片加载失败" : "图片文件不可用"}</span>
            </div>
          )}
        </button>
      );
    }

    return (
      <p className="cliply-scrollbar max-h-[280px] min-h-24 overflow-auto whitespace-pre-wrap break-words px-4 py-3.5 text-[13.5px] leading-[1.68] text-[color:var(--cliply-body-text)]">
        {item.fullText ?? item.previewText}
      </p>
    );
  })();

  return (
    <section className="cliply-preview-panel overflow-hidden rounded-[8px] border border-[color:var(--cliply-border)]">
      <header className="cliply-preview-header flex h-[34px] items-center justify-between gap-3 border-b border-[color:var(--cliply-border-soft)] px-3.5">
        <span className="flex min-w-0 items-center gap-1.5 text-[11.5px] font-medium text-[color:var(--cliply-text-secondary)]">
          <PreviewIcon className="size-3.5 text-[color:var(--cliply-muted)]" strokeWidth={1.75} />
          <span>{previewLabels[item.type]}</span>
        </span>
        <span className="cliply-code-font truncate text-[10.5px] text-[color:var(--cliply-muted)]">
          {item.formats[0]?.formatName ?? "text/plain"}
        </span>
      </header>
      {content}
    </section>
  );
}

function getDomain(value: string) {
  try {
    return new URL(value).hostname;
  } catch {
    return value;
  }
}
