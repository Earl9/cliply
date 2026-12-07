import { AlertTriangle, X } from "lucide-react";
import { useRef } from "react";
import { IconButton } from "@/components/common/IconButton";
import { ModalOverlay } from "@/components/common/ModalOverlay";

type ConfirmDialogProps = {
  open: boolean;
  title: string;
  description: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
  onConfirm: () => void;
  onClose: () => void;
};

export function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel = "确认",
  cancelLabel = "取消",
  danger,
  onConfirm,
  onClose,
}: ConfirmDialogProps) {
  const cancelRef = useRef<HTMLButtonElement>(null);
  if (!open) {
    return null;
  }

  return (
    <ModalOverlay role="alertdialog" labelledBy="cliply-confirm-title" describedBy="cliply-confirm-description" initialFocus={cancelRef} onClose={onClose}>
      <section
        className="cliply-dialog w-full max-w-[400px] rounded-[10px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel-strong)] p-4 shadow-[var(--cliply-shadow-dialog)]"
      >
        <div className="flex items-start justify-between gap-3">
          <div className="flex min-w-0 items-start gap-2.5">
            <AlertTriangle className="mt-0.5 size-4 shrink-0 text-[color:var(--cliply-warning)]" strokeWidth={1.75} />
            <div className="min-w-0">
              <h2
                id="cliply-confirm-title"
                className="cliply-title text-[14px] font-semibold text-[color:var(--cliply-text)]"
              >
                {title}
              </h2>
              <p id="cliply-confirm-description" className="mt-1 text-[12.5px] leading-5 text-[color:var(--cliply-muted)]">
                {description}
              </p>
            </div>
          </div>
          <IconButton label="关闭" className="size-7" onClick={onClose}>
            <X className="size-3.5" />
          </IconButton>
        </div>
        <div className="mt-4 flex justify-end gap-2">
          <button
            ref={cancelRef}
            type="button"
            onClick={onClose}
            className="cliply-btn-outline cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium"
          >
            {cancelLabel}
          </button>
          <button
            type="button"
            onClick={onConfirm}
            data-danger-solid={danger ? "true" : undefined}
            className={
              danger
                ? "cliply-interactive h-8 rounded-[6px] border border-[color:var(--cliply-danger-solid)] bg-[color:var(--cliply-danger-solid)] px-3 text-[12.5px] font-medium text-white shadow-[inset_0_1px_0_rgb(255_255_255/0.16)] hover:bg-[color:color-mix(in_srgb,var(--cliply-danger-solid)_88%,#000)]"
                : "cliply-btn-primary cliply-interactive h-8 rounded-[6px] px-3 text-[12.5px] font-medium"
            }
          >
            {confirmLabel}
          </button>
        </div>
      </section>
    </ModalOverlay>
  );
}
