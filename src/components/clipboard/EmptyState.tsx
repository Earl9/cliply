import { Clipboard } from "lucide-react";

type EmptyStateProps = {
  title?: string;
  description?: string;
  onResetFilters?: () => void;
};

export function EmptyState({
  title = "暂无剪贴板记录",
  description = "复制文本、链接或图片后，记录将显示在此处。",
  onResetFilters,
}: EmptyStateProps) {
  return (
    <div className="grid h-full min-h-48 place-items-center p-6 text-center">
      <div>
        <Clipboard className="mx-auto mb-2.5 size-5 text-[color:var(--cliply-muted)]" strokeWidth={1.6} />
        <p className="text-[13.5px] font-medium text-[color:var(--cliply-text)]">{title}</p>
        {description ? (
          <p className="mx-auto mt-1 max-w-64 text-[12.5px] leading-5 text-[color:var(--cliply-muted)]">
            {description}
          </p>
        ) : null}
        {onResetFilters ? (
          <button
            type="button"
            onClick={onResetFilters}
            className="cliply-btn-outline cliply-interactive mt-3 h-7 rounded-[6px] px-2.5 text-[12px] font-medium focus-visible:outline focus-visible:outline-1 focus-visible:outline-[color:var(--cliply-accent)]"
          >
            显示全部记录
          </button>
        ) : null}
      </div>
    </div>
  );
}
