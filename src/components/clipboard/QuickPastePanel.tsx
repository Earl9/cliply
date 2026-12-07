import { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { Clipboard, Clock3, Copy, ExternalLink, ImageOff, Loader2, MoreHorizontal, Pause, Pin, Search, Settings, Trash2, Type, X } from "lucide-react";
import type { ClipboardActionKind, ClipboardItem } from "@/lib/clipboardTypes";
import { canRunClipboardAction } from "@/lib/clipboardCapabilities";
import { startMainWindowDragging, startMainWindowResizing } from "@/lib/windowAdapter";
import "./quickPastePanel.css";

export type QuickPastePanelProps = {
  items: ClipboardItem[]; selectedId: string | null; query: string; filter: "all" | "pinned";
  loading: boolean; errorMessage: string | null; monitoringPaused: boolean; shortcut: string;
  onQueryChange: (value: string) => void; onFilterChange: (value: "all" | "pinned") => void;
  onSelectItem: (id: string) => void; onAction: (kind: ClipboardActionKind, id: string) => void;
  onOpenManager: () => void; onOpenSettings: () => void; onHide: () => void;
  onToggleMonitoring: () => void; onClearHistory: () => void;
};

function editable(target: EventTarget | null) {
  if (!(target instanceof Element)) return false;
  if (target.closest("input,textarea,select")) return true;
  for (let node: Element | null = target; node; node = node.parentElement) {
    const value = node.getAttribute("contenteditable")?.toLowerCase();
    if (value === "false") return false;
    if (value === "" || value === "true" || value === "plaintext-only") return true;
  }
  return false;
}

export function QuickPastePanel(props: QuickPastePanelProps) {
  const { items, selectedId, query, filter, loading, errorMessage, monitoringPaused, shortcut,
    onQueryChange, onFilterChange, onSelectItem, onAction, onOpenManager, onOpenSettings,
    onHide, onToggleMonitoring, onClearHistory } = props;
  const root = useRef<HTMLElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const cards = useRef(new Map<string, HTMLButtonElement>());
  const menuRef = useRef<HTMLDivElement>(null);
  const [menu, setMenu] = useState<string | null>(null);
  const current = items.find(item => item.id === selectedId) ?? items[0];

  useEffect(() => { root.current?.focus({ preventScroll: true }); }, []);
  useLayoutEffect(() => { if (selectedId) cards.current.get(selectedId)?.scrollIntoView?.({ block: "nearest" }); }, [selectedId]);
  useLayoutEffect(() => {
    const popup = menuRef.current;
    if (!menu || !popup || !root.current) return;
    const anchor = popup.parentElement?.getBoundingClientRect();
    const bounds = root.current.getBoundingClientRect();
    if (!anchor) return;
    const maxHeight = Math.max(0, bounds.height - 16);
    popup.style.maxHeight = `${maxHeight}px`;
    const height = Math.min(popup.offsetHeight, maxHeight);
    popup.style.left = `${Math.max(bounds.left + 8, Math.min(anchor.right - popup.offsetWidth, bounds.right - popup.offsetWidth - 8))}px`;
    popup.style.top = `${Math.max(bounds.top + 8, Math.min(anchor.bottom + 5, bounds.bottom - height - 8))}px`;
  }, [menu, selectedId]);
  useLayoutEffect(() => {
    menuRef.current?.querySelector<HTMLButtonElement>("button:enabled")?.focus({ preventScroll: true });
  }, [menu]);
  useEffect(() => {
    if (!menu) return;
    const dismiss = (event: PointerEvent) => {
      if (!(event.target instanceof Element) || !event.target.closest("[data-quick-menu]")) setMenu(null);
    };
    const dismissOnResize = () => setMenu(null);
    window.addEventListener("pointerdown", dismiss);
    window.addEventListener("resize", dismissOnResize);
    return () => {
      window.removeEventListener("pointerdown", dismiss);
      window.removeEventListener("resize", dismissOnResize);
    };
  }, [menu]);

  function closeMenu() {
    const trigger = menuRef.current?.previousElementSibling;
    if (trigger instanceof HTMLButtonElement) trigger.focus({ preventScroll: true });
    setMenu(null);
  }
  function clearSearch() {
    onQueryChange("");
    search.current?.focus({ preventScroll: true });
  }
  function action(kind: ClipboardActionKind, item: ClipboardItem) {
    if (!canRunClipboardAction(kind, item)) return;
    closeMenu();
    onAction(kind, item.id);
  }
  function choose(index: number) {
    const item = items[Math.max(0, Math.min(items.length - 1, index))];
    if (!item) return;
    onSelectItem(item.id);
    cards.current.get(item.id)?.focus({ preventScroll: true });
    cards.current.get(item.id)?.scrollIntoView?.({ block: "nearest" });
  }
  function keyDown(event: KeyboardEvent<HTMLElement>) {
    if (event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229 || event.defaultPrevented) return;
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
      event.preventDefault(); setMenu(null); search.current?.focus(); search.current?.select(); return;
    }
    if (event.key === "Escape") {
      event.preventDefault(); event.stopPropagation();
      if (menu) closeMenu();
      else if (query) clearSearch();
      else onHide();
      return;
    }
    if (menuRef.current?.contains(event.target as Node)) {
      if (event.key === "Tab") {
        closeMenu();
        return;
      }
      if (["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) {
        const buttons = Array.from(menuRef.current.querySelectorAll<HTMLButtonElement>("button:enabled"));
        const index = buttons.indexOf(document.activeElement as HTMLButtonElement);
        const next = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1
          : (index + (event.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length;
        event.preventDefault();
        buttons[next]?.focus();
      }
      return;
    }
    if (editable(event.target)) {
      if (event.target === search.current && event.key === "ArrowDown" && !event.altKey && !event.ctrlKey && !event.metaKey) { event.preventDefault(); choose(0); }
      return;
    }
    if (menu || loading || errorMessage || event.altKey) return;
    const targetButton = event.target instanceof Element ? event.target.closest("button") : null;
    if (targetButton && !targetButton.hasAttribute("data-quick-card")) return;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      choose(items.findIndex(item => item.id === current?.id) + (event.key === "ArrowDown" ? 1 : -1));
      return;
    }
    if (!current) return;
    const copy = (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "c";
    if (copy && window.getSelection()?.toString()) return;
    const kind = event.key === "Enter" ? (event.shiftKey ? "pastePlain" : "paste")
      : event.key === "Delete" ? "delete"
      : copy ? "copy"
      : event.ctrlKey && event.key.toLowerCase() === "p" ? "togglePin" : null;
    if (kind) { event.preventDefault(); action(kind, current); }
  }
  const runMenu = (callback: () => void) => { closeMenu(); callback(); };
  function startDragging(event: MouseEvent<HTMLElement>) {
    if (event.button !== 0 || (event.target instanceof Element && event.target.closest("button, [data-quick-menu]"))) return;
    event.preventDefault();
    event.stopPropagation();
    setMenu(null);
    void startMainWindowDragging().catch(error => console.error("拖动窗口失败", error));
  }
  function startResizing(event: MouseEvent<HTMLButtonElement>) {
    if (event.button !== 0) return;
    event.preventDefault();
    event.stopPropagation();
    setMenu(null);
    void startMainWindowResizing().catch(error => console.error("调整窗口大小失败", error));
  }

  return (
    <section className="cliply-quick-panel" ref={root} tabIndex={-1} aria-label="快速粘贴面板" onKeyDown={keyDown}>
      <header className="cliply-quick-header" onMouseDown={startDragging}>
        <span className="cliply-quick-brand" title="拖动以移动窗口"><Clipboard size={15} strokeWidth={1.75} /><strong>剪贴板</strong><span>Cliply</span></span>
        <div className="cliply-quick-header-actions">
          <button className="cliply-quick-icon" aria-label="历史管理" title="打开历史管理" onClick={onOpenManager}><ExternalLink size={15} strokeWidth={1.75} /></button>
          <div data-quick-menu className="cliply-quick-menu-anchor">
            <button className="cliply-quick-icon" aria-label="面板菜单" title="面板菜单" aria-haspopup="menu" aria-expanded={menu === "app"} onClick={() => setMenu(menu === "app" ? null : "app")}><MoreHorizontal size={16} strokeWidth={1.75} /></button>
            {menu === "app" ? <div ref={menuRef} className="cliply-quick-menu" role="menu" aria-label="面板菜单">
              <button role="menuitem" onClick={() => runMenu(onOpenManager)}><ExternalLink size={14} strokeWidth={1.75} />历史管理</button>
              <button role="menuitem" onClick={() => runMenu(onOpenSettings)}><Settings size={14} strokeWidth={1.75} />设置</button>
              <button role="menuitem" onClick={() => runMenu(onToggleMonitoring)}><Pause size={14} strokeWidth={1.75} />{monitoringPaused ? "恢复监听" : "暂停监听"}</button>
              <hr /><button role="menuitem" onClick={() => runMenu(onClearHistory)}><Trash2 size={14} strokeWidth={1.75} />清空未固定记录…</button>
            </div> : null}
          </div>
          <button className="cliply-quick-icon" aria-label="关闭快速面板" title="关闭 · Esc" onClick={onHide}><X size={16} strokeWidth={1.75} /></button>
        </div>
      </header>
      <div className="cliply-quick-search"><Search size={14} strokeWidth={1.75} /><input ref={search} aria-label="搜索剪贴板" placeholder="搜索内容、来源或标签" value={query} onChange={event => onQueryChange(event.target.value)} />{query ? <button className="cliply-quick-icon" aria-label="清空搜索" title="清空搜索" onClick={clearSearch}><X size={13} strokeWidth={1.75} /></button> : <kbd>Ctrl K</kbd>}</div>
      <div className="cliply-quick-tabs" role="tablist" aria-label="剪贴板视图">
        <button role="tab" aria-selected={filter === "all"} onClick={() => { setMenu(null); onFilterChange("all"); }}><Clock3 size={14} strokeWidth={1.75} />最近</button>
        <button role="tab" aria-selected={filter === "pinned"} onClick={() => { setMenu(null); onFilterChange("pinned"); }}><Pin size={13} strokeWidth={1.75} />固定</button>
        <span>{loading ? "读取中" : items.length >= 100 ? "前 100 条" : `${items.length} 条`}</span>
      </div>
      {monitoringPaused ? <div className="cliply-quick-paused"><Pause size={13} strokeWidth={1.75} />监听已暂停<button onClick={onToggleMonitoring}>恢复</button></div> : null}
      <div className="cliply-quick-list" aria-label="剪贴板记录" aria-busy={loading} onScroll={() => setMenu(null)}>
        {errorMessage ? <div className="cliply-quick-empty" role="alert"><Clipboard size={26} strokeWidth={1.5} /><strong>暂时无法读取记录</strong><p>{errorMessage}</p></div>
          : loading ? <div className="cliply-quick-empty" role="status"><Loader2 className="cliply-quick-spinner" size={22} strokeWidth={1.75} /><p>正在读取剪贴板…</p></div>
          : !items.length ? <div className="cliply-quick-empty" role="status">{query ? <Search size={26} strokeWidth={1.5} /> : filter === "pinned" ? <Pin size={26} strokeWidth={1.5} /> : <Clipboard size={28} strokeWidth={1.5} />}<strong>{query ? "没有找到匹配记录" : filter === "pinned" ? "还没有固定记录" : "剪贴板还没有内容"}</strong><p>{query ? "换个关键词试试" : filter === "pinned" ? "点击卡片上的图钉，留住常用内容" : "复制一些文本或图片，它们会出现在这里"}</p></div>
          : items.map(item => <article key={item.id} className={`cliply-quick-card${current?.id === item.id ? " is-selected" : ""}`}>
            <button data-quick-card className="cliply-quick-card-main" ref={element => { if (element) cards.current.set(item.id, element); else cards.current.delete(item.id); }} tabIndex={current?.id === item.id ? 0 : -1} aria-label={`粘贴：${item.title}`} aria-disabled={!canRunClipboardAction("paste", item)} onFocus={() => onSelectItem(item.id)} onClick={() => { onSelectItem(item.id); action("paste", item); }}>
              {item.type === "image" ? (item.thumbnailUrl || item.imageUrl ? <img className="cliply-quick-thumbnail" src={item.thumbnailUrl || item.imageUrl} alt={item.imageAlt || item.title} loading="lazy" draggable={false} /> : <div className="cliply-quick-image-missing"><ImageOff size={20} strokeWidth={1.5} /><span>图片暂未下载</span></div>) : <p className={`cliply-quick-snippet${item.type === "code" ? " is-code" : ""}`}>{item.previewText || item.title}</p>}
              <span className="cliply-quick-meta"><span>{item.sourceApp || "剪贴板"}</span><span>{new Date(item.copiedAt).toLocaleString("zh-CN", { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" })}</span></span>
            </button>
            <div className="cliply-quick-card-tools" data-quick-menu>
              <button className={`cliply-quick-icon${item.isPinned ? " is-pinned" : ""}`} aria-label={`${item.isPinned ? "取消固定" : "固定"}：${item.title}`} title={item.isPinned ? "取消固定" : "固定"} aria-pressed={item.isPinned} onClick={() => action("togglePin", item)}><Pin size={13} strokeWidth={1.75} fill={item.isPinned ? "currentColor" : "none"} /></button>
              <button className="cliply-quick-icon" aria-label={`更多操作：${item.title}`} title="更多操作" aria-haspopup="menu" aria-expanded={menu === item.id} onClick={() => setMenu(menu === item.id ? null : item.id)}><MoreHorizontal size={15} strokeWidth={1.75} /></button>
              {menu === item.id ? <div ref={menuRef} className="cliply-quick-menu" role="menu" aria-label="记录操作">
                <button role="menuitem" disabled={!canRunClipboardAction("copy", item)} onClick={() => action("copy", item)}><Copy size={14} strokeWidth={1.75} />复制</button>
                <button role="menuitem" disabled={!canRunClipboardAction("pastePlain", item)} onClick={() => action("pastePlain", item)}><Type size={14} strokeWidth={1.75} />{item.type === "image" ? "粘贴图片路径" : "无格式粘贴"}</button>
                <hr /><button role="menuitem" className="is-danger" onClick={() => action("delete", item)}><Trash2 size={14} strokeWidth={1.75} />删除记录</button>
              </div> : null}
            </div>
          </article>)}
      </div>
      <footer className="cliply-quick-footer"><span><kbd>↑ ↓</kbd> 选择 <kbd>Enter</kbd> 粘贴</span><span title={shortcut} className="cliply-quick-shortcut"><i className={monitoringPaused ? "is-paused" : ""} />{shortcut.replaceAll("+", " + ")}</span></footer>
      <button className="cliply-quick-resize" aria-label="调整窗口大小" title="拖动调整窗口宽度和高度" tabIndex={-1} onMouseDown={startResizing}><span aria-hidden="true" /></button>
    </section>
  );
}
