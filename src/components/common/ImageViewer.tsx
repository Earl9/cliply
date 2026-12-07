import { useEffect } from "react";
import { Maximize2, X } from "lucide-react";
import { IconButton } from "@/components/common/IconButton";
import type { ClipboardItem } from "@/lib/clipboardTypes";

type ImageViewerProps = {
  item: ClipboardItem | null;
  onClose: () => void;
};

export function ImageViewer({ item, onClose }: ImageViewerProps) {
  const imageUrl = item?.type === "image" ? (item.imageUrl ?? item.thumbnailUrl) : undefined;

  useEffect(() => {
    if (!imageUrl) {
      return;
    }

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        onClose();
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [imageUrl, onClose]);

  if (!item || !imageUrl) {
    return null;
  }

  return (
    <div
      className="fixed inset-0 z-[60] grid grid-cols-[minmax(0,1fr)] grid-rows-[48px_1fr] bg-black/82 backdrop-blur-md"
      onPointerDown={onClose}
    >
      <header
        className="flex h-12 items-center justify-between border-b border-white/10 px-3 text-white"
        onPointerDown={(event) => event.stopPropagation()}
      >
        <div className="flex min-w-0 items-center gap-2.5">
          <Maximize2 className="size-4 shrink-0 text-white/60" strokeWidth={1.75} />
          <div className="min-w-0">
            <div className="truncate text-[13px] font-medium">{item.title}</div>
            <div className="text-[11px] tabular-nums text-white/60">{imageTitle(item)}</div>
          </div>
        </div>
        <IconButton
          label="关闭图片"
          className="size-7 text-white/74 hover:bg-white/12 hover:text-white active:bg-white/16"
          onClick={onClose}
        >
          <X className="size-4" strokeWidth={1.75} />
        </IconButton>
      </header>
      <div className="grid min-h-0 place-items-center p-4" onPointerDown={(event) => event.stopPropagation()}>
        <img
          src={imageUrl}
          alt={item.imageAlt ?? item.title}
          className="max-h-full max-w-full rounded-[8px] border border-white/10 object-contain shadow-[0_24px_64px_rgba(0,0,0,0.45)]"
          draggable={false}
        />
      </div>
    </div>
  );
}

function imageTitle(item: ClipboardItem) {
  if (item.imageWidth && item.imageHeight) {
    return `${item.imageWidth} x ${item.imageHeight}`;
  }

  return item.sourceApp;
}
