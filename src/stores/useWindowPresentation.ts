import { useCallback, useEffect, useRef, useState } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readMockSettings } from "@/lib/settingsRepository";
import { getWindowPresentation, showMainWindow, showQuickPanel, type WindowPresentation } from "@/lib/windowAdapter";

export function useWindowPresentation(initial?: WindowPresentation) {
  const [presentation, setPresentation] = useState<WindowPresentation>(() =>
    initial ?? (isTauri() ? "quick" : readMockSettings().defaultWindowPresentation),
  );
  const [error, setError] = useState<string | null>(null);
  const generation = useRef(0);

  useEffect(() => {
    if (!isTauri() || initial) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    void listen<WindowPresentation>("cliply-window-presentation", ({ payload }) => {
      if (cancelled || (payload !== "quick" && payload !== "manager")) return;
      generation.current += 1;
      setPresentation(payload);
      setError(null);
    }).then(async (dispose) => {
      if (cancelled) { dispose(); return; }
      unlisten = dispose;
      const current = generation.current;
      const mode = await getWindowPresentation();
      if (!cancelled && current === generation.current) setPresentation(mode);
    }).catch(() => { if (!cancelled) setError("无法同步窗口模式，请重新打开面板"); });
    return () => { cancelled = true; unlisten?.(); };
  }, [initial]);

  const requestPresentation = useCallback(async (mode: WindowPresentation) => {
    const current = ++generation.current;
    try {
      await (mode === "quick" ? showQuickPanel() : showMainWindow());
      // Native events may have already changed the mode; never overwrite a newer request.
      if (generation.current === current) setPresentation(mode);
      setError(null);
      return true;
    } catch {
      setError("无法切换窗口，请重试");
      return false;
    }
  }, []);

  return { presentation, requestPresentation, presentationError: error };
}
