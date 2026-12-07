import { useLayoutEffect, useRef, type ReactNode, type RefObject } from "react";

type ModalOverlayProps = {
  role?: "dialog" | "alertdialog";
  labelledBy: string;
  describedBy?: string;
  initialFocus?: RefObject<HTMLButtonElement | null>;
  onClose: () => void;
  children: ReactNode;
};

export function ModalOverlay({
  role = "dialog", labelledBy, describedBy, initialFocus, onClose, children,
}: ModalOverlayProps) {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    initialFocus?.current?.focus({ preventScroll: true });
    return () => dialog.close();
  }, [initialFocus]);

  return (
    <dialog
      ref={ref}
      role={role}
      aria-modal="true"
      aria-labelledby={labelledBy}
      aria-describedby={describedBy}
      onCancel={(event) => { event.preventDefault(); onClose(); }}
      onKeyDown={(event) => {
        if (event.key === "Tab" && !event.defaultPrevented && event.target instanceof Element && event.target.closest("dialog") === event.currentTarget) {
          const controls = Array.from(event.currentTarget.querySelectorAll<HTMLElement>(
            "button, input, select, textarea, a[href], [tabindex]",
          )).filter((element) => element.tabIndex >= 0 && !element.matches(":disabled") && element.getClientRects().length > 0);
          const first = controls[0];
          const last = controls.at(-1);
          const boundary = event.shiftKey ? first : last;
          if (boundary && boundary === document.activeElement) {
            event.preventDefault();
            (event.shiftKey ? last : first)?.focus();
          }
          return;
        }
        if (event.key !== "Escape") return;
        event.stopPropagation();
        if (event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229 || event.defaultPrevented) return;
        event.preventDefault();
        onClose();
      }}
      className="cliply-overlay fixed inset-0 m-0 h-full max-h-full w-full max-w-full place-items-center overflow-y-auto border-0 bg-transparent px-6 py-4 text-inherit backdrop:bg-black/42 open:grid"
    >
      {children}
    </dialog>
  );
}
