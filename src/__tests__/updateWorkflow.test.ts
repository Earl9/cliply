// Execute extracted GitHub scripts against in-memory fixtures; no remote API calls.
import { readFileSync } from "node:fs";
import { createHash, createPublicKey, verify } from "node:crypto";
import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vitest";
import path from "node:path";

const release = readFileSync(".github/workflows/release.yml", "utf8").replace(/\r\n/g, "\n");
const ci = readFileSync(".github/workflows/ci.yml", "utf8").replace(/\r\n/g, "\n");
function stepScript(name: string) {
  const section = release.split(`      - name: ${name}\n`)[1]?.split("      - name:")[0];
  const script = section?.split("          script: |\n")[1];
  if (!script) throw new Error(`Missing workflow script: ${name}`);
  return script.split("\n").map((line) => line.slice(12)).join("\n");
}

const name = "Cliply_0.4.2_x64-modern-installer.exe";
const fixture = JSON.parse(readFileSync("src-tauri/src/services/update_service/signed-fixture.json", "utf8")) as {
  signature: string; payloadBase64: string; publicKey: string; otherPublicKey: string;
};
const payload = Buffer.from(fixture.payloadBase64, "base64");
async function upload(signature: string) {
  const uploads: Array<{ name: string; data: Buffer }> = [];
  const assets = [{ name: "latest.json", id: 10 }];
  const sandbox = {
    Buffer, URL, console,
    process: { env: { RELEASE_ID: "1", ASSET_DIR: "synthetic", GITHUB_REF_NAME: "v0.4.2" } },
    context: { repo: { owner: "test", repo: "cliply" } },
    require: (module: string) => {
      if (module === "path") return path;
      if (module === "crypto") return { createHash };
      if (module === "fs") return {
        readdirSync: () => [name, `${name}.sig`], statSync: () => ({ isFile: () => true, size: payload.length }),
        readFileSync: (file: string, encoding?: string) => file.endsWith(".sig") ? (encoding ? signature : Buffer.from(signature)) : payload,
      };
      throw new Error(`Unexpected module: ${module}`);
    },
    github: {
      paginate: async () => assets,
      request: async () => ({ data: JSON.stringify({ version: "0.4.2", platforms: { "windows-x86_64": { url: "https://example.test/fallback.exe", signature: "existing-nsis" } } }) }),
      rest: { repos: {
        listReleaseAssets: () => {}, deleteReleaseAsset: async () => {},
        uploadReleaseAsset: async (request: { name: string; data: Buffer }) => { uploads.push(request); return { data: { name: request.name } }; },
        getRelease: async () => ({ data: { created_at: "2026-11-05T00:00:00Z", body: "test" } }),
      } },
    },
  };
  await runInNewContext(`(async () => { ${stepScript("Upload modern installer to GitHub Release")} })()`, sandbox);
  return uploads;
}

describe("nonproduction update signature fixture", () => {
  it("independently validates the nonproduction Minisign fixture and rejects tampering/wrong keys", () => {
    const key = (encoded: string) => {
      const raw = Buffer.from(Buffer.from(encoded, "base64").toString().trim().split("\n")[1], "base64");
      return createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), raw.subarray(10)]), format: "der", type: "spki" });
    };
    const lines = Buffer.from(fixture.signature, "base64").toString().trim().split("\n");
    const signature = Buffer.from(lines[1], "base64").subarray(10);
    const digest = (bytes: Buffer) => createHash("blake2b512").update(bytes).digest();
    const publicKey = key(fixture.publicKey);
    expect(verify(null, digest(payload), publicKey, signature)).toBe(true);
    const altered = Buffer.from(payload);
    altered[0] ^= 1;
    expect(verify(null, digest(altered), publicKey, signature)).toBe(false);
    expect(verify(null, digest(payload), key(fixture.otherPublicKey), signature)).toBe(false);
    const trusted = Buffer.concat([signature, Buffer.from(lines[2].replace(/^trusted comment: /, ""))]);
    expect(verify(null, trusted, publicKey, Buffer.from(lines[3], "base64"))).toBe(true);
    trusted[trusted.length - 1] ^= 1;
    expect(verify(null, trusted, publicKey, Buffer.from(lines[3], "base64"))).toBe(false);
  });
});

describe("release signature artifact wiring (offline mocks only)", () => {
  it("signs final staged bytes with existing secrets before upload", () => {
    expect(release.indexOf("Stage modern installer release asset")).toBeLessThan(release.indexOf("Sign modern installer with existing updater key"));
    expect(release.indexOf("Sign modern installer with existing updater key")).toBeLessThan(release.indexOf("Upload modern installer to GitHub Release"));
    const signing = release.split("      - name: Sign modern installer with existing updater key")[1].split("      - name:")[0];
    expect(signing).toContain("npm run tauri -- signer sign $target");
    expect(signing).toContain("secrets.TAURI_SIGNING_PRIVATE_KEY");
    expect(signing).toContain("secrets.TAURI_SIGNING_PRIVATE_KEY_PASSWORD");
    expect(signing).toContain("$LASTEXITCODE -ne 0");
  });

  it("uploads EXE and matching signature and carries exact signature plus hash into manifest", async () => {
    const uploads = await upload(fixture.signature);
    expect(uploads.map((asset) => asset.name)).toEqual([name, `${name}.sig`, "latest.json"]);
    const manifest = JSON.parse(uploads[2].data.toString());
    expect(manifest.modernInstaller.signature).toBe(fixture.signature);
    expect(manifest.modernInstaller.sha256).toBe(createHash("sha256").update(payload).digest("hex"));
    expect(manifest.modernInstaller.url).toContain(`/v0.4.2/${name}`);
    expect(manifest.platforms["windows-x86_64"].signature).toBe("existing-nsis");
  });

  it("refuses to produce a merged manifest without signature", async () => {
    await expect(upload("   ")).rejects.toThrow("Signed modern installer");
  });

  it.each(["valid", "missing-asset", "missing-field"])("publish gate: %s", async (mode) => {
    let published = false;
    const assets = [name, ...(mode === "missing-asset" ? [] : [`${name}.sig`]), "Cliply_0.4.2_x64-setup.exe", "Cliply_0.4.2_x64-setup.exe.sig", "latest.json"].map((name, id) => ({ name, id }));
    const sandbox = {
      Buffer, process: { env: { RELEASE_ID: "1", GITHUB_REF_NAME: "v0.4.2" } },
      context: { repo: { owner: "test", repo: "cliply" }, sha: "synthetic" },
      github: {
        paginate: async () => assets,
        request: async () => ({ data: JSON.stringify({ modernInstaller: { url: "https://example.test", sha256: "a".repeat(64), signature: mode === "missing-field" ? "" : fixture.signature } }) }),
        rest: { repos: { listReleaseAssets: () => {}, updateRelease: async () => { published = true; } } },
      },
    };
    const result = runInNewContext(`(async () => { ${stepScript("Publish GitHub Release")} })()`, sandbox);
    if (mode === "valid") await result;
    else await expect(result).rejects.toThrow();
    expect(published).toBe(mode === "valid");
  });

  it("keeps CI checks, actual dependency installs and both Rust caches without standalone install job", () => {
    expect(ci).not.toMatch(/^ {2}install:/m);
    expect(ci).not.toMatch(/needs:.*install/);
    for (const job of ["lint", "typecheck", "build"]) {
      const block = ci.split(`  ${job}:\n`)[1].split(/^ {2}\w+:/m)[0];
      expect(block).toContain("run: npm ci");
      expect(block).toContain("src-tauri -> target");
      expect(block).toContain("apps/cliply-installer/src-tauri -> target");
    }
    for (const command of ["npm run lint", "npm run typecheck", "npm test", "npm run build", "cargo fmt", "cargo check", "cargo test", "cargo clippy", "--all-targets --locked -- -D warnings"]) expect(ci).toContain(command);
    expect(ci).toContain("CLIPLY_INSTALLER_TEST_MANIFEST");
  });
});
