import { Code2, FileText, Image, Link2, Pin } from "lucide-react";
import { memo, type MouseEvent, type ReactNode } from "react";
import { clsx } from "clsx";
import type { ClipboardItem, ClipboardItemType } from "@/lib/clipboardTypes";
import { formatFullCopiedTime } from "@/lib/formatTime";

type ClipboardListItemProps = {
  item: ClipboardItem;
  selected?: boolean;
  position: number;
  setSize: number;
  virtualOffset: number;
  onSelectItem: (id: string) => void;
  onTogglePin: (id: string) => void;
  onPasteItem: (id: string) => void;
  onItemContextMenu: (event: MouseEvent<HTMLElement>, item: ClipboardItem) => void;
};

const iconByType: Record<ClipboardItemType, typeof FileText> = {
  code: Code2,
  link: Link2,
  text: FileText,
  image: Image,
};

function renderPreview(item: ClipboardItem): ReactNode {
  const preview = item.previewText;

  if (item.type === "link") {
    const { host, rest } = splitUrl(preview);
    return (
      <>
        <span className="text-[color:var(--cliply-text)]">{host}</span>
        {rest ? <span className="text-[color:var(--cliply-muted)]">{rest}</span> : null}
      </>
    );
  }

  return preview;
}

function splitUrl(value: string) {
  try {
    const url = new URL(value);
    const rest = `${url.pathname}${url.search}`.replace(/\/$/, "");
    return { host: url.host, rest };
  } catch {
    return { host: value, rest: "" };
  }
}

function ClipboardListItemComponent({
  item,
  selected,
  position,
  setSize,
  virtualOffset,
  onSelectItem,
  onTogglePin,
  onPasteItem,
  onItemContextMenu,
}: ClipboardListItemProps) {
  const Icon = iconByType[item.type] ?? FileText;

  return (
    <article
      role="listitem"
      tabIndex={0}
      aria-posinset={position}
      aria-setsize={setSize}
      data-last={position === setSize ? "true" : "false"}
      style={{
        position: "absolute",
        top: virtualOffset,
        right: 0,
        left: 0,
      }}
      onClick={() => onSelectItem(item.id)}
      onFocus={(event) => {
        if (event.target === event.currentTarget) onSelectItem(item.id);
      }}
      onDoubleClick={(event) => {
        event.preventDefault();
        onPasteItem(item.id);
      }}
      onContextMenu={(event) => onItemContextMenu(event, item)}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget || event.nativeEvent.isComposing) return;
        if (event.key === "Enter" && !event.shiftKey) {
          event.preventDefault();
          onPasteItem(item.id);
        } else if (event.key === " ") {
          event.preventDefault();
          onSelectItem(item.id);
        }
      }}
      className={clsx(
        // 两列（轻量图标 + 内容）：图钉置于右上角绝对定位，使底部来源与时间列贴合卡片右内边缘。
        "cliply-row group relative my-1 grid h-[68px] cursor-default grid-cols-[26px_minmax(0,1fr)] items-center gap-2.5 rounded-[7px] border border-transparent px-3 text-left",
        "focus-visible:outline focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-[color:var(--cliply-accent)]",
        selected
          ? "cliply-row-selected"
          : "hover:border-[color:var(--cliply-border-soft)]",
      )}
    >
      <span
        className={clsx(
          "cliply-type-icon grid size-[26px] shrink-0 place-items-center rounded-[5px]",
          selected
            ? "text-[color:var(--cliply-accent-on-soft)]"
            : "text-[color:var(--cliply-muted)] group-hover:text-[color:var(--cliply-body-text)]",
        )}
        data-type={item.type}
      >
        {item.type === "image" && item.thumbnailUrl ? (
          <img
            src={item.thumbnailUrl}
            alt={item.imageAlt ?? item.title}
            className="size-[26px] rounded-[5px] border border-[color:var(--cliply-border)] object-cover"
          />
        ) : (
          <Icon className="size-[15px]" strokeWidth={1.75} />
        )}
      </span>
      <span className="min-w-0">
        <span
          className={clsx(
            "block truncate pr-7 leading-[18px] text-[color:var(--cliply-text)]",
            item.type === "code"
              ? "cliply-code-font text-[12px] font-normal"
              : "text-[13px] font-medium",
          )}
        >
          {renderPreview(item)}
        </span>
        <span className="cliply-row-meta cliply-caption mt-1 flex min-w-0 items-center gap-2 text-[11px] leading-4 text-[color:var(--cliply-muted)]">
          <span className="min-w-0 flex-1 truncate" title={item.sourceApp}>{item.sourceApp}</span>
          <span className="shrink-0 tabular-nums">
            <time dateTime={item.copiedAt}>{formatFullCopiedTime(item.copiedAt)}</time>
          </span>
        </span>
      </span>
      <button
        type="button"
        aria-label={item.isPinned ? "取消固定" : "固定"}
        title={item.isPinned ? "取消固定" : "固定"}
        onClick={(event) => {
          event.stopPropagation();
          onTogglePin(item.id);
        }}
        onDoubleClick={(event) => {
          event.preventDefault();
          event.stopPropagation();
        }}
        data-pinned={item.isPinned ? "true" : "false"}
        className={clsx(
          "cliply-pin-button cliply-interactive absolute right-2.5 top-2 grid size-6 place-items-center rounded-[5px]",
          item.isPinned
            ? "text-[color:var(--cliply-accent-on-soft)] opacity-100"
            : "text-[color:var(--cliply-muted)] opacity-0 hover:bg-[color:var(--cliply-muted-bg)] hover:text-[color:var(--cliply-text)] focus-visible:opacity-100 group-hover:opacity-75",
        )}
      >
        <Pin
          className={clsx(
            "size-3.5",
            item.isPinned && "fill-current",
          )}
          strokeWidth={1.75}
        />
      </button>
    </article>
  );
}

export const ClipboardListItem = memo(ClipboardListItemComponent);
