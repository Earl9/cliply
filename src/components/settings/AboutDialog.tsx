import { ExternalLink, X } from "lucide-react";
import { useEffect, useState } from "react";
import cliplyLogo from "@/assets/cliply-logo.png";
import { IconButton } from "@/components/common/IconButton";
import { ModalOverlay } from "@/components/common/ModalOverlay";
import { getCliplyDebugInfo, type CliplyDebugInfo } from "@/lib/debugInfo";
import { CLIPLY_GITHUB_PAGE_URL, openCliplyGitHubPage } from "@/lib/updateService";

type AboutDialogProps = {
  open: boolean;
  onClose: () => void;
};

export function AboutDialog({ open, onClose }: AboutDialogProps) {
  const [debugInfo, setDebugInfo] = useState<CliplyDebugInfo | null>(null);

  useEffect(() => {
    if (!open) {
      return;
    }

    let cancelled = false;
    void getCliplyDebugInfo()
      .then((info) => {
        if (!cancelled) {
          setDebugInfo(info);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setDebugInfo(null);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [open]);

  if (!open) {
    return null;
  }

  return (
    <ModalOverlay labelledBy="cliply-about-title" onClose={onClose}>
      <div className="absolute inset-0" aria-hidden="true" data-tauri-drag-region />
      <section
        className="cliply-dialog relative z-10 w-full max-w-[420px] rounded-[10px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-panel-strong)] p-5 shadow-[var(--cliply-shadow-dialog)]"
      >
        <div className="flex justify-end">
          <IconButton label="关闭关于窗口" onClick={onClose}>
            <X className="size-4" />
          </IconButton>
        </div>
        <div className="grid justify-items-center text-center">
          <img
            src={cliplyLogo}
            alt="Cliply"
            className="mb-3 size-12 object-contain"
            draggable={false}
          />
          <h2
            id="cliply-about-title"
            className="cliply-title text-[17px] font-semibold text-[color:var(--cliply-text)]"
          >
            Cliply
          </h2>
          <p className="mt-1 max-w-[300px] text-[12.5px] leading-5 text-[color:var(--cliply-muted)]">
            轻量级本地剪贴板历史管理工具。数据默认加密或明文保存于本机。
          </p>
          <div className="mt-2.5 text-[11px] tabular-nums text-[color:var(--cliply-muted)]">
            Tauri v2 · SQLite · 本地存储
          </div>
          <button
            type="button"
            onClick={() => void openCliplyGitHubPage()}
            className="cliply-btn-outline cliply-interactive mt-3.5 inline-flex max-w-full items-center gap-1.5 rounded-[6px] px-2.5 py-1.5 text-[11.5px] font-medium"
          >
            <ExternalLink className="size-3.5 shrink-0 text-[color:var(--cliply-muted)]" />
            <span className="cliply-code-font min-w-0 truncate">{CLIPLY_GITHUB_PAGE_URL}</span>
          </button>
          <div className="mt-4 w-full overflow-hidden rounded-[8px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-surface-subtle)] text-left">
            <div className="border-b border-[color:var(--cliply-border-soft)] px-3 py-2 text-[11.5px] font-medium text-[color:var(--cliply-text-secondary)]">
              诊断信息
            </div>
            <dl className="divide-y divide-[color:var(--cliply-border-soft)] text-[11.5px] leading-5">
              <div className="px-3 py-2">
                <dt className="text-[10.5px] text-[color:var(--cliply-muted)]">版本</dt>
                <dd className="cliply-code-font cursor-text select-text break-all text-[color:var(--cliply-text)]">
                  {debugInfo?.appVersion ?? "正在读取…"}
                </dd>
              </div>
              <div className="px-3 py-2">
                <dt className="text-[10.5px] text-[color:var(--cliply-muted)]">日志文件</dt>
                <dd className="cliply-code-font cursor-text select-text break-all text-[color:var(--cliply-text)]">
                  {debugInfo?.logPath ?? "正在读取…"}
                </dd>
              </div>
              <div className="px-3 py-2">
                <dt className="text-[10.5px] text-[color:var(--cliply-muted)]">数据库文件</dt>
                <dd className="cliply-code-font cursor-text select-text break-all text-[color:var(--cliply-text)]">
                  {debugInfo?.databasePath ?? "正在读取…"}
                </dd>
              </div>
              <div className="px-3 py-2">
                <dt className="text-[10.5px] text-[color:var(--cliply-muted)]">历史记录数量</dt>
                <dd className="tabular-nums text-[color:var(--cliply-text)]">
                  {debugInfo?.historyCount ?? "正在读取…"}
                </dd>
              </div>
            </dl>
          </div>
        </div>
      </section>
    </ModalOverlay>
  );
}
