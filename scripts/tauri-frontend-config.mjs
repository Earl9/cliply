import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

// Tauri's untagged FrontendDist tries URL before Directory. A Windows drive
// letter (even E:/...) is therefore a URL scheme, not an asset directory.
export function relativeFrontendDist(rustRoot, frontendRoot, paths = path) {
  if (!paths.isAbsolute(rustRoot) || !paths.isAbsolute(frontendRoot)) {
    throw new Error("Rust and frontend roots must be absolute paths");
  }
  const relative = paths.relative(rustRoot, frontendRoot).replaceAll("\\", "/");
  if (paths.isAbsolute(relative) || /^[a-z][a-z\d+.-]*:/i.test(relative)) {
    throw new Error("Frontend assets must be on the same drive as the Rust project");
  }
  if (!relative) return ".";
  return relative.startsWith("../") ? relative : `./${relative}`;
}

export function localBuildConfig(rustRoot, frontendRoot, paths = path) {
  return {
    build: {
      beforeBuildCommand: "",
      frontendDist: relativeFrontendDist(rustRoot, frontendRoot, paths),
    },
    bundle: { createUpdaterArtifacts: false },
  };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [, , rustRoot, frontendRoot, output] = process.argv;
  if (!rustRoot || !frontendRoot || !output) {
    throw new Error("Usage: node scripts/tauri-frontend-config.mjs <rust-root> <frontend-root> <output-json>");
  }
  if (!fs.statSync(path.join(frontendRoot, "index.html")).isFile()) {
    throw new Error("Built frontend index.html missing");
  }
  fs.writeFileSync(output, JSON.stringify(localBuildConfig(rustRoot, frontendRoot), null, 2), { flag: "wx" });
}
