import { useCallback, useEffect, useRef, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { listClipboardItems } from "@/lib/clipboardRepository";
import type { ClipboardFilter, ClipboardItem } from "@/lib/clipboardTypes";

type ListMutation = (items: ClipboardItem[]) => ClipboardItem[];
const listError = "无法读取剪贴板历史记录，请稍后重试";
const emptyItems: ClipboardItem[] = [];

import { sortClipboardItems, type ClipboardSortOrder } from "@/lib/clipboardOrder";

export function useClipboardList(limit: number, order: ClipboardSortOrder = "pinned") {
  const sortItems = useCallback((items: ClipboardItem[]) => sortClipboardItems(items, order), [order]);
  const [allItems, setAllItems] = useState<ClipboardItem[]>([]);
  const [filteredItems, setFilteredItems] = useState<ClipboardItem[]>([]);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<ClipboardFilter>("all");
  const [allLoading, setAllLoading] = useState(isTauri());
  const [filteredLoading, setFilteredLoading] = useState(false);
  const requestKey = JSON.stringify([order, limit]);
  const [loadedRequestKey, setLoadedRequestKey] = useState(requestKey);
  const [allError, setAllError] = useState<string | null>(null);
  const [filteredError, setFilteredError] = useState<string | null>(null);
  const [fullRefreshToken, setFullRefreshToken] = useState(0);
  const [filteredRefreshToken, setFilteredRefreshToken] = useState(0);
  const allJournal = useRef<ListMutation[] | null>(null);
  const filteredJournal = useRef<ListMutation[] | null>(null);
  const pendingRemovals = useRef(new Map<string, string>());
  const viewKey = JSON.stringify([query, filter, order, limit]);
  const [loadedFilteredKey, setLoadedFilteredKey] = useState<string | null>(null);
  const currentView = useRef({ viewKey, filter, limit });
  useEffect(() => { currentView.current = { viewKey, filter, limit }; }, [viewKey, filter, limit]);

  const withoutPending = useCallback((items: ClipboardItem[]) =>
    items.filter((item) => !pendingRemovals.current.has(item.id)), []);

  // Record mutations outside React's state updater: strict-mode replays must
  // not append events twice. Each request owns only the changes since it began.
  const mutateAll = useCallback((mutation: ListMutation) => {
    allJournal.current?.push(mutation);
    setAllItems((items) => withoutPending(mutation(items)));
  }, [withoutPending]);
  const mutateFiltered = useCallback((mutation: ListMutation) => {
    filteredJournal.current?.push(mutation);
    setFilteredItems((items) => withoutPending(mutation(items)));
  }, [withoutPending]);
  const refreshAll = useCallback(() => setFullRefreshToken((token) => token + 1), []);
  const refreshFiltered = useCallback(() => setFilteredRefreshToken((token) => token + 1), []);

  useEffect(() => {
    let cancelled = false;
    const journal: ListMutation[] = [];
    allJournal.current = journal;
    listClipboardItems({ query: "", filter: "all", limit, order })
      .then((items) => {
        if (cancelled) return;
        setAllItems(sortItems(withoutPending(journal.reduce((snapshot, mutation) => mutation(snapshot), items))));
        setAllError(null);
      })
      .catch(() => { if (!cancelled) setAllError(listError); })
      .finally(() => {
        if (!cancelled) { setAllLoading(false); setLoadedRequestKey(requestKey); }
        if (allJournal.current === journal) allJournal.current = null;
      });
    return () => {
      cancelled = true;
      if (allJournal.current === journal) allJournal.current = null;
    };
  }, [fullRefreshToken, limit, order, requestKey, sortItems, withoutPending]);

  const isDefaultView = query === "" && filter === "all";
  useEffect(() => {
    if (isDefaultView) return;
    let cancelled = false;
    const journal: ListMutation[] = [];
    filteredJournal.current = journal;
    setFilteredLoading(true);
    listClipboardItems({ query, filter, limit, order })
      .then((items) => {
        if (cancelled) return;
        setFilteredItems(sortItems(withoutPending(journal.reduce((snapshot, mutation) => mutation(snapshot), items))));
        setFilteredError(null);
        setLoadedFilteredKey(viewKey);
      })
      .catch(() => {
        if (!cancelled) {
          setFilteredError(listError);
          setFilteredItems([]);
          setLoadedFilteredKey(viewKey);
        }
      })
      .finally(() => {
        if (!cancelled) setFilteredLoading(false);
        if (filteredJournal.current === journal) filteredJournal.current = null;
      });
    return () => {
      cancelled = true;
      if (filteredJournal.current === journal) filteredJournal.current = null;
    };
  }, [isDefaultView, query, filter, limit, order, sortItems, viewKey, filteredRefreshToken, fullRefreshToken, withoutPending]);

  const upsertItem = useCallback((updatedItem: ClipboardItem) => {
    if (pendingRemovals.current.has(updatedItem.id)) return false;
    const maxItems = currentView.current.limit;
    mutateAll((items) => sortItems([
      ...items.filter((item) => item.id !== updatedItem.id), updatedItem,
    ]).slice(0, Math.max(1, maxItems)));
    refreshFiltered();
    return true;
  }, [mutateAll, refreshFiltered, sortItems]);

  const patchPinnedItem = useCallback((id: string, updatedItem: ClipboardItem | null) => {
    const patch: ListMutation = (items) => sortItems(items.map((item) =>
      item.id === id ? updatedItem ?? { ...item, isPinned: !item.isPinned } : item));
    mutateAll(patch);
    const pinnedOnly = currentView.current.filter === "pinned";
    mutateFiltered((items) => patch(items).filter((item) => !pinnedOnly || item.isPinned));
  }, [mutateAll, mutateFiltered, sortItems]);

  const beginRemoval = useCallback((id: string) => {
    pendingRemovals.current.set(id, currentView.current.viewKey);
    const remove: ListMutation = (items) => items.filter((item) => item.id !== id);
    mutateAll(remove);
    mutateFiltered(remove);
  }, [mutateAll, mutateFiltered]);

  const commitRemoval = useCallback((id: string) => {
    pendingRemovals.current.delete(id);
    // Also journal completion for requests that began during the optimistic
    // deletion; they may contain the row even though deletion preceded them.
    const remove: ListMutation = (items) => items.filter((item) => item.id !== id);
    mutateAll(remove);
    mutateFiltered(remove);
  }, [mutateAll, mutateFiltered]);

  const rollbackRemoval = useCallback((id: string, item: ClipboardItem | null) => {
    const originalView = pendingRemovals.current.get(id);
    pendingRemovals.current.delete(id);
    if (!item) { refreshAll(); return; }
    const restore: ListMutation = (items) => items.some((current) => current.id === id)
      ? items : sortItems([...items, item]);
    mutateAll(restore);
    if (originalView === currentView.current.viewKey) mutateFiltered(restore);
    else refreshFiltered();
  }, [mutateAll, mutateFiltered, refreshAll, refreshFiltered, sortItems]);

  const matchesView = isDefaultView ? loadedRequestKey === requestKey : loadedFilteredKey === viewKey;
  const items = isDefaultView ? allItems : filteredItems;
  const error = isDefaultView ? allError : filteredError;
  return {
    allItems, visibleItems: matchesView && !error ? items : emptyItems,
    query, setQuery, filter, setFilter,
    loading: !matchesView || (isDefaultView ? allLoading : filteredLoading),
    listErrorMessage: matchesView ? error : null,
    refreshAll, upsertItem, patchPinnedItem, beginRemoval, commitRemoval, rollbackRemoval,
  };
}
