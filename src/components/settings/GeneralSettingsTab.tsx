import { Settings2 } from "lucide-react";
import type { CliplySettings } from "@/stores/settingsStore";
import type { UpdateSettingsDraft } from "@/components/settings/settingsDialogUtils";
import { SettingSection, ToggleRow } from "@/components/settings/settingsControls";

export function GeneralSettingsTab({
  draft,
  updateDraft,
}: {
  draft: CliplySettings;
  updateDraft: UpdateSettingsDraft;
}) {
  return (
    <SettingSection icon={Settings2} title="通用行为">
      <ToggleRow
        label="暂停监听"
        checked={draft.pauseMonitoring}
        onChange={(value) => updateDraft("pauseMonitoring", value)}
      />
      <ToggleRow
        label="开机自启"
        checked={draft.launchAtStartup}
        onChange={(value) => updateDraft("launchAtStartup", value)}
      />
      <ToggleRow
        label="启动时最小化到托盘"
        checked={draft.startMinimized}
        onChange={(value) => updateDraft("startMinimized", value)}
      />
      <ToggleRow
        label="默认唤起历史管理大窗"
        checked={draft.defaultWindowPresentation === "manager"}
        onChange={(enabled) => updateDraft("defaultWindowPresentation", enabled ? "manager" : "quick")}
      />
      <ToggleRow
        label="打开窗口后自动聚焦搜索框"
        checked={draft.focusSearchOnOpen}
        onChange={(value) => updateDraft("focusSearchOnOpen", value)}
      />
      <ToggleRow
        label="粘贴后自动关闭窗口"
        checked={draft.closeAfterPaste}
        onChange={(value) => updateDraft("closeAfterPaste", value)}
      />
    </SettingSection>
  );
}
