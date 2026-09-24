import { copyFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

// Compile fixtures only: release builds use prepare-modern-installer-payload.ps1.
if (process.env.CLIPLY_INSTALLER_TEST_MANIFEST !== "1") {
  throw new Error("Set CLIPLY_INSTALLER_TEST_MANIFEST=1 for installer checks.");
}
const directory = new URL("../apps/cliply-installer/src-tauri/payload/", import.meta.url);
mkdirSync(directory, { recursive: true });
const executable = new URL("cliply.exe.gz", directory);
const icon = new URL("cliply.ico", directory);
if (!existsSync(executable)) {
  writeFileSync(executable, gzipSync(Buffer.from("Cliply CI compile fixture; not an application executable.")), { flag: "wx" });
}
if (!existsSync(icon)) {
  copyFileSync(new URL("../src-tauri/icons/icon.ico", import.meta.url), icon);
}
console.log(`Installer compile fixtures ready: ${fileURLToPath(directory)}`);
