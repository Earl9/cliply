import { ClipboardList, Maximize2, Minimize2, Minus, MoreHorizontal, Pin, Settings, X } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { clsx } from "clsx";
import cliplyLogo from "@/assets/cliply-logo-20.png";
import {
  hideMainWindow,
  isMainWindowMaximized,
  minimizeMainWindow,
  toggleMainWindowMaximize,
} from "@/lib/windowAdapter";

type TitleBarProps = {
  windowPinned: boolean;
  monitoringPaused: boolean;
  onToggleWindowPin: () => void;
  onOpenSettings: () => void;
  onOpenAbout: () => void;
  onClearHistory: () => void;
  onToggleMonitoring: () => void;
  onOpenQuickPanel?: () => void;
  onPrefetchSettings?: () => void;
  onPrefetchAbout?: () => void;
};

export function TitleBar({
  windowPinned,
  monitoringPaused,
  onToggleWindowPin,
  onOpenSettings,
  onOpenAbout,
  onClearHistory,
  onToggleMonitoring,
  onOpenQuickPanel,
  onPrefetchSettings,
  onPrefetchAbout,
}: TitleBarProps) {
  const [menuOpen, setMenuOpen] = useState(false);
  const [maximized, setMaximized] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    let cancelled = false;

    void isMainWindowMaximized()
      .then((nextMaximized) => {
        if (!cancelled) {
          setMaximized(nextMaximized);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setMaximized(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!menuOpen) {
      return;
    }

    const onPointerDown = (event: PointerEvent) => {
      if (!menuRef.current?.contains(event.target as Node)) {
        setMenuOpen(false);
      }
    };

    window.addEventListener("pointerdown", onPointerDown);
    return () => window.removeEventListener("pointerdown", onPointerDown);
  }, [menuOpen]);

  const runMenuAction = (action: () => void) => {
    setMenuOpen(false);
    action();
  };

  const toggleMaximize = async () => {
    try {
      setMaximized(await toggleMainWindowMaximize());
    } catch {
      setMaximized(await isMainWindowMaximized().catch(() => false));
    }
  };

  return (
    <header
      className="cliply-titlebar flex h-10 shrink-0 select-none items-center justify-between pl-3 pr-0"
      data-tauri-drag-region
      onDoubleClick={() => void toggleMaximize()}
    >
      <div className="flex min-w-0 items-center gap-2" data-tauri-drag-region>
        <img
          src={cliplyLogo}
          alt="Cliply"
          className="size-[18px] object-contain"
          draggable={false}
          data-tauri-drag-region
        />
        <span
          className="cliply-title truncate text-[12.5px] font-medium text-[color:var(--cliply-text)]"
          data-tauri-drag-region
        >
          Cliply
        </span>
      </div>

      <div
        className="flex h-full items-center"
        onMouseDown={(event) => event.stopPropagation()}
        onDoubleClick={(event) => event.stopPropagation()}
      >
        {onOpenQuickPanel ? (
          <TitleBarButton label="快速粘贴面板" onClick={onOpenQuickPanel}>
            <ClipboardList className="size-[15px]" strokeWidth={1.75} />
          </TitleBarButton>
        ) : null}
        <TitleBarButton
          label={windowPinned ? "取消置顶" : "置顶窗口"}
          active={windowPinned}
          onMouseDown={(event) => event.stopPropagation()}
          onClick={onToggleWindowPin}
        >
          <Pin className={clsx("size-[15px]", windowPinned && "fill-current")} strokeWidth={1.75} />
        </TitleBarButton>
        <TitleBarButton
          label="设置"
          onPointerEnter={onPrefetchSettings}
          onFocus={onPrefetchSettings}
          onMouseDown={(event) => event.stopPropagation()}
          onClick={onOpenSettings}
        >
          <Settings className="size-[15px]" strokeWidth={1.75} />
        </TitleBarButton>
        <div ref={menuRef} className="relative h-full">
          <TitleBarButton
            label="更多"
            active={menuOpen}
            onPointerEnter={onPrefetchAbout}
            onMouseDown={(event) => event.stopPropagation()}
            onClick={() => setMenuOpen((open) => !open)}
          >
            <MoreHorizontal className="size-[15px]" strokeWidth={1.75} />
          </TitleBarButton>
          {menuOpen ? (
            <div
              className="cliply-menu absolute right-1.5 top-9 z-20 w-40 overflow-hidden rounded-[8px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel-strong)] p-1 shadow-[var(--cliply-shadow-popover)]"
              style={{ transformOrigin: "top right" }}
            >
              <MenuButton onClick={() => runMenuAction(onToggleMonitoring)}>
                {monitoringPaused ? "恢复监听" : "暂停监听"}
              </MenuButton>
              <MenuButton onClick={() => runMenuAction(onClearHistory)}>清空未固定记录</MenuButton>
              <div className="my-1 border-t border-[color:var(--cliply-border-soft)]" />
              <MenuButton onClick={() => runMenuAction(onOpenAbout)}>关于 Cliply</MenuButton>
            </div>
          ) : null}
        </div>
        <div className="mx-0.5 h-3.5 w-px bg-[color:var(--cliply-border)]" aria-hidden="true" />
        <TitleBarButton
          label="最小化"
          onMouseDown={(event) => event.stopPropagation()}
          onClick={() => void minimizeMainWindow()}
        >
          <Minus className="size-[15px]" strokeWidth={1.75} />
        </TitleBarButton>
        <TitleBarButton
          label={maximized ? "还原窗口" : "最大化"}
          active={maximized}
          onMouseDown={(event) => event.stopPropagation()}
          onClick={() => void toggleMaximize()}
        >
          {maximized ? (
            <Minimize2 className="size-[14px]" strokeWidth={1.75} />
          ) : (
            <Maximize2 className="size-[13.5px]" strokeWidth={1.75} />
          )}
        </TitleBarButton>
        <TitleBarButton
          label="隐藏窗口"
          variant="danger"
          onMouseDown={(event) => event.stopPropagation()}
          onClick={() => void hideMainWindow()}
        >
          <X className="size-[15px]" strokeWidth={1.75} />
        </TitleBarButton>
      </div>
    </header>
  );
}

function TitleBarButton({
  label,
  children,
  active = false,
  variant = "ghost",
  onPointerEnter,
  onFocus,
  onMouseDown,
  onClick,
}: {
  label: string;
  children: ReactNode;
  active?: boolean;
  variant?: "ghost" | "danger";
  onPointerEnter?: () => void;
  onFocus?: () => void;
  onMouseDown?: (event: React.MouseEvent<HTMLButtonElement>) => void;
  onClick?: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onPointerEnter={onPointerEnter}
      onFocus={onFocus}
      onMouseDown={onMouseDown}
      onClick={onClick}
      className={clsx(
        "cliply-titlebar-button cliply-interactive grid h-10 w-10 place-items-center text-[color:var(--cliply-muted)]",
        "hover:bg-[color:var(--cliply-muted-bg)] hover:text-[color:var(--cliply-text)]",
        "focus-visible:outline focus-visible:outline-1 focus-visible:-outline-offset-1 focus-visible:outline-[color:var(--cliply-accent)]",
        active && "text-[color:var(--cliply-accent-on-soft)]",
        variant === "danger" && "hover:bg-[color:var(--cliply-danger)] hover:text-white",
      )}
    >
      {children}
    </button>
  );
}

function MenuButton({
  children,
  onClick,
}: {
  children: ReactNode;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="flex h-[30px] w-full items-center rounded-[5px] px-2.5 text-left text-[12.5px] font-medium text-[color:var(--cliply-body-text)] transition-colors hover:bg-[color:var(--cliply-muted-bg)] hover:text-[color:var(--cliply-text)]"
    >
      {children}
    </button>
  );
}
