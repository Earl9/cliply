import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { basename, join } from "node:path";
import { pathToFileURL } from "node:url";

export function createManifest({ version, tag, repository, fileName, bytes, signature, publishedAt }) {
  if (tag !== `v${version}`) throw new Error("发布标签与 Cargo 版本不一致");
  if (!/^[\w.-]+\/[\w.-]+$/.test(repository)) throw new Error("GitHub 仓库名无效");
  if (basename(fileName) !== fileName || !fileName.endsWith("_x64-modern-installer.exe")) throw new Error("安装器文件名无效");
  if (bytes.length < 2 || bytes[0] !== 0x4d || bytes[1] !== 0x5a) throw new Error("安装器不是 Windows PE 程序");
  if (!signature.trim()) throw new Error("安装器发布者签名缺失");
  const notes = "Cliply 原生 CPUI 版本。安装或更新将保留剪贴板历史与个人设置。";
  return {
    version, notes, published_at: publishedAt,
    modernInstaller: {
      version, notes, published_at: publishedAt, name: fileName,
      url: `https://github.com/${repository}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(fileName)}`,
      sha256: createHash("sha256").update(bytes).digest("hex"), signature: signature.trim(),
    },
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const directory = process.argv[2] || "release-assets";
  const version = readFileSync(new URL("../src-tauri/Cargo.toml", import.meta.url), "utf8").match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  const installerVersion = readFileSync(new URL("../apps/cliply-installer/src-tauri/Cargo.toml", import.meta.url), "utf8").match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  if (!version || version !== installerVersion) throw new Error("主程序与安装器版本不一致");
  const fileName = `Cliply_${version}_x64-modern-installer.exe`;
  const manifest = createManifest({ version, tag: process.env.GITHUB_REF_NAME, repository: process.env.GITHUB_REPOSITORY,
    fileName, bytes: readFileSync(join(directory, fileName)), signature: readFileSync(join(directory, `${fileName}.sig`), "utf8"), publishedAt: new Date().toISOString() });
  writeFileSync(join(directory, "latest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
}
