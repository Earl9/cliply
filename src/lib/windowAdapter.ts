import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke, isTauri } from "@tauri-apps/api/core";

export async function hideMainWindow() {
  if (!isTauri()) {
    console.info("[cliply:mock-window] hide main window");
    return;
  }

  await invoke("hide_main_window");
}

export async function toggleAlwaysOnTop(nextValue: boolean) {
  if (!isTauri()) {
    console.info("[cliply:mock-window] always on top", nextValue);
    return;
  }

  await invoke("toggle_main_window_pin", { pinned: nextValue });
}

export async function isMainWindowMaximized() {
  if (!isTauri()) {
    return false;
  }

  return await getCurrentWindow().isMaximized();
}

export async function toggleMainWindowMaximize() {
  if (!isTauri()) {
    console.info("[cliply:mock-window] toggle maximize");
    return false;
  }

  const currentWindow = getCurrentWindow();
  await currentWindow.toggleMaximize();
  return await currentWindow.isMaximized();
}

export async function minimizeMainWindow() {
  if (!isTauri()) {
    console.info("[cliply:mock-window] minimize main window");
    return;
  }

  await invoke("minimize_main_window");
}

export async function showMainWindow() {
  if (!isTauri()) {
    console.info("[cliply:mock-window] show main window");
    return;
  }

  await invoke("show_main_window");
}

export async function hideCurrentWindowFallback() {
  if (!isTauri()) {
    return;
  }

  await getCurrentWindow().hide();
}

export type WindowPresentation = "quick" | "manager";

export async function getWindowPresentation(): Promise<WindowPresentation> {
  if (!isTauri()) return "quick";
  return invoke<WindowPresentation>("get_window_presentation");
}

export async function showQuickPanel() {
  if (!isTauri()) return;
  await invoke("show_quick_panel");
}

export async function startMainWindowDragging() {
  if (!isTauri()) return;
  await getCurrentWindow().startDragging();
}

export async function startMainWindowResizing() {
  if (!isTauri()) return;
  await getCurrentWindow().startResizeDragging("SouthEast");
}
