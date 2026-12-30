import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { STEPS } from "./check-all.mjs";

/**
 * Release-boundary guards for the Rune-only shell. These replace the old
 * Tauri/React-specific checks (withGlobalTauri, e2e tauri config, frontend
 * perf telemetry hooks) and must not depend on `adlo/frontend` or
 * `adlo/src-tauri`.
 */

const appRoot = dirname(dirname(fileURLToPath(import.meta.url)));

function readJson(relativePath) {
  return JSON.parse(readFileSync(join(appRoot, relativePath), "utf8"));
}

function readText(relativePath) {
  return readFileSync(join(appRoot, relativePath), "utf8");
}

const runeConfig = readJson("rune-app/rune.conf.json");
const packageJson = readJson("package.json");

test("rune config defines production identity and dual-source updater endpoints", () => {
  assert.equal(runeConfig.productName, "Adlo");
  assert.equal(runeConfig.identifier, "com.adlo.app");
  assert.match(runeConfig.version, /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/);
  assert.ok(runeConfig.updater?.pubkey, "rune.conf.json must carry the updater public key");
  const endpoints = runeConfig.updater?.endpoints ?? [];
  assert.ok(
    endpoints.some((url) => url.startsWith("https://gitee.com/")),
    "updater endpoints must include the Gitee source",
  );
  assert.ok(
    endpoints.some((url) => url.startsWith("https://github.com/")),
    "updater endpoints must include the GitHub source",
  );
  assert.doesNotMatch(runeConfig.identifier, /e2e/i, "production identifier must not reuse e2e");
});

test("check:all never launches the desktop E2E suite", () => {
  const checkAll = packageJson.scripts?.["check:all"] ?? "";
  assert.ok(checkAll.includes("scripts/check-all.mjs"), "check:all must run scripts/check-all.mjs");
  const e2eSteps = STEPS.filter((step) => /^e2e(?::|$)/.test(step));
  assert.deepEqual(e2eSteps, [], "check:all STEPS must not include the GUI-launching e2e suite");
});

test("rune release flow signs with the configured key before writing manifests", () => {
  const release = readText("scripts/rune-release.mjs");
  assert.match(release, /signInstaller/);
  assert.match(release, /verifyRuneSignature/);
  assert.match(release, /latest-\$\{host\}\.json/);
  const verify = readText("scripts/rune-verify-signature.mjs");
  assert.match(verify, /rune\.conf\.json/);
  assert.doesNotMatch(verify, /src-tauri/);
  const manifest = readText("scripts/rune-manifest.mjs");
  assert.match(manifest, /release\/manifest\.mjs/);
  const sign = readText("scripts/rune-sign.mjs");
  assert.match(sign, /defaultPubkey/);
});

test("rune package and installer ship the server, shell, helpers and runtime DLLs", () => {
  const packageScript = readText("scripts/package-rune.mjs");
  for (const binary of ["adl-server", "adlo-rune", "adlo-media-session", "adlo-pdf-render"]) {
    assert.ok(packageScript.includes(binary), `package-rune.mjs must stage ${binary}`);
  }
  assert.ok(packageScript.includes("resources"), "package-rune.mjs must stage resources/");
  assert.ok(packageScript.includes("ghostty-vt.dll"), "package-rune.mjs must stage ghostty-vt.dll");
  const nsisScript = readText("scripts/package-rune-nsis.mjs");
  for (const artifact of [
    "adlo-rune.exe",
    "adl-server.exe",
    "adlo-media-session.exe",
    "adlo-pdf-render.exe",
    "ghostty-vt.dll",
  ]) {
    assert.ok(nsisScript.includes(artifact), `package-rune-nsis.mjs must ship ${artifact}`);
  }
  assert.match(nsisScript, /resources/);
});

test("release entry points keep the main-worktree guard and session auto-close wiring", () => {
  const runeRelease = readText("scripts/rune-release.mjs");
  assert.match(
    runeRelease,
    /assertMainWorktree\s*\(/,
    "rune-release.mjs must reject non-main worktrees before signing",
  );
  const mainWorktree = readText("scripts/release/main-worktree.mjs");
  assert.match(mainWorktree, /isMainPath/);
  assert.match(mainWorktree, /branch === "main"/);
  assert.equal(pkgScripts().includes("./scripts/release.mjs"), false);
  assert.equal(pkgScripts().includes("./scripts/release-local.mjs"), false);

  const postCommit = readFileSync(join(appRoot, "..", ".husky", "post-commit"), "utf8");
  assert.match(postCommit, /worktree-session\.mjs"\s+auto-close/);
  assert.match(readText("scripts/worktree-align.mjs"), /closeActiveSessions\s*\(/);
  assert.match(readText("scripts/push-both.mjs"), /closeActiveSessions\s*\(/);
});

function pkgScripts() {
  return Object.values(packageJson.scripts ?? {}).join("\n");
}

test("rune release script rejects missing inputs before touching the filesystem", () => {
  const result = spawnSync(process.execPath, ["scripts/rune-release.mjs"], {
    cwd: appRoot,
    encoding: "utf8",
  });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr ?? "", /usage: node scripts\/rune-release\.mjs/);
});
