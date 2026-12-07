import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AlertCircle, CheckCircle2, Info, X } from "lucide-react";
import { clsx } from "clsx";

export type ToastTone = "success" | "warning" | "error";

export type ToastMessage = {
  id?: string;
  title: string;
  description?: string;
  tone?: ToastTone;
  at?: number;
  durationMs?: number;
};

type ToastPresenterProps = {
  toast: ToastMessage | null;
  contextual?: boolean;
  onClose?: () => void;
};

const TOAST_EXIT_MS = 200;

export function GlobalToast({ toast, onClose }: ToastPresenterProps) {
  return (
    <div className="pointer-events-none absolute bottom-[66px] right-5 z-40 flex w-[320px] max-w-[calc(100%-40px)] justify-end">
      <ToastPresenter toast={toast} onClose={onClose} />
    </div>
  );
}

export function ContextualToast({ toast, onClose }: ToastPresenterProps) {
  return <ToastPresenter toast={toast} contextual onClose={onClose} />;
}

function ToastPresenter({ toast, contextual = false, onClose }: ToastPresenterProps) {
  const [renderedToast, setRenderedToast] = useState<ToastMessage | null>(toast);
  const [phase, setPhase] = useState<"open" | "closing">("open");
  const onCloseRef = useRef(onClose);
  const closeTimerRef = useRef<number | null>(null);

  // 同内容的新对象不重启计时器；正文、语气或时长变化则立即更新提示。
  const { id, title, description, tone, at, durationMs } = toast ?? {};
  const stableToast = useMemo<ToastMessage | null>(() =>
    title === undefined ? null : { id, title, description, tone, at, durationMs },
  [id, title, description, tone, at, durationMs]);

  const dismissToast = useCallback(() => {
    if (closeTimerRef.current !== null) return;
    setPhase("closing");
    closeTimerRef.current = window.setTimeout(() => {
      closeTimerRef.current = null;
      setRenderedToast(null);
      onCloseRef.current?.();
    }, TOAST_EXIT_MS);
  }, []);

  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }

    if (!stableToast) {
      setRenderedToast(null);
      setPhase("open");
      return;
    }

    setRenderedToast(stableToast);
    setPhase("open");

    const durationMs =
      stableToast.durationMs ?? (stableToast.tone === "error" ? 5600 : 2400);
    const timeout = window.setTimeout(() => {
      dismissToast();
    }, durationMs);

    return () => {
      window.clearTimeout(timeout);
      if (closeTimerRef.current !== null) {
        window.clearTimeout(closeTimerRef.current);
        closeTimerRef.current = null;
      }
    };
  }, [stableToast, dismissToast]);

  if (!renderedToast) {
    return null;
  }

  return (
    <ToastCard
      toast={renderedToast}
      phase={phase}
      contextual={contextual}
      onClose={renderedToast.tone === "error" ? dismissToast : undefined}
    />
  );
}

function ToastCard({
  toast,
  phase,
  contextual,
  onClose,
}: {
  toast: ToastMessage;
  phase: "open" | "closing";
  contextual: boolean;
  onClose?: () => void;
}) {
  const tone = toast.tone ?? "success";
  const Icon =
    tone === "error" ? AlertCircle : tone === "warning" ? Info : CheckCircle2;

  return (
    <div
      className={clsx(
        "cliply-toast pointer-events-auto grid min-w-[250px] max-w-[320px] grid-cols-[auto_minmax(0,1fr)_auto] gap-2.5 px-3 py-2.5 text-left",
        contextual ? "w-[290px]" : "w-full",
      )}
      data-phase={phase}
      data-tone={tone}
      role={tone === "error" ? "alert" : "status"}
    >
      <span
        className={clsx(
          "mt-0.5 grid size-4 place-items-center",
          tone === "success" && "text-[color:var(--cliply-success)]",
          tone === "warning" && "text-[color:var(--cliply-warning)]",
          tone === "error" && "text-[color:var(--cliply-danger)]",
        )}
      >
        <Icon className="size-4" strokeWidth={1.75} />
      </span>
      <span className="min-w-0">
        <span className="block truncate text-[12.5px] font-medium text-[color:var(--cliply-text)]">
          {toast.title}
        </span>
        {toast.description ? (
          <span className="mt-0.5 block max-h-10 overflow-hidden break-words text-[11.5px] leading-4 text-[color:var(--cliply-muted)]">
            {toast.description}
          </span>
        ) : null}
      </span>
      {onClose ? (
        <button
          type="button"
          aria-label="关闭提示"
          onClick={onClose}
          className="-mr-1 -mt-0.5 grid size-6 place-items-center rounded-[4px] text-[color:var(--cliply-muted)] hover:bg-[color:var(--cliply-muted-bg)] hover:text-[color:var(--cliply-text)]"
        >
          <X className="size-3.5" />
        </button>
      ) : (
        <span className="size-5" aria-hidden="true" />
      )}
    </div>
  );
}
