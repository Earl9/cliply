import { canRunClipboardAction } from "@/lib/clipboardCapabilities";
import {
  clearClipboardHistory,
  copyClipboardItem,
  deleteClipboardItem,
  dtoToClipboardItem,
  getClipboardItemDetail,
  pasteClipboardItem,
  pastePlainText,
  togglePinClipboardItem,
  type ClipboardItemDto,
} from "@/lib/clipboardRepository";
import type {
  ClipboardActionKind,
  ClipboardActionStatus,
  ClipboardItem,
} from "@/lib/clipboardTypes";
import { getCliplyDebugInfo } from "@/lib/debugInfo";
import { trackEventListeners } from "@/lib/eventListeners";
import { clampIndex } from "@/lib/keyboard";
import {
  getCliplySettings,
  setMonitoringPaused,
  updateCliplySettings,
} from "@/lib/settingsRepository";
import type { CliplySettings } from "@/stores/settingsStore";
import { defaultSettingsState } from "@/stores/settingsStore";
import { useClipboardList } from "@/stores/useClipboardList";
import { type ClipboardSortOrder } from "@/lib/clipboardOrder";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";

const actionLabels: Record<ClipboardActionKind, string> = {
  paste: "已粘贴",
  copy: "已复制到剪贴板",
  pastePlain: "已粘贴为纯文本",
  togglePin: "记录固定状态已更新",
  delete: "记录已删除",
};

const actionErrorLabels: Record<Extract<ClipboardActionKind, "paste" | "copy" | "pastePlain">, string> = {
  paste: "无法粘贴到目标窗口，已尝试将内容复制到剪贴板",
  copy: "复制失败",
  pastePlain: "无法粘贴为纯文本",
};

type StoreErrorKind = "list" | "detail" | "settings";

const storeErrorLabels: Record<StoreErrorKind, string> = {
  list: "无法读取剪贴板历史记录，请稍后重试",
  detail: "无法读取记录详情",
  settings: "无法保存设置，请检查快捷键和本地文件权限",
};

function isEditableShortcutTarget(target: EventTarget | null) {
  if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return true;
  let element = target instanceof Element ? target : target instanceof Node ? target.parentElement : null;
  if (element instanceof HTMLElement && element.isContentEditable) return true;
  // 兼容未实现 isContentEditable 的宿主，也覆盖可编辑区域中的 SVG/子节点。
  while (element) {
    const editable = element.getAttribute("contenteditable")?.toLowerCase();
    if (editable === "" || editable === "true" || editable === "plaintext-only") return true;
    if (editable === "false") return false;
    element = element.parentElement;
  }
  return false;
}

function hasSelectedPageText() {
  const selection = window.getSelection();
  return Boolean(selection && !selection.isCollapsed && selection.toString().length > 0);
}

export function useClipboardStore({ order = "pinned", loadDetail = true }: { order?: ClipboardSortOrder; loadDetail?: boolean } = {}) {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const selectedIdRef = useRef(selectedId);
  useLayoutEffect(() => { selectedIdRef.current = selectedId; }, [selectedId]);
  const [detail, setDetail] = useState<ClipboardItem | null>(null);
  const [detailRefreshToken, setDetailRefreshToken] = useState(0);
  const detailGeneration = useRef(0);
  const invalidateDetail = useCallback(() => {
    // Invalidate immediately, before effects run: an old promise can settle
    // in the same event turn as the backend's change notification.
    detailGeneration.current += 1;
    setDetail(null);
    setDetailRefreshToken((token) => token + 1);
  }, []);
  const [actionStatus, setActionStatus] = useState<ClipboardActionStatus>(null);
  const [settings, setSettingsState] = useState<CliplySettings>(defaultSettingsState);
  // C2：详情读取失败只影响详情面板，不再借用列表错误状态。
  const [detailErrorMessage, setDetailErrorMessage] = useState<string | null>(null);
  const [monitoringErrorMessage, setMonitoringErrorMessage] = useState<string | null>(null);
  const [dialogs, setDialogs] = useState({
    settings: false,
    about: false,
    clearHistory: false,
  });
  const visibleItemsRef = useRef<ClipboardItem[]>([]);

  useEffect(() => {
    let cancelled = false;

    getCliplySettings()
      .then((nextSettings) => {
        if (!cancelled) {
          setSettingsState(nextSettings);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setMonitoringErrorMessage(storeErrorLabels.settings);
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  const {
    allItems, visibleItems, query, setQuery, filter, setFilter, loading, listErrorMessage,
    refreshAll, upsertItem, patchPinnedItem, beginRemoval, commitRemoval, rollbackRemoval,
  } = useClipboardList(order === "recent" ? Math.min(settings.maxHistoryItems, 100) : settings.maxHistoryItems, order);

  // 选中项失效时回落到第一条——列表内容变化的唯一收敛点。
  useEffect(() => {
    setSelectedId((currentSelectedId) => {
      if (visibleItems.some((item) => item.id === currentSelectedId)) {
        return currentSelectedId;
      }

      return visibleItems[0]?.id ?? null;
    });
  }, [visibleItems]);

  useEffect(() => {
    visibleItemsRef.current = visibleItems;
  }, [visibleItems]);

  useEffect(() => {
    if (!isTauri()) {
      return;
    }

    const registrations = [
      listen("clipboard-items-changed", () => {
        refreshAll();
        invalidateDetail();
      }),
      listen<ClipboardItemDto>("clipboard-item-upserted", (event) => {
        const updatedItem = dtoToClipboardItem(event.payload);
        if (!upsertItem(updatedItem)) return;
        if (updatedItem.id === selectedIdRef.current) invalidateDetail();
        setSelectedId((currentSelectedId) => currentSelectedId ?? updatedItem.id);
      }),
      listen<CliplySettings>("cliply-settings-changed", (event) => {
        setSettingsState(event.payload);
      }),
      listen<string>("cliply-error", (event) => {
        setActionStatus({
          label: event.payload,
          itemTitle: "Cliply 将自动重试。",
          at: Date.now(),
          tone: "error",
        });
      }),
    ];
    return trackEventListeners(registrations, () => {
      setActionStatus({
        label: "无法监听剪贴板更新",
        itemTitle: "列表可能不会自动刷新",
        at: Date.now(),
        tone: "error",
      });
    });
  }, [refreshAll, upsertItem, invalidateDetail]);

  useEffect(() => {
    // Refreshing the same ID must discard stale content too.
    setDetail(null);
    setDetailErrorMessage(null);

    if (!selectedId || !loadDetail) {
      setDetail(null);
      return;
    }

    let cancelled = false;
    const generation = detailGeneration.current;

    getClipboardItemDetail(selectedId)
      .then((item) => {
        if (!cancelled && generation === detailGeneration.current) {
          setDetail(item);
          setDetailErrorMessage(null);
        }
      })
      .catch((error) => {
        if (!cancelled && generation === detailGeneration.current) {
          setDetail(null);
          // C2：详情错误只影响详情面板，不再污染列表错误（那会整块替换历史列表）。
          setDetailErrorMessage(
            isMissingClipboardItemError(error) ? null : storeErrorLabels.detail,
          );
        }
      });

    return () => {
      cancelled = true;
    };
  }, [selectedId, detailRefreshToken, loadDetail]);

  useEffect(() => {
    if (!actionStatus) {
      return;
    }

    const timeout = window.setTimeout(
      () => setActionStatus(null),
      actionStatus.tone === "error" ? 3000 : 1400,
    );
    return () => window.clearTimeout(timeout);
  }, [actionStatus]);

  const counts = useMemo(() => {
    let text = 0;
    let link = 0;
    let image = 0;
    let code = 0;
    let pinned = 0;
    for (const item of allItems) {
      if (item.type === "text") text += 1;
      else if (item.type === "link") link += 1;
      else if (item.type === "image") image += 1;
      else if (item.type === "code") code += 1;
      if (item.isPinned) pinned += 1;
    }
    return {
      all: allItems.length,
      text,
      link,
      image,
      code,
      pinned,
    };
  }, [allItems]);

  // C1：详情必须与当前选中项一致才可使用，否则回落到列表中的对应条目。
  const selectedItem = useMemo(() => {
    const fromList =
      visibleItems.find((item) => item.id === selectedId) ?? visibleItems[0] ?? null;

    if (detail && selectedId && fromList?.id === selectedId && detail.id === selectedId) {
      return detail;
    }

    return fromList;
  }, [detail, selectedId, visibleItems]);

  const selectItem = useCallback((id: string) => {
    setSelectedId(id);
  }, []);

  const resetQuickView = useCallback(() => {
    setQuery("");
    setFilter("all");
    setSelectedId(null);
    refreshAll();
    setActionStatus(null);
  }, [refreshAll, setQuery, setFilter]);

  const patchPinnedState = useCallback(
    (id: string, updatedItem: ClipboardItem | null) => {
      const patchItem = (item: ClipboardItem) =>
        item.id === id ? updatedItem ?? { ...item, isPinned: !item.isPinned } : item;

      patchPinnedItem(id, updatedItem);
      setDetail((item) => {
        if (item?.id !== id) {
          return item;
        }

        const patchedItem = patchItem(item);
        return {
          ...item,
          ...patchedItem,
          fullText: item.fullText,
          imageUrl: item.imageUrl,
          imageWidth: item.imageWidth,
          imageHeight: item.imageHeight,
          formats: item.formats,
        };
      });
    },
    [patchPinnedItem],
  );

  const updatePinnedState = useCallback(
    async (id: string) => {
      try {
        const updatedItem = await togglePinClipboardItem(id);
        patchPinnedState(id, updatedItem);
        return true;
      } catch {
        setActionStatus({
          label: "数据库写入失败",
          itemTitle: id,
          at: Date.now(),
          tone: "error",
        });
        return false;
      }
    },
    [patchPinnedState],
  );

  const moveSelection = useCallback(
    (direction: 1 | -1) => {
      if (!visibleItems.length) {
        return;
      }

      const currentIndex = visibleItems.findIndex((item) => item.id === selectedId);
      const nextIndex = clampIndex(
        (currentIndex === -1 ? 0 : currentIndex) + direction,
        visibleItems.length,
      );
      setSelectedId(visibleItems[nextIndex].id);
    },
    [selectedId, visibleItems],
  );

  const removeItem = useCallback(
    async (id: string) => {
      const removedItem = visibleItems.find((item) => item.id === id) ?? selectedItem;
      const removedIndex = visibleItems.findIndex((item) => item.id === id);
      const nextItems = visibleItems.filter((item) => item.id !== id);
      const nextSelectedId =
        nextItems[Math.min(Math.max(removedIndex, 0), nextItems.length - 1)]?.id ?? null;

      beginRemoval(id);
      setSelectedId(nextSelectedId);
      setDetail((item) => (item?.id === id ? null : item));

      try {
        await deleteClipboardItem(id);
        commitRemoval(id);
      } catch {
        rollbackRemoval(id, removedItem);
        setSelectedId(id);
        setDetail((item) => (item && item.id !== id ? item : removedItem ?? null));
        setActionStatus({
          label: "数据库写入失败",
          itemTitle: removedItem?.title ?? id,
          at: Date.now(),
          tone: "error",
        });
        return;
      }

      if (removedItem) {
        setActionStatus({
          label: actionLabels.delete,
          itemTitle: removedItem.title,
          at: Date.now(),
        });
      }
    },
    [beginRemoval, commitRemoval, rollbackRemoval, selectedItem, visibleItems],
  );

  const findActionItem = useCallback(
    (id?: string) =>
      id
        ? (detail?.id === id ? detail : null) ??
        visibleItems.find((item) => item.id === id) ??
        allItems.find((item) => item.id === id) ??
        null
        : selectedItem,
    [allItems, detail, selectedItem, visibleItems],
  );

  const runClipboardAction = useCallback(
    (kind: ClipboardActionKind, itemId?: string) => {
      const item = findActionItem(itemId);
      if (!item) {
        return;
      }

      if (itemId && itemId !== selectedId) {
        setSelectedId(itemId);
      }

      if (!canRunClipboardAction(kind, item)) {
        setActionStatus({
          label: "当前记录没有可粘贴的文本",
          itemTitle: item.title,
          at: Date.now(),
          tone: "error",
        });
        return;
      }

      if (kind === "togglePin") {
        void updatePinnedState(item.id).then((ok) => {
          if (ok) {
            setActionStatus({
              label: actionLabels.togglePin,
              itemTitle: item.title,
              at: Date.now(),
            });
          }
        });
        return;
      }

      if (kind === "delete") {
        void removeItem(item.id);
        return;
      }

      const command =
        kind === "copy"
          ? copyClipboardItem(item.id)
          : kind === "pastePlain"
            ? pastePlainText(item.id)
            : kind === "paste"
              ? pasteClipboardItem(item.id)
              : Promise.resolve();

      void command
        .then(() => {
          setActionStatus({
            label:
              kind === "pastePlain" && item.type === "image"
                ? "已粘贴图片路径"
                : actionLabels[kind],
            itemTitle: item.title,
            at: Date.now(),
          });
        })
        .catch(() => {
          setActionStatus({
            label: actionErrorLabels[kind as "paste" | "copy" | "pastePlain"],
            itemTitle: item.title,
            at: Date.now(),
            tone: "error",
          });
        });
    },
    [findActionItem, removeItem, selectedId, updatePinnedState],
  );

  const togglePinItem = useCallback(
    (id: string) => {
      // 用 ref 读取列表，避免该回调身份随每次列表变化而失效（会让 memo 的列表行整体重渲染）。
      const item = visibleItemsRef.current.find((currentItem) => currentItem.id === id);
      if (!item) {
        return;
      }

      void updatePinnedState(id).then((ok) => {
        if (ok) {
          setActionStatus({
            label: actionLabels.togglePin,
            itemTitle: item.title,
            at: Date.now(),
          });
        }
      });
    },
    [updatePinnedState],
  );

  const copyDebugPath = useCallback(async (pathKind: "dataDir" | "logPath" | "databasePath") => {
    try {
      const debugInfo = await getCliplyDebugInfo();
      const value = debugInfo[pathKind];
      await navigator.clipboard.writeText(value);
      const labels = {
        dataDir: "数据目录路径已复制",
        logPath: "日志文件路径已复制",
        databasePath: "数据库文件路径已复制",
      };
      setActionStatus({
        label: labels[pathKind],
        itemTitle: value,
        at: Date.now(),
      });
    } catch {
      setActionStatus({
        label: "无法复制路径",
        itemTitle: "请在“设置 > 关于”中查看路径",
        at: Date.now(),
        tone: "error",
      });
    }
  }, []);

  const handleGlobalKeyDown = useCallback(
    (event: KeyboardEvent) => {
      const isEditableTarget = isEditableShortcutTarget(event.target);
      const isCopyShortcut = event.key.toLowerCase() === "c" && (event.ctrlKey || event.metaKey);

      if (
        event.isComposing || event.keyCode === 229 || event.defaultPrevented ||
        isEditableTarget ||
        (isCopyShortcut && hasSelectedPageText()) ||
        dialogs.settings ||
        dialogs.about ||
        dialogs.clearHistory
      ) {
        return;
      }

      if (event.key === "ArrowDown") {
        event.preventDefault();
        moveSelection(1);
        return;
      }

      if (event.key === "ArrowUp") {
        event.preventDefault();
        moveSelection(-1);
        return;
      }

      if (event.key.toLowerCase() === "p" && event.ctrlKey) {
        event.preventDefault();
        runClipboardAction("togglePin");
        return;
      }

      if (event.key === "Delete") {
        event.preventDefault();
        runClipboardAction("delete");
        return;
      }

      if (isCopyShortcut) {
        event.preventDefault();
        runClipboardAction("copy");
        return;
      }

      if (event.key === "Enter") {
        event.preventDefault();
        runClipboardAction(event.shiftKey ? "pastePlain" : "paste");
      }
    },
    [
      dialogs.about,
      dialogs.clearHistory,
      dialogs.settings,
      moveSelection,
      runClipboardAction,
    ],
  );

  const clearHistory = useCallback(() => {
    void clearClipboardHistory(false)
      .then(() => {
        setActionStatus({
          label: "剪贴板历史记录已清空",
          itemTitle: "固定记录已保留",
          at: Date.now(),
        });
      })
      .catch(() => {
        setActionStatus({
          label: "无法清空剪贴板历史记录",
          itemTitle: "剪贴板历史记录未删除",
          at: Date.now(),
          tone: "error",
        });
      });
  }, []);

  const closeDialogs = useCallback(() => {
    setDialogs({
      settings: false,
      about: false,
      clearHistory: false,
    });
  }, []);

  const clearActionStatus = useCallback(() => {
    setActionStatus(null);
  }, []);

  const openSettings = useCallback(() => {
    setActionStatus(null);
    setDialogs({
      settings: true,
      about: false,
      clearHistory: false,
    });
  }, []);

  const openAbout = useCallback(() => {
    setDialogs({
      settings: false,
      about: true,
      clearHistory: false,
    });
  }, []);

  const requestClearHistory = useCallback(() => {
    setDialogs({
      settings: false,
      about: false,
      clearHistory: true,
    });
  }, []);

  const confirmClearHistory = useCallback(() => {
    closeDialogs();
    clearHistory();
  }, [clearHistory, closeDialogs]);

  const setSettings = useCallback(async (nextSettings: CliplySettings) => {
    const previousSettings = settings;
    setSettingsState(nextSettings);
    try {
      const savedSettings = await updateCliplySettings(nextSettings);
      setSettingsState(savedSettings);
      setMonitoringErrorMessage(null);
    } catch (error) {
      const message = error instanceof Error ? error.message : storeErrorLabels.settings;
      setSettingsState(previousSettings);
      setMonitoringErrorMessage(message || "无法保存设置，请检查本地文件权限");
      throw new Error(message || storeErrorLabels.settings, { cause: error });
    }
  }, [settings]);

  const toggleMonitoring = useCallback(() => {
    const paused = !settings.pauseMonitoring;
    setSettingsState((current) => ({ ...current, pauseMonitoring: paused }));
    void setMonitoringPaused(paused)
      .then((savedSettings) => {
        setSettingsState(savedSettings);
        setActionStatus({
          label: savedSettings.pauseMonitoring ? "监听已暂停" : "监听已恢复",
          itemTitle: "剪贴板监听设置已保存",
          at: Date.now(),
        });
      })
      .catch(() => {
        setSettingsState((current) => ({ ...current, pauseMonitoring: !paused }));
        setActionStatus({
          label: "无法保存监听设置",
          itemTitle: "监听状态未更改",
          at: Date.now(),
          tone: "error",
        });
      });
  }, [settings.pauseMonitoring]);

  return {
    state: {
      items: allItems,
      selectedId,
      query,
      filter,
      loading,
      detail,
      listErrorMessage,
      detailErrorMessage,
      monitoringErrorMessage,
    },
    filteredItems: visibleItems,
    selectedItem,
    counts,
    actionStatus,
    settings,
    dialogs,
    setQuery,
    resetQuickView,
    setFilter,
    selectItem,
    moveSelection,
    runMockAction: runClipboardAction,
    togglePinItem,
    copyDebugPath,
    requestClearHistory,
    confirmClearHistory,
    setSettings,
    openSettings,
    openAbout,
    closeDialogs,
    clearActionStatus,
    toggleMonitoring,
    handleGlobalKeyDown,
  };
}

function isMissingClipboardItemError(error: unknown) {
  const message = error instanceof Error ? error.message : String(error);
  return (
    message.includes("Query returned no rows") ||
    message.includes("clipboard item was not found")
  );
}
