import { HardDrive, History } from "lucide-react";
import type { CliplySettings } from "@/stores/settingsStore";
import type { UpdateSettingsDraft } from "@/components/settings/settingsDialogUtils";
import { NumberRow, SettingSection, ToggleRow } from "@/components/settings/settingsControls";

export function HistorySettingsTab({
  draft,
  updateDraft,
  onClearHistory,
}: {
  draft: CliplySettings;
  updateDraft: UpdateSettingsDraft;
  onClearHistory: () => void;
}) {
  return (
    <div className="grid gap-4">
      <SettingSection icon={History} title="保存内容">
        <ToggleRow
          label="保存图片"
          checked={draft.saveImages}
          onChange={(value) => updateDraft("saveImages", value)}
        />
        <ToggleRow
          label="图片附带文件路径（供终端和 CLI 粘贴）"
          checked={draft.imagePasteFileFallback}
          onChange={(value) => updateDraft("imagePasteFileFallback", value)}
        />
        <ToggleRow
          label="保存 HTML 富文本"
          checked={draft.saveHtml}
          onChange={(value) => updateDraft("saveHtml", value)}
        />
        <ToggleRow
          label="忽略重复内容"
          checked={draft.ignoreDuplicate}
          onChange={(value) => updateDraft("ignoreDuplicate", value)}
        />
      </SettingSection>
      <SettingSection icon={HardDrive} title="存储与清理">
        <NumberRow
          label="最大历史条数"
          value={draft.maxHistoryItems}
          min={50}
          max={10000}
          onChange={(value) => updateDraft("maxHistoryItems", value)}
        />
        <NumberRow
          label="自动清理天数"
          value={draft.autoDeleteDays}
          min={1}
          max={365}
          onChange={(value) => updateDraft("autoDeleteDays", value)}
        />
        <button
          type="button"
          onClick={onClearHistory}
          className="cliply-interactive flex h-9 items-center rounded-[6px] border border-[color:var(--cliply-border)] bg-[color:var(--cliply-danger-soft)] px-3 text-left text-[13px] font-medium text-[color:var(--cliply-danger)] transition-colors hover:border-[color:var(--cliply-danger)]"
        >
          清空未固定记录
        </button>
      </SettingSection>
    </div>
  );
}
