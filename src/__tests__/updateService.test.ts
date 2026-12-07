import { beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({ invoke: vi.fn(), unlisten: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: api.invoke, isTauri: () => true }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.4.1-beta.14" }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => api.unlisten }));

const installer = {
  name: "Cliply_0.4.2_x64-modern-installer.exe", url: "https://example.test/update.exe",
  sha256: "a".repeat(64), signature: "synthetic-signature",
};
let manifest: { version: string; modernInstaller: Omit<typeof installer, "signature"> & { signature?: unknown } };

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
  manifest = { version: "0.4.2", modernInstaller: { ...installer } };
  api.invoke.mockImplementation(async (command: string) => {
    if (command === "fetch_cliply_update_manifest") return manifest;
    if (command === "download_modern_update_installer") return { path: "C:\\synthetic\\update.exe" };
    if (command === "get_current_install_dir") return "C:\\synthetic\\Cliply";
    return undefined;
  });
});

describe("signed modern updates", () => {
  it("合并同时发起的检查，并在相同清单刷新后保留已下载的安装包", async () => {
    const service = await import("../lib/updateService");
    const [selected, background] = await Promise.all([
      service.checkCliplyUpdate(), service.checkCliplyUpdate(),
    ]);
    expect(api.invoke).toHaveBeenCalledTimes(1);
    expect(selected).toBe(background);
    await service.downloadCliplyUpdate();
    await service.checkCliplyUpdate();
    await service.launchModernUpdateInstaller(selected!);
    expect(api.invoke).toHaveBeenCalledWith("launch_modern_update_installer", expect.anything());
  });

  it("同版本安装包被替换时，迟到的旧下载不能用于启动新包", async () => {
    const service = await import("../lib/updateService");
    const selected = (await service.checkCliplyUpdate())!;
    let finishDownload!: (result: { path: string }) => void;
    api.invoke.mockImplementationOnce(() => new Promise((resolve) => { finishDownload = resolve; }));
    const oldDownload = service.downloadCliplyUpdate(undefined, selected);
    await vi.waitFor(() => expect(finishDownload).toBeTypeOf("function"));

    manifest.modernInstaller.sha256 = "b".repeat(64);
    const replacement = (await service.checkCliplyUpdate())!;
    finishDownload({ path: "old.exe" });
    await oldDownload;

    await expect(service.launchModernUpdateInstaller(replacement)).rejects.toThrow("尚未下载");
    await expect(service.downloadCliplyUpdate(undefined, selected)).rejects.toThrow("已变更");
    expect(api.invoke).not.toHaveBeenCalledWith("launch_modern_update_installer", expect.anything());
  });

  it("读取安装目录期间重新检查失败时取消启动，保留原始错误信息", async () => {
    const service = await import("../lib/updateService");
    const selected = (await service.checkCliplyUpdate())!;
    await service.downloadCliplyUpdate();
    let finishLookup!: (dir: string) => void;
    api.invoke.mockImplementationOnce(() => new Promise((resolve) => { finishLookup = resolve; }));
    const launching = service.launchModernUpdateInstaller(selected);
    manifest.modernInstaller.signature = "";
    await expect(service.checkCliplyUpdate()).rejects.toThrow("签名");
    finishLookup("synthetic");
    await expect(launching).rejects.toThrow("未获取到更新信息");
    expect(api.invoke).not.toHaveBeenCalledWith("launch_modern_update_installer", expect.anything());
  });

  it.each([undefined, "", "   ", 123])("rejects missing/invalid signature %s before download", async (signature) => {
    manifest.modernInstaller.signature = signature;
    const service = await import("../lib/updateService");
    await expect(service.checkCliplyUpdate()).rejects.toThrow("缺少发布者签名");
    await expect(service.downloadCliplyUpdate()).rejects.toThrow("旧版无签名清单不受支持");
    expect(api.invoke).not.toHaveBeenCalledWith("download_modern_update_installer", expect.anything());
  });

  it("passes signature, hash and exact verified path through IPC", async () => {
    const service = await import("../lib/updateService");
    expect((await service.checkCliplyUpdate())?.installer.signature).toBe(installer.signature);
    await service.downloadCliplyUpdate();
    expect(api.invoke).toHaveBeenCalledWith("download_modern_update_installer", { request: {
      url: installer.url, sha256: installer.sha256, signature: installer.signature, fileName: installer.name,
    } });
    await service.launchModernUpdateInstaller();
    expect(api.invoke).toHaveBeenCalledWith("launch_modern_update_installer", { request: {
      installerPath: "C:\\synthetic\\update.exe", installDir: "C:\\synthetic\\Cliply",
      sourceVersion: "0.4.1-beta.14", targetVersion: "0.4.2",
    } });
    expect(api.unlisten).toHaveBeenCalledOnce();
  });

  it("does not retain a previously signed update after an unsigned manifest", async () => {
    const service = await import("../lib/updateService");
    await service.checkCliplyUpdate();
    await service.downloadCliplyUpdate();
    manifest.modernInstaller.signature = "";
    await expect(service.checkCliplyUpdate()).rejects.toThrow("签名");
    await expect(service.launchModernUpdateInstaller()).rejects.toThrow("未获取到更新信息");
  });

  it("clears downloaded path and surfaces backend signature failure without launch", async () => {
    const service = await import("../lib/updateService");
    await service.checkCliplyUpdate();
    api.invoke.mockRejectedValueOnce("更新包发布者签名验证失败");
    await expect(service.downloadCliplyUpdate()).rejects.toThrow("签名验证失败");
    await expect(service.launchModernUpdateInstaller()).rejects.toThrow("尚未下载");
    expect(api.unlisten).toHaveBeenCalledOnce();
  });
});
