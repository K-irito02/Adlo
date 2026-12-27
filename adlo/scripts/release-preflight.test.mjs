import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  classifyArtifactFreshness,
  collectPreflight,
  compareVersions,
  decodeUpdaterPubkey,
  inspectManifestVersion,
  inspectVersions,
  parsePreflightMode,
  probeReleaseEndpoints,
  RELEASE_NETWORK_ENDPOINTS,
  resolvePasswordConflict,
  resolveSigningConfig,
} from "./release/preflight.mjs";

function write(path, content) {
  mkdirSync(dirname(path), { recursive: true });
  writeFileSync(path, content);
}

test("compares X.Y.Z versions numerically", () => {
  assert.equal(compareVersions("0.1.7", "0.1.7"), 0);
  assert.equal(compareVersions("0.1.7", "0.1.10"), -1);
  assert.equal(compareVersions("0.2.0", "0.1.9"), 1);
  assert.equal(compareVersions("0.1", "0.1.0"), 0);
  assert.equal(compareVersions("0.1.7", "0.1"), 1);
});

test("inspects all three application versions and rejects drift", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-preflight-versions-"));
  try {
    write(join(root, "adlo/src-tauri/tauri.conf.json"), JSON.stringify({ version: "0.1.0" }));
    write(join(root, "adlo/package.json"), JSON.stringify({ version: "0.1.0" }));
    write(join(root, "adlo/frontend/package.json"), JSON.stringify({ version: "0.1.0" }));
    assert.deepEqual(inspectVersions(root), {
      ok: true,
      versions: { tauri: "0.1.0", adlo: "0.1.0", frontend: "0.1.0" },
      errors: [],
    });

    write(join(root, "adlo/frontend/package.json"), JSON.stringify({ version: "0.1.1" }));
    const drifted = inspectVersions(root);
    assert.equal(drifted.ok, false);
    assert.ok(drifted.errors.some((error) => error.includes("version mismatch")));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("reads the repo manifest version and reports an unreadable file", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-preflight-manifest-"));
  try {
    write(join(root, "release/latest.json"), JSON.stringify({ version: "0.1.5" }));
    assert.deepEqual(inspectManifestVersion(root), { version: "0.1.5", error: null });

    write(join(root, "release/latest.json"), JSON.stringify({ notes: "no version" }));
    const missingField = inspectManifestVersion(root);
    assert.equal(missingField.version, null);
    assert.match(missingField.error, /version field missing/);

    const absent = inspectManifestVersion(join(root, "nowhere"));
    assert.equal(absent.version, null);
    assert.ok(absent.error);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("reports signing configuration as booleans without exposing secrets", () => {
  const root = mkdtempSync(join(tmpdir(), "adl-preflight-signing-"));
  try {
    const keyPath = join(root, ".tauri/adlo.key");
    write(keyPath, "PRIVATE_KEY_CONTENT");
    const configured = resolveSigningConfig(
      { USERPROFILE: root, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "PASSWORD_VALUE" },
      root,
    );
    assert.equal(configured.keyConfigured, true);
    assert.equal(configured.passwordConfigured, true);
    assert.equal(configured.keySource, "default-path");
    assert.equal(JSON.stringify(configured).includes("PRIVATE_KEY_CONTENT"), false);
    assert.equal(JSON.stringify(configured).includes("PASSWORD_VALUE"), false);
    assert.equal(JSON.stringify(configured).includes(keyPath), false);

    const missing = resolveSigningConfig({ USERPROFILE: root }, root);
    assert.equal(missing.keyConfigured, true);
    assert.equal(missing.passwordConfigured, false);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("treats key content as configured without returning it and rejects missing key paths", () => {
  const content = resolveSigningConfig({
    TAURI_SIGNING_PRIVATE_KEY: "REVIEW_SENTINEL_KEY_CONTENT",
  });
  assert.equal(content.keyConfigured, true);
  assert.equal(content.keySource, "content");
  assert.equal(JSON.stringify(content).includes("REVIEW_SENTINEL_KEY_CONTENT"), false);

  const missingPath = resolveSigningConfig({
    TAURI_SIGNING_PRIVATE_KEY_PATH: "Z:/definitely-missing/adlo.key",
  });
  assert.equal(missingPath.keyConfigured, false);
  assert.equal(missingPath.keySource, "missing");
});

test("CLI never prints signing key content, path or password sentinels", () => {
  const script = fileURLToPath(new URL("./release-preflight.mjs", import.meta.url));
  const result = spawnSync(process.execPath, [script], {
    encoding: "utf8",
    env: {
      ...process.env,
      TAURI_SIGNING_PRIVATE_KEY: "REVIEW_SENTINEL_KEY_CONTENT",
      TAURI_SIGNING_PRIVATE_KEY_PATH: "REVIEW_SENTINEL_KEY_PATH",
      TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "REVIEW_SENTINEL_PASSWORD",
      ADL_PREFLIGHT_SKIP_NETWORK: "1",
    },
  });
  const output = `${result.stdout}\n${result.stderr}`;
  assert.equal(output.includes("REVIEW_SENTINEL_KEY_CONTENT"), false);
  assert.equal(output.includes("REVIEW_SENTINEL_KEY_PATH"), false);
  assert.equal(output.includes("REVIEW_SENTINEL_PASSWORD"), false);
});

const cleanInput = () => ({
  versions: {
    ok: true,
    versions: { tauri: "0.1.0", adlo: "0.1.0", frontend: "0.1.0" },
    errors: [],
  },
  signing: { keyConfigured: true, passwordConfigured: true, keyPath: "key" },
  git: {
    branch: "main",
    head: "abc1234",
    dirty: false,
    remotes: { origin: "github", gitee: "gitee" },
  },
  disk: { freeBytes: 50_000_000_000, minBytes: 25_000_000_000 },
  archive: {
    exists: false,
    staleArtifactPaths: ["adlo/target/release/bundle/nsis/Adlo_0.1.0_x64-setup.exe"],
  },
  manifest: { version: "0.1.0", error: null },
  publishedManifest: { version: "0.1.0", error: null },
  network: { ok: true, results: [], failures: [] },
});

test("parses preflight mode flags and rejects unknown arguments", () => {
  assert.equal(parsePreflightMode([]), "release");
  assert.equal(parsePreflightMode(["--local"]), "local");
  assert.equal(parsePreflightMode(["--release"]), "release");
  assert.equal(parsePreflightMode(["--release", "--local"]), "local");
  assert.throws(() => parsePreflightMode(["--bogus"]), /unknown argument/);
});

/**
 * 本用例断言：本地模式下 gh 未登录、发布端点探测失败、远端 tag 漂移与 Gitee 清单拉取失败
 * 都不进入 blockers / warnings；只对正式发布有意义的检查由 `mode: "local"` 跳过。
 */
test("local preflight ignores release-only credentials, remote tags and network probes", () => {
  const local = cleanInput();
  local.mode = "local";
  local.gh = { authenticated: false, giteeToken: false };
  local.network = {
    ok: false,
    results: [],
    failures: [{ name: "github manifest", error: "fetch failed (ECONNREFUSED)" }],
  };
  local.publishedManifest = { version: null, error: "fetch failed" };
  local.manifest = { version: "0.1.0", error: null };
  local.tag = {
    name: "v0.1.0",
    head: "abc1234",
    treeVersion: "0.0.9",
    local: "abc1234",
    origin: "def5678",
    gitee: null,
  };
  local.archive = { exists: false, staleArtifactPaths: [] };
  const result = collectPreflight(local);
  assert.equal(result.ok, true);
  assert.equal(result.mode, "local");
  assert.deepEqual(result.blockers, []);
  assert.deepEqual(result.warnings, []);
});

test("local preflight still blocks missing signing, dirty tree and low disk", () => {
  const local = cleanInput();
  local.mode = "local";
  local.signing.passwordConfigured = false;
  local.git.dirty = true;
  local.disk.freeBytes = 1_000_000_000;
  local.archive = { exists: false, staleArtifactPaths: [] };
  const result = collectPreflight(local);
  assert.equal(result.ok, false);
  for (const fragment of ["dirty", "password", "disk"]) {
    assert.ok(
      result.blockers.some((blocker) => blocker.includes(fragment)),
      fragment,
    );
  }
});

test("blocks release preflight outside the main worktree branch", () => {
  const slotBranch = cleanInput();
  slotBranch.git.branch = "slot-1";
  const branchResult = collectPreflight(slotBranch);
  assert.equal(branchResult.ok, false);
  assert.ok(
    branchResult.blockers.some(
      (blocker) => blocker.includes('branch "main"') && blocker.includes("current branch: slot-1"),
    ),
  );

  const slotWorktree = cleanInput();
  slotWorktree.git.isMainWorktree = false;
  slotWorktree.git.mainWorktree = "E:/wt/SourceWorkspace";
  const worktreeResult = collectPreflight(slotWorktree);
  assert.equal(worktreeResult.ok, false);
  assert.ok(
    worktreeResult.blockers.some(
      (blocker) => blocker.includes("main worktree") && blocker.includes("E:/wt/SourceWorkspace"),
    ),
  );
});

test("collects a clean preflight with stale artifacts as warnings", () => {
  const result = collectPreflight(cleanInput());
  assert.equal(result.ok, true);
  assert.deepEqual(result.blockers, []);
  assert.ok(result.warnings.some((warning) => warning.includes("stale artifact")));
  assert.deepEqual(result.network, { ok: true, results: [], failures: [] });
});

/**
 * 产物比参照提交新 = 本次构建产出的：不该再警告。
 * 旧实现只看存在性，于是每次构建完的 preflight 都常亮这条警告（2026-12-14 实测）。
 */
test("classifyArtifactFreshness separates this build's artifacts from earlier ones", () => {
  const reference = Date.UTC(2026, 11, 14, 1, 0, 0);
  const classified = classifyArtifactFreshness(
    [
      { path: "old.sig", mtimeMs: reference - 60_000 },
      { path: "new.sig", mtimeMs: reference + 60_000 },
      { path: "unknown-mtime.exe", mtimeMs: Number.NaN },
    ],
    reference,
  );
  assert.deepEqual(classified.stale, ["old.sig", "unknown-mtime.exe"]);
  assert.deepEqual(classified.fresh, ["new.sig"]);

  const fresh = collectPreflight({
    ...cleanInput(),
    archive: { exists: false, staleArtifactPaths: [] },
  });
  assert.equal(fresh.ok, true);
  assert.deepEqual(fresh.warnings, []);
});

/**
 * 本地清单版本落后 Gitee `main` 的清单 = 上一次 publish 的清单提交没并回本地：
 * 带着旧清单推送会把 Gitee 更新源降级，而 verify 只读线上，所以 preflight 在此拦一次。
 */
test("blocks a stale release/latest.json and points at the Gitee merge", () => {
  const stale = cleanInput();
  stale.manifest = { version: "0.1.0", error: null };
  stale.publishedManifest = { version: "0.1.1", error: null };
  stale.versions.versions = { tauri: "0.1.1", adlo: "0.1.1", frontend: "0.1.1" };
  const result = collectPreflight(stale);
  assert.equal(result.ok, false);
  const blocker = result.blockers.find((entry) => entry.includes("release/latest.json"));
  assert.ok(blocker, "manifest blocker is present");
  assert.match(blocker, /0\.1\.0/);
  assert.match(blocker, /0\.1\.1/);
  assert.ok(blocker.includes("Gitee main says 0.1.1"));
  assert.ok(blocker.includes("git merge gitee/main"), "names the alignment command");

  const unreadable = cleanInput();
  unreadable.manifest = { version: null, error: "ENOENT: missing" };
  const unreadableResult = collectPreflight(unreadable);
  assert.equal(unreadableResult.ok, false);
  assert.ok(unreadableResult.blockers.some((entry) => entry.includes("unreadable")));
});

/**
 * bump 之后、publish 之前：应用版本已经升到 0.1.2，但清单仍应是已发布的 0.1.1。
 * 旧实现拿「清单版本 == 应用版本」当门槛，会把正常发版误报成未合并 Gitee 清单。
 */
test("allows a manifest at the last published version after a version bump", () => {
  const bumped = cleanInput();
  bumped.versions.versions = { tauri: "0.1.2", adlo: "0.1.2", frontend: "0.1.2" };
  bumped.manifest = { version: "0.1.1", error: null };
  bumped.publishedManifest = { version: "0.1.1", error: null };
  const result = collectPreflight(bumped);
  assert.equal(result.ok, true);
  assert.deepEqual(result.blockers, []);
  assert.deepEqual(
    result.warnings.filter((entry) => entry.includes("release/latest.json")),
    [],
  );
});

test("warns but does not block when local manifest is ahead of Gitee main", () => {
  const ahead = cleanInput();
  ahead.manifest = { version: "0.1.1", error: null };
  ahead.publishedManifest = { version: "0.1.0", error: null };
  const result = collectPreflight(ahead);
  assert.equal(result.ok, true);
  assert.ok(
    result.warnings.some((warning) =>
      warning.includes("release/latest.json says 0.1.1, ahead of Gitee main 0.1.0"),
    ),
  );
});

test("warns when Gitee manifest cannot be read instead of blocking on a version guess", () => {
  const unavailable = cleanInput();
  unavailable.manifest = { version: "0.1.1", error: null };
  unavailable.publishedManifest = { version: null, error: "fetch failed" };
  const result = collectPreflight(unavailable);
  assert.equal(result.ok, true);
  assert.ok(
    result.warnings.some((warning) =>
      warning.includes("could not verify release/latest.json against Gitee main: fetch failed"),
    ),
  );
});

test("blocks dirty trees, missing signatures, low disk, archive collisions and missing remotes", () => {
  const input = cleanInput();
  input.git.dirty = true;
  input.git.remotes.gitee = null;
  input.signing.passwordConfigured = false;
  input.disk.freeBytes = 1_000_000_000;
  input.archive.exists = true;
  const result = collectPreflight(input);
  assert.equal(result.ok, false);
  for (const fragment of ["dirty", "password", "disk", "archive", "gitee"]) {
    assert.ok(
      result.blockers.some((blocker) => blocker.includes(fragment)),
      fragment,
    );
  }
});

test("low-disk blocker names the reclaim commands", () => {
  const input = cleanInput();
  input.disk.freeBytes = 1_000_000_000;
  const result = collectPreflight(input);
  const blocker = result.blockers.find((entry) => entry.includes("disk free"));
  assert.ok(blocker, "disk blocker is present");
  assert.ok(blocker.includes("worktree:disk"), "points at the disk report/clean tool");
  assert.ok(blocker.includes("clean-target.ps1"), "points at the dev-only cleaner");
});

test("blocks unauthenticated gh and missing Gitee token", () => {
  const input = cleanInput();
  input.gh = { authenticated: false, giteeToken: false };
  const result = collectPreflight(input);
  assert.equal(result.ok, false);
  assert.ok(result.blockers.some((blocker) => blocker.includes("gh is not authenticated")));
  assert.ok(result.blockers.some((blocker) => blocker.includes("GITEE_TOKEN")));
});

test("blocks when Node fetch cannot reach release endpoints and names the proxy fix", () => {
  const input = cleanInput();
  input.network = {
    ok: false,
    results: [],
    failures: [{ name: "github manifest", error: "fetch failed (ECONNRESET)" }],
  };
  const result = collectPreflight(input);
  assert.equal(result.ok, false);
  const blocker = result.blockers.find((entry) => entry.includes("Node fetch cannot reach"));
  assert.ok(blocker);
  assert.match(blocker, /github manifest: fetch failed \(ECONNRESET\)/);
  assert.match(blocker, /NODE_USE_ENV_PROXY=1/);
});

test("probeReleaseEndpoints treats any HTTP status as reachable and reports network errors", async () => {
  assert.ok(RELEASE_NETWORK_ENDPOINTS.some((entry) => entry.url.includes("github.com")));
  assert.ok(RELEASE_NETWORK_ENDPOINTS.some((entry) => entry.url.includes("gitee.com")));
  const reachable = await probeReleaseEndpoints({
    endpoints: [{ name: "probe", url: "https://example.test/manifest" }],
    fetchImpl: async () => ({ status: 404 }),
  });
  assert.equal(reachable.ok, true);
  assert.equal(reachable.results[0].status, 404);

  const failed = await probeReleaseEndpoints({
    endpoints: [{ name: "probe", url: "https://example.test/manifest" }],
    fetchImpl: async () => {
      const error = new Error("fetch failed");
      error.cause = { code: "ENOTFOUND" };
      throw error;
    },
  });
  assert.equal(failed.ok, false);
  assert.match(failed.failures[0].error, /fetch failed \(ENOTFOUND\)/);
});

test("decodes the updater pubkey and extracts the minisign key id", () => {
  const comment = "untrusted comment: minisign public key: 2C3A2F1D0B7C0E9F";
  const pubkey = Buffer.from(
    `${comment}\nRWQfMMk9AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\n`,
  ).toString("base64");
  assert.deepEqual(decodeUpdaterPubkey(pubkey), {
    ok: true,
    keyId: "2C3A2F1D0B7C0E9F",
    error: null,
  });
});

test("rejects double base64, non-base64 and RW-less updater pubkeys", () => {
  const valid = Buffer.from("untrusted comment: minisign public key: ABC\nRWQabc\n").toString(
    "base64",
  );
  const doubled = decodeUpdaterPubkey(Buffer.from(valid).toString("base64"));
  assert.equal(doubled.ok, false);
  assert.equal(doubled.keyId, null);
  assert.match(doubled.error, /RW/);

  const notBase64 = decodeUpdaterPubkey("this is not base64!!");
  assert.equal(notBase64.ok, false);
  assert.match(notBase64.error, /base64/);

  const noKeyLine = decodeUpdaterPubkey(Buffer.from("plain text, no key line").toString("base64"));
  assert.equal(noKeyLine.ok, false);
});

test("resolves signing password conflicts without trimming", () => {
  assert.deepEqual(resolvePasswordConflict("old", "new"), {
    password: "new",
    source: "user-env",
    conflict: true,
  });
  assert.deepEqual(resolvePasswordConflict("only-env", ""), {
    password: "only-env",
    source: "process-env",
    conflict: false,
  });
  assert.deepEqual(resolvePasswordConflict("", "only-user"), {
    password: "only-user",
    source: "user-env",
    conflict: false,
  });
  assert.deepEqual(resolvePasswordConflict("", ""), {
    password: null,
    source: "missing",
    conflict: false,
  });

  // 密码可能含空格，不能 trim。
  assert.equal(resolvePasswordConflict(" padded ", undefined).password, " padded ");
  assert.deepEqual(resolvePasswordConflict("same", "same"), {
    password: "same",
    source: "process-env",
    conflict: false,
  });
});

test("flags tag drift only when the tagged tree or remotes disagree", () => {
  // 发布完成后 HEAD 领先 tag 是常态：tag 指向的树版本与当前版本一致时不告警。
  const afterRelease = cleanInput();
  afterRelease.tag = {
    name: "v0.1.0",
    head: "abc1234",
    treeVersion: "0.1.0",
    local: "def5678",
    origin: "def5678",
    gitee: "def5678",
  };
  const afterReleaseResult = collectPreflight(afterRelease);
  assert.equal(afterReleaseResult.ok, true);
  assert.deepEqual(
    afterReleaseResult.warnings.filter((warning) => warning.includes("tag")),
    [],
  );

  // 真漂移：tag 指向的树里版本号不是当前版本。
  const wrongTree = cleanInput();
  wrongTree.tag = {
    name: "v0.1.0",
    head: "abc1234",
    treeVersion: "0.0.9",
    local: "def5678",
    origin: "def5678",
    gitee: "def5678",
  };
  const wrongTreeResult = collectPreflight(wrongTree);
  assert.ok(
    wrongTreeResult.warnings.some((warning) =>
      warning.includes("tag v0.1.0 points at a tree with version 0.0.9, expected 0.1.0"),
    ),
  );

  // 远端 tag 与本机 tag 不一致才是同步问题。
  const remote = cleanInput();
  remote.tag = {
    name: "v0.1.0",
    head: "abc1234",
    treeVersion: "0.1.0",
    local: "abc1234",
    origin: "def5678",
    gitee: "abc1234",
  };
  const remoteResult = collectPreflight(remote);
  assert.equal(remoteResult.ok, true);
  assert.ok(
    remoteResult.warnings.some((warning) =>
      warning.includes(
        "remote tag v0.1.0 on origin points to def5678, local tag points to abc1234",
      ),
    ),
  );

  const missing = cleanInput();
  missing.tag = {
    name: "v0.1.0",
    head: "abc1234",
    treeVersion: null,
    local: null,
    origin: null,
    gitee: null,
  };
  const missingResult = collectPreflight(missing);
  assert.equal(missingResult.ok, true);
  assert.ok(
    missingResult.warnings.some((warning) => warning.includes("tag v0.1.0 does not exist yet")),
  );
});
