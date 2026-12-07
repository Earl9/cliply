import assert from "node:assert/strict";
import path from "node:path";
import test from "node:test";
import { localBuildConfig, relativeFrontendDist } from "./tauri-frontend-config.mjs";

test("Windows absolute paths are URL-like and must not be passed to Tauri", () => {
  for (const absolute of ["E:\\Cliply\\dist", "E:/Cliply/dist"]) {
    assert.equal(new URL(absolute).protocol, "e:");
    const relative = relativeFrontendDist("E:\\Cliply\\src-tauri", absolute, path.win32);
    assert.equal(relative, "../dist");
    assert.throws(() => new URL(relative));
  }
});

test("isolated installer assets are relative to src-tauri, not the overlay file", () => {
  const result = localBuildConfig("E:/Cliply/.tools/package/installer-app/src-tauri", "E:/Cliply/.tools/package/frontend-installer", path.win32);
  assert.equal(result.build.frontendDist, "../../frontend-installer");
  assert.equal(path.win32.resolve("E:/Cliply/.tools/package/installer-app/src-tauri", result.build.frontendDist), "E:\\Cliply\\.tools\\package\\frontend-installer");
  assert.equal(result.bundle.createUpdaterArtifacts, false);
});

test("Chinese names, spaces and literal punctuation remain intact", () => {
  assert.equal(relativeFrontendDist("E:/项目/Cliply/src-tauri", "E:/项目/Cliply/前端 构建 (新)", path.win32), "../前端 构建 (新)");
});

test("cross-drive assets fail instead of silently becoming external URLs", () => {
  assert.throws(() => relativeFrontendDist("E:/Cliply/src-tauri", "D:/dist", path.win32), /same drive/);
});

test("same-directory, child and POSIX paths remain unambiguous", () => {
  assert.equal(relativeFrontendDist("E:/app", "E:/app", path.win32), ".");
  assert.equal(relativeFrontendDist("E:/app", "E:/app/dist", path.win32), "./dist");
  assert.equal(relativeFrontendDist("/app/src-tauri", "/app/dist", path.posix), "../dist");
  assert.throws(() => relativeFrontendDist("src-tauri", "dist", path.posix), /absolute paths/);
});
