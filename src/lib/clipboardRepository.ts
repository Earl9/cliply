import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
import type { ClipboardFilter, ClipboardItem, ClipboardItemType } from "@/lib/clipboardTypes";
import { loadDevelopmentMockItems } from "@/lib/devMockData";
import { sortClipboardItems, type ClipboardSortOrder } from "@/lib/clipboardOrder";

export type ClipboardItemDto = {
  id: string;
  itemType: ClipboardItemType;
  title: string;
  previewText: string;
  sourceApp: string;
  sourceWindow?: string | null;
  copiedAt: string;
  createdAt: string;
  relativeTime: string;
  sizeBytes: number;
  isPinned: boolean;
  sensitiveScore?: number;
  isRedacted?: boolean;
  tags: string[];
  thumbnailPath?: string | null;
};

type ClipboardFormatDto = {
  formatName: string;
  mimeType?: string | null;
  dataKind: string;
  sizeBytes: number;
};

type ClipboardItemDetailDto = {
  item: ClipboardItemDto;
  fullText?: string | null;
  thumbnailPath?: string | null;
  imagePath?: string | null;
  imageWidth?: number | null;
  imageHeight?: number | null;
  formats: ClipboardFormatDto[];
};

type ListClipboardItemsOptions = {
  query: string;
  filter: ClipboardFilter;
  limit?: number;
  order?: ClipboardSortOrder;
};

export async function listClipboardItems({
  query,
  filter,
  limit,
  order = "pinned",
}: ListClipboardItemsOptions): Promise<ClipboardItem[]> {
  if (!isTauri()) {
    return sortClipboardItems(await listMockClipboardItems({ query, filter }), order).slice(0, limit ?? 1000);
  }

  if (order === "recent") {
    const items = await invoke<ClipboardItemDto[]>("list_quick_clipboard_items", {
      query: query || null, pinnedOnly: filter === "pinned", limit: limit ?? 1000,
    });
    return items.map(dtoToClipboardItem);
  }

  const itemType = filter !== "all" && filter !== "pinned" ? filter : null;
  const pinnedOnly = filter === "pinned";

  const items = await invoke<ClipboardItemDto[]>("list_clipboard_items", {
    query: query || null,
    itemType,
    pinnedOnly,
    limit: limit ?? 1000,
    offset: 0,
  });

  return items.map(dtoToClipboardItem);
}

export async function getClipboardItemDetail(id: string): Promise<ClipboardItem | null> {
  if (!isTauri()) {
    const items = await loadDevelopmentMockItems();
    return items.find((item) => item.id === id) ?? null;
  }

  const detail = await invoke<ClipboardItemDetailDto>("get_clipboard_item_detail", { id });

  if (!detail) {
    return null;
  }

  return detailDtoToClipboardItem(detail);
}

export async function togglePinClipboardItem(id: string): Promise<ClipboardItem | null> {
  if (!isTauri()) {
    return null;
  }

  const item = await invoke<ClipboardItemDto>("toggle_pin_clipboard_item", { id });
  return dtoToClipboardItem(item);
}

export async function deleteClipboardItem(id: string): Promise<void> {
  if (!isTauri()) {
    return;
  }

  await invoke<void>("delete_clipboard_item", { id });
}

export async function clearClipboardHistory(includePinned = false): Promise<void> {
  if (!isTauri()) {
    return;
  }

  await invoke<void>("clear_clipboard_history", { includePinned });
}

export async function copyClipboardItem(id: string): Promise<void> {
  if (!isTauri()) {
    return;
  }

  await invoke<void>("copy_clipboard_item", { id });
}

export async function pasteClipboardItem(id: string): Promise<void> {
  if (!isTauri()) {
    return;
  }

  await invoke<void>("paste_clipboard_item", { id });
}

export async function pastePlainText(id: string): Promise<void> {
  if (!isTauri()) {
    return;
  }

  await invoke<void>("paste_plain_text", { id });
}

async function listMockClipboardItems({ query, filter }: ListClipboardItemsOptions) {
  const normalizedQuery = query.trim().toLowerCase();
  const items = await loadDevelopmentMockItems();

  return items.filter((item) => {
    const matchesFilter =
      filter === "all" || (filter === "pinned" ? item.isPinned : item.type === filter);

    if (!matchesFilter) {
      return false;
    }

    if (!normalizedQuery) {
      return true;
    }

    const haystack = [
      item.title,
      item.previewText,
      item.fullText,
      item.sourceApp,
      item.sourceWindow,
      item.tags.join(" "),
    ]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();

    return haystack.includes(normalizedQuery);
  });
}

function detailDtoToClipboardItem(detail: ClipboardItemDetailDto): ClipboardItem {
  return {
    ...dtoToClipboardItem(detail.item),
    fullText: detail.fullText ?? detail.item.previewText,
    thumbnailUrl: toAssetUrl(detail.thumbnailPath),
    imageUrl: toAssetUrl(detail.imagePath ?? detail.thumbnailPath),
    imageWidth: detail.imageWidth ?? undefined,
    imageHeight: detail.imageHeight ?? undefined,
    formats: detail.formats.map((format, index) => ({
      id: `${detail.item.id}-format-${index}`,
      formatName: format.formatName,
      mimeType: format.mimeType ?? undefined,
      dataKind: toFormatKind(format.dataKind),
      sizeBytes: format.sizeBytes,
    })),
  };
}

export function dtoToClipboardItem(item: ClipboardItemDto): ClipboardItem {
  return {
    id: item.id,
    type: item.itemType,
    title: item.title,
    previewText: item.previewText,
    sourceApp: item.sourceApp,
    sourceWindow: item.sourceWindow ?? undefined,
    copiedAt: item.copiedAt,
    createdAt: item.createdAt,
    sizeBytes: item.sizeBytes,
    isPinned: item.isPinned,
    sensitiveScore: item.sensitiveScore ?? 0,
    isRedacted: item.isRedacted ?? false,
    tags: item.tags ?? [],
    thumbnailUrl: toAssetUrl(item.thumbnailPath),
    formats: [],
  };
}

function toFormatKind(value: string) {
  if (
    value === "text" ||
    value === "html" ||
    value === "image_file" ||
    value === "binary_file" ||
    value === "external_ref"
  ) {
    return value;
  }

  return "external_ref";
}

function toAssetUrl(path?: string | null) {
  if (!path) {
    return undefined;
  }

  if (path.startsWith("data:") || path.startsWith("http://") || path.startsWith("https://")) {
    return path;
  }

  return isTauri() ? convertFileSrc(path) : path;
}
