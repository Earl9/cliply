import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { version as packageVersion } from "../../package.json";

export const CLIPLY_GITHUB_PAGE_URL = "https://github.com/Earl9/cliply";
export const CLIPLY_RELEASE_PAGE_URL = `${CLIPLY_GITHUB_PAGE_URL}/releases/latest`;
const CLIPLY_UPDATE_MANIFEST_URL =
  "https://github.com/Earl9/cliply/releases/latest/download/latest.json";

export type CliplyUpdateInfo = {
  currentVersion: string;
  version: string;
  date?: string;
  body?: string;
  installer: {
    name: string;
    url: string;
    sha256: string;
    signature: string;
  };
};

type ModernInstallerManifest = {
  version?: string;
  notes?: string;
  pub_date?: string;
  published_at?: string;
  name?: string;
  url?: string;
  sha256?: string;
  signature?: string;
};

type CliplyUpdateManifest = {
  version?: string;
  notes?: string;
  pub_date?: string;
  published_at?: string;
  modernInstaller?: ModernInstallerManifest;
  modern_installer?: ModernInstallerManifest;
  installer?: ModernInstallerManifest;
};

type DownloadProgressEvent = {
  downloadedBytes: number;
  totalBytes?: number | null;
};

type ModernInstallerDownloadResult = {
  path: string;
  sha256: string;
  sizeBytes: number;
};

type PendingUpdate = { info: CliplyUpdateInfo; installerPath: string | null };

let pendingUpdate: PendingUpdate | null = null;
let checkingUpdate: Promise<CliplyUpdateInfo | null> | null = null;

export function checkCliplyUpdate(): Promise<CliplyUpdateInfo | null> {
  checkingUpdate ??= refreshPendingUpdate()
    .catch((error: unknown) => {
      pendingUpdate = null;
      throw error;
    })
    .finally(() => { checkingUpdate = null; });
  return checkingUpdate;
}

async function refreshPendingUpdate(): Promise<CliplyUpdateInfo | null> {
  const currentVersion = await getCurrentVersion();
  const manifest = await fetchUpdateManifest();
  const installer = getModernInstallerManifest(manifest);
  const latestVersion = normalizeVersion(installer?.version ?? manifest.version);
  if (!latestVersion) {
    throw new Error("更新清单中缺少版本号。");
  }

  if (compareSemver(currentVersion, latestVersion) >= 0) {
    pendingUpdate = null;
    return null;
  }

  const info: CliplyUpdateInfo = {
    currentVersion,
    version: latestVersion,
    date: installer?.published_at ?? installer?.pub_date ?? manifest.published_at ?? manifest.pub_date,
    body: installer?.notes ?? manifest.notes,
    installer: normalizeModernInstaller(manifest),
  };
  if (pendingUpdate && sameInstaller(pendingUpdate.info, info)) {
    pendingUpdate.info = info;
  } else {
    pendingUpdate = { info, installerPath: null };
  }
  return info;
}

function sameInstaller(left: CliplyUpdateInfo, right: CliplyUpdateInfo) {
  return left.currentVersion === right.currentVersion && left.version === right.version
    && left.installer.name === right.installer.name && left.installer.url === right.installer.url
    && left.installer.sha256 === right.installer.sha256 && left.installer.signature === right.installer.signature;
}

function requireCurrentUpdate(selected?: CliplyUpdateInfo): PendingUpdate {
  if (!pendingUpdate) {
    throw new Error("未获取到更新信息。请先检查更新。");
  }
  if (selected && !sameInstaller(selected, pendingUpdate.info)) {
    throw new Error("更新包已变更，请重新检查更新。");
  }
  return pendingUpdate;
}

export async function downloadCliplyUpdate(
  onProgress?: (progress: number | null) => void,
  selected?: CliplyUpdateInfo,
): Promise<void> {
  if (checkingUpdate || !pendingUpdate) {
    if (!(await checkCliplyUpdate())) {
      throw new Error("当前版本已是最新版本。");
    }
  }
  const pending = requireCurrentUpdate(selected);
  const update = pending.info;

  if (!isTauri()) {
    for (const progress of [0.18, 0.42, 0.74, 1]) {
      onProgress?.(progress);
      await new Promise((resolve) => window.setTimeout(resolve, 120));
    }
    pending.installerPath = "browser-mock-modern-installer.exe";
    return;
  }

  const unlisten = await listen<DownloadProgressEvent>(
    "modern-update-download-progress",
    (event) => {
      const total = event.payload.totalBytes ?? null;
      if (!total) {
        onProgress?.(null);
        return;
      }
      onProgress?.(Math.min(event.payload.downloadedBytes / total, 1));
    },
  );

  try {
    const result = await invoke<ModernInstallerDownloadResult>("download_modern_update_installer", {
      request: {
        url: update.installer.url,
        sha256: update.installer.sha256,
        signature: update.installer.signature,
        fileName: update.installer.name,
      },
    });
    pending.installerPath = result.path;
    onProgress?.(1);
  } catch (error) {
    pending.installerPath = null;
    throw new Error(errorMessage(error, "更新包校验失败"), { cause: error });
  } finally {
    unlisten();
  }
}

export async function launchModernUpdateInstaller(selected?: CliplyUpdateInfo): Promise<void> {
  if (checkingUpdate) await checkingUpdate;
  const pending = requireCurrentUpdate(selected);
  if (!pending.installerPath) {
    throw new Error("更新包尚未下载。");
  }

  if (!isTauri()) {
    await new Promise((resolve) => window.setTimeout(resolve, 240));
    return;
  }

  try {
    const installDir = await invoke<string>("get_current_install_dir");
    if (checkingUpdate) await checkingUpdate;
    if (requireCurrentUpdate(pending.info) !== pending || !pending.installerPath) {
      throw new Error("更新包已变更，请重新检查更新。");
    }
    await invoke<void>("launch_modern_update_installer", {
      request: {
        installerPath: pending.installerPath,
        installDir,
        sourceVersion: pending.info.currentVersion,
        targetVersion: pending.info.version,
      },
    });
  } catch (error) {
    await logUpdateInstallFailed(pending.info.version).catch(() => {
      console.warn("未能写入更新安装失败日志");
    });
    throw error;
  }
}

export async function openCliplyReleasePage(): Promise<void> {
  if (!isTauri()) {
    window.open(CLIPLY_RELEASE_PAGE_URL, "_blank", "noopener,noreferrer");
    return;
  }

  await invoke<void>("open_cliply_release_page");
}

export async function openCliplyGitHubPage(): Promise<void> {
  if (!isTauri()) {
    window.open(CLIPLY_GITHUB_PAGE_URL, "_blank", "noopener,noreferrer");
    return;
  }

  await invoke<void>("open_cliply_github_page");
}

async function fetchUpdateManifest(): Promise<CliplyUpdateManifest> {
  if (isTauri()) {
    try {
      return await invoke<CliplyUpdateManifest>("fetch_cliply_update_manifest");
    } catch (error) {
      throw new Error(errorMessage(error, "无法检查更新。请检查网络连接后重试。"), { cause: error });
    }
  }

  const response = await fetch(CLIPLY_UPDATE_MANIFEST_URL, { cache: "no-store" });
  if (!response.ok) {
    throw new Error("无法获取更新清单。请检查网络连接后重试。");
  }
  return (await response.json()) as CliplyUpdateManifest;
}

async function getCurrentVersion(): Promise<string> {
  if (!isTauri()) {
    return packageVersion;
  }
  return getVersion();
}

function normalizeModernInstaller(manifest: CliplyUpdateManifest): CliplyUpdateInfo["installer"] {
  const installer = getModernInstallerManifest(manifest);
  if (!installer?.url || !installer.sha256) {
    throw new Error("更新清单中缺少安装程序信息。");
  }
  if (typeof installer.signature !== "string" || !installer.signature.trim()) {
    throw new Error("更新包缺少发布者签名，已停止自动安装。旧版无签名清单不受支持，请前往官方发布页。");
  }
  const name = installer.name || fileNameFromUrl(installer.url);
  if (!name.toLowerCase().endsWith("-modern-installer.exe")) {
    throw new Error("更新清单中的安装程序类型不受支持。");
  }

  return {
    name,
    url: installer.url,
    sha256: installer.sha256.trim().toLowerCase(),
    signature: installer.signature.trim(),
  };
}

function getModernInstallerManifest(
  manifest: CliplyUpdateManifest,
): ModernInstallerManifest | undefined {
  return manifest.modernInstaller ?? manifest.modern_installer ?? manifest.installer;
}

function normalizeVersion(value?: string | null): string | null {
  const version = value?.trim().replace(/^v/i, "");
  return version || null;
}

function fileNameFromUrl(value: string): string {
  try {
    const url = new URL(value);
    const name = url.pathname.split("/").filter(Boolean).pop();
    return name || "cliply-modern-installer.exe";
  } catch {
    return "cliply-modern-installer.exe";
  }
}

function compareSemver(left: string, right: string): number {
  const leftParts = parseSemver(left);
  const rightParts = parseSemver(right);
  for (let index = 0; index < 3; index += 1) {
    const diff = leftParts.core[index] - rightParts.core[index];
    if (diff !== 0) {
      return diff;
    }
  }
  if (leftParts.pre === rightParts.pre) {
    return 0;
  }
  if (!leftParts.pre) {
    return 1;
  }
  if (!rightParts.pre) {
    return -1;
  }
  return leftParts.pre.localeCompare(rightParts.pre, undefined, { numeric: true });
}

function parseSemver(value: string) {
  const [coreValue, pre = ""] = value.replace(/^v/i, "").split("-");
  const core = coreValue.split(".").map((part) => Number.parseInt(part, 10) || 0);
  return {
    core: [core[0] ?? 0, core[1] ?? 0, core[2] ?? 0] as [number, number, number],
    pre,
  };
}

async function logUpdateInstallFailed(version: string): Promise<void> {
  if (!isTauri()) {
    return;
  }

  await invoke<void>("log_update_install_failed", { version });
}

function errorMessage(error: unknown, fallback: string) {
  if (typeof error === "string") {
    return error || fallback;
  }
  if (error instanceof Error) {
    return error.message || fallback;
  }
  return fallback;
}
