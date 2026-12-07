import { AlertTriangle, ShieldAlert } from "lucide-react";

type PrivacyBannerProps = {
  monitoringPaused: boolean;
  errorMessage: string | null;
  onResumeMonitoring: () => void;
};

export function PrivacyBanner({
  monitoringPaused,
  errorMessage,
  onResumeMonitoring,
}: PrivacyBannerProps) {
  if (!monitoringPaused && !errorMessage) {
    return null;
  }

  const tone = errorMessage ? "error" : "warning";

  return (
    <div
      className={
        tone === "error"
          ? "cliply-notice flex min-h-8 items-center justify-between gap-3 border-b border-[color:var(--cliply-danger)]/20 bg-[color:var(--cliply-danger-soft)] px-3 py-1.5 text-[12px] text-[color:var(--cliply-danger)]"
          : "cliply-notice flex min-h-8 items-center justify-between gap-3 border-b border-[color:var(--cliply-warning)]/20 bg-[color:var(--cliply-warning-soft)] px-3 py-1.5 text-[12px] text-[color:var(--cliply-warning)]"
      }
    >
      <div className="flex min-w-0 items-center gap-2">
        {tone === "error" ? (
          <AlertTriangle className="size-3.5 shrink-0" />
        ) : (
          <ShieldAlert className="size-3.5 shrink-0" />
        )}
        <span className="truncate font-medium">
          {errorMessage ?? "监听已暂停，暂停期间不会记录新的剪贴板内容。"}
        </span>
      </div>
      {monitoringPaused ? (
        <button
          type="button"
          onClick={onResumeMonitoring}
          className="cliply-btn-outline cliply-interactive h-6 shrink-0 rounded-[5px] px-2 text-[11px] font-medium text-[color:var(--cliply-text)] focus-visible:outline focus-visible:outline-1 focus-visible:outline-[color:var(--cliply-warning)]"
        >
          恢复监听
        </button>
      ) : null}
    </div>
  );
}
