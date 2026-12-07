import {
  NumberRow,
  SettingSection,
  ToggleRow
} from "@/components/settings/settingsControls";
import {
  clampNumber,
  type UpdateSettingsDraft
} from "@/components/settings/settingsDialogUtils";
import type { CliplySettings, ImageSyncMode } from "@/stores/settingsStore";
import { clsx } from "clsx";
import { Check, Shield } from "lucide-react";

const IMAGE_SYNC_MODE_OPTIONS: Array<{
  value: ImageSyncMode;
  label: string;
  description: string;
}> = [
    {
      value: "metadata-only",
      label: "不同步图片",
      description: "同步图片记录和删除状态，不同步图片文件。",
    },
    {
      value: "compressed",
      label: "同步压缩图",
      description: "同步经压缩的 JPEG 预览图，并默认移除元数据。",
    },
    {
      value: "original",
      label: "同步原图",
      description: "同步原始图片文件。占用空间较大，可能包含图片元数据。",
    },
    {
      value: "original-with-preview",
      label: "原图 + 预览",
      description: "同时同步原始图片和压缩预览图。占用空间和传输量最大。",
    },
  ];

export function ImageSyncSettingsSection({
  draft,
  updateDraft,
}: {
  draft: CliplySettings;
  updateDraft: UpdateSettingsDraft;
}) {
  const imageSync = draft.imageSync;
  const updateImageSync = (patch: Partial<CliplySettings["imageSync"]>) => {
    updateDraft("imageSync", { ...imageSync, ...patch });
  };
  const selectedMode =
    IMAGE_SYNC_MODE_OPTIONS.find((option) => option.value === imageSync.mode) ??
    IMAGE_SYNC_MODE_OPTIONS[0];
  // 说明必须与实际行为一致：只有 metadata-only 不上传图片文件，
  // 其余模式都会把图片文件写入远程（见 blob_service::prepare_image_sync_blobs）。
  const imageUploadNote =
    imageSync.mode === "metadata-only"
      ? "当前只同步图片记录和元数据，不会上传图片文件。"
      : imageSync.mode === "compressed"
        ? "当前会将压缩后的预览图上传到远程存储。"
        : imageSync.mode === "original"
          ? "当前会将原图上传到远程存储。"
          : "当前会将原图和压缩预览图都上传到远程存储。";

  return (
    <SettingSection icon={Shield} title="图片同步">
      <div className="grid grid-cols-2 gap-2">
        {IMAGE_SYNC_MODE_OPTIONS.map((option) => {
          const selected = option.value === imageSync.mode;
          return (
            <button
              key={option.value}
              type="button"
              onClick={() => updateImageSync({ mode: option.value })}
              className={clsx(
                "cliply-interactive min-h-[72px] rounded-[6px] border px-3 py-2 text-left transition-[border-color,background-color]",
                selected
                  ? "border-[color:var(--cliply-accent)] bg-[color:var(--cliply-accent-50)]"
                  : "border-[color:var(--cliply-border)] bg-[color:var(--cliply-surface)] hover:border-[color:var(--cliply-border-strong)] hover:bg-[color:var(--cliply-muted-bg)]",
              )}
            >
              <div className="flex items-center justify-between gap-2">
                <span className="text-[13px] font-medium text-[color:var(--cliply-text)]">
                  {option.label}
                </span>
                {selected ? <Check className="size-3.5 text-[color:var(--cliply-accent)]" strokeWidth={2} /> : null}
              </div>
              <p className="mt-1 text-[12px] leading-5 text-[color:var(--cliply-muted)]">
                {option.description}
              </p>
            </button>
          );
        })}
      </div>

      <div className="grid gap-1 rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-muted-bg)] px-3 py-2 text-[12px] leading-5 text-[color:var(--cliply-muted)]">
        <span>
          当前模式：
          <span className="font-medium text-[color:var(--cliply-text)]">{selectedMode.label}</span>
        </span>
        <span>{imageUploadNote}</span>
      </div>

      <div className="grid grid-cols-2 gap-3">
        <NumberRow
          label="最大边长"
          value={imageSync.maxDimension}
          min={256}
          max={8192}
          onChange={(value) => updateImageSync({ maxDimension: clampNumber(value, 256, 8192) })}
        />
        <NumberRow
          label="图片质量"
          value={imageSync.quality}
          min={40}
          max={95}
          onChange={(value) => updateImageSync({ quality: clampNumber(value, 40, 95) })}
        />
        <NumberRow
          label="单张图片大小上限（MB）"
          value={imageSync.maxImageSizeMB}
          min={1}
          max={512}
          onChange={(value) => updateImageSync({ maxImageSizeMB: clampNumber(value, 1, 512) })}
        />
        <div className="flex items-end">
          <ToggleRow
            label="移除图片元数据"
            checked={imageSync.stripMetadata}
            onChange={(value) => updateImageSync({ stripMetadata: value })}
          />
        </div>
      </div>

      <div className="rounded-[6px] border border-[color:var(--cliply-border-soft)] bg-[color:var(--cliply-surface)] px-3 py-2 text-[12px] leading-5 text-[color:var(--cliply-muted)]">
        压缩图将按最大边长缩放，并使用所选 JPEG 质量参数；原图模式受单张图片大小上限限制。
        启用“移除图片元数据”后，原图同步文件将重新编码为 PNG。
      </div>
    </SettingSection>
  );
}
