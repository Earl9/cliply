import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { createManifest } from "./create-native-update-manifest.mjs";

const input = { version: "0.4.1-beta.14", tag: "v0.4.1-beta.14", repository: "Earl9/cliply", fileName: "Cliply_0.4.1-beta.14_x64-modern-installer.exe", bytes: Buffer.from("MZfixture"), signature: "test-signature\n", publishedAt: "2026-12-05T00:00:00Z" };
test("发布清单指向带版本的原生安装器并包含校验和与签名", () => {
  const result = createManifest(input);
  assert.equal(result.modernInstaller.sha256, createHash("sha256").update(input.bytes).digest("hex"));
  assert.equal(result.modernInstaller.signature, "test-signature");
  assert.ok(result.modernInstaller.url.includes("/releases/download/v0.4.1-beta.14/"));
});
test("拒绝无签名、错误版本和非程序载荷", () => {
  for (const patch of [{ signature: " " }, { tag: "v0.5.0" }, { bytes: Buffer.from("fixture") }]) assert.throws(() => createManifest({ ...input, ...patch }));
});
