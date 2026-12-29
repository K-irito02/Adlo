import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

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
  assert.ok(checkAll, "package.json is missing check:all");
  assert.doesNotMatch(
    checkAll,
    /(^|[\s&|])e2e([\s:&|]|$)/,
    "check:all must not include the GUI-launching e2e suite",
  );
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
  const releaseLocal = readText("scripts/release-local.mjs");
  const releasePipeline = readText("scripts/release.mjs");
  const preflight = readText("scripts/release-preflight.mjs");
  const preflightLib = readText("scripts/release/preflight.mjs");
  assert.match(
    releaseLocal,
    /assertMainWorktree\s*\(/,
    "release-local.mjs must reject non-main worktrees before building",
  );
  assert.match(
    releasePipeline,
    /assertMainWorktree\s*\(/,
    "release.mjs must reject non-main worktrees before bump/build/publish",
  );
  for (const command of ["release:bump", "release:build", "release:publish"]) {
    assert.match(
      releasePipeline,
      new RegExp(`requireMainWorktree\\("${command}"\\)`),
      `release.mjs must guard ${command}`,
    );
  }
  assert.match(preflight, /inspectMainWorktree\s*\(/);
  assert.match(preflight, /isMainWorktree/);
  assert.match(preflightLib, /git\.isMainWorktree === false/);

  const postCommit = readFileSync(join(appRoot, "..", ".husky", "post-commit"), "utf8");
  assert.match(postCommit, /worktree-session\.mjs"\s+auto-close/);
  assert.match(readText("scripts/worktree-align.mjs"), /closeActiveSessions\s*\(/);
  assert.match(readText("scripts/push-both.mjs"), /closeActiveSessions\s*\(/);
});

test("rune release script rejects missing inputs before touching the filesystem", () => {
  const result = spawnSync(process.execPath, ["scripts/rune-release.mjs"], {
    cwd: appRoot,
    encoding: "utf8",
  });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr ?? "", /usage: node scripts\/rune-release\.mjs/);
});
