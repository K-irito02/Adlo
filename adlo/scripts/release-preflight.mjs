#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  statfsSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { planArchivePath } from "./release/local-package.mjs";
import {
  classifyArtifactFreshness,
  collectPreflight,
  decodeUpdaterPubkey,
  inspectManifestVersion,
  inspectVersions,
  parsePreflightMode,
  probeReleaseEndpoints,
  resolveArchiveRoot,
  resolvePasswordConflict,
  resolveSigningConfig,
} from "./release/preflight.mjs";
import { ensureNodeProxy } from "./lib/proxy-env.mjs";
import { inspectMainWorktree } from "./release/main-worktree.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = resolve(HERE, "..");
const REPO_ROOT = resolve(ADLO_ROOT, "..");
const TAURI_CONF = join(ADLO_ROOT, "src-tauri", "tauri.conf.json");

function git(args, options = {}) {
  const result = spawnSync("git", args, { cwd: REPO_ROOT, encoding: "utf8", ...options });
  return result.status === 0 ? result.stdout.trim() : null;
}

/** 只读 HKCU：进程环境可能是旧 shell 继承下来的值，不能拿来代表用户设置。 */
function userEnvironment(name) {
  const result = spawnSync(
    "powershell",
    ["-NoProfile", "-Command", `[Environment]::GetEnvironmentVariable('${name}','User')`],
    { encoding: "utf8" },
  );
  return result.status === 0 ? result.stdout.replace(/\r?\n$/, "") : "";
}

function inspectGit() {
  const branch = git(["branch", "--show-current"]);
  const head = git(["rev-parse", "--short", "HEAD"]);
  const dirty = Boolean(git(["status", "--porcelain"]));
  const mainWorktree = inspectMainWorktree(REPO_ROOT);
  const remotes = {
    origin: git(["remote", "get-url", "origin"]),
    gitee: git(["remote", "get-url", "gitee"]),
  };
  return {
    branch,
    head,
    dirty,
    isMainWorktree: mainWorktree.ok,
    mainWorktree: mainWorktree.mainWorktree,
    remotes,
  };
}

/** 只读探测发布所需的凭据：gh 登录（publish 用）与 Gitee 令牌（清单/附件用）。 */
function inspectGh() {
  const result = spawnSync("gh", ["auth", "status"], { encoding: "utf8", timeout: 15_000 });
  const token = process.env.GITEE_TOKEN ?? userEnvironment("GITEE_TOKEN");
  return {
    authenticated: !result.error && result.status === 0,
    giteeToken: Boolean(token.trim()),
  };
}

function inspectDisk() {
  const stats = statfsSync(REPO_ROOT);
  const freeBytes = Number(stats.bavail) * Number(stats.bsize);
  const minBytes = Number(process.env.ADL_MIN_FREE_BYTES ?? 25_000_000_000);
  return { freeBytes, minBytes };
}

/**
 * 产物参照时间：tag 提交时间（tag 还没建时用 HEAD）。
 * 晚于它的产物就是本次构建产出的，不该再被报成「旧产物」。
 */
function referenceCommitMs(version) {
  const iso =
    (version ? git(["log", "-1", "--format=%cI", `v${version}`]) : null) ??
    git(["log", "-1", "--format=%cI", "HEAD"]);
  const ms = iso ? Date.parse(iso) : Number.NaN;
  return Number.isFinite(ms) ? ms : Date.now();
}

function inspectArchive(version, sha, referenceMs) {
  const bundle = join(ADLO_ROOT, "target", "release", "bundle", "nsis");
  const local = join(REPO_ROOT, ".release", "local", `v${version}`);
  const artifacts = [
    join(bundle, `Adlo_${version}_x64-setup.exe`),
    join(bundle, `Adlo_${version}_x64-setup.exe.sig`),
    local,
  ]
    .filter((path) => existsSync(path))
    .map((path) => ({ path: relative(REPO_ROOT, path), mtimeMs: statSync(path).mtimeMs }));
  const { stale } = classifyArtifactFreshness(artifacts, referenceMs);
  if (!version || !sha) {
    return {
      exists: false,
      staleArtifactPaths: stale,
      artifacts: artifacts.map((a) => a.path),
      archiveDir: null,
    };
  }
  const archiveDir = planArchivePath({
    archiveRoot: resolveArchiveRoot(process.env),
    version,
    sha,
  });
  return {
    exists: existsSync(archiveDir),
    staleArtifactPaths: stale,
    artifacts: artifacts.map((artifact) => artifact.path),
    archiveDir,
  };
}

/**
 * tag 指向的树里的应用版本号。发布后 HEAD 领先 tag 是常态，只有这里对不上才是真漂移。
 */
function tagTreeVersion(name) {
  const raw = git(["show", `${name}:adlo/src-tauri/tauri.conf.json`]);
  if (!raw) return null;
  try {
    const parsed = JSON.parse(raw);
    return typeof parsed.version === "string" ? parsed.version : null;
  } catch {
    return null;
  }
}

function parseManifestText(raw) {
  if (!raw) return { version: null, error: "release/latest.json missing" };
  try {
    const parsed = JSON.parse(raw);
    const version = typeof parsed.version === "string" ? parsed.version : null;
    return { version, error: version ? null : "version field missing" };
  } catch (error) {
    return { version: null, error: error.message };
  }
}

/**
 * Gitee `main` 上的 `release/latest.json` 版本：清单是否落后的真源。
 * 先 fetch 到 FETCH_HEAD（不移动本地分支），失败时退回本地已有 `gitee/main` 引用。
 */
function inspectPublishedManifest() {
  const fetched = spawnSync("git", ["fetch", "--no-tags", "--quiet", "gitee", "main"], {
    cwd: REPO_ROOT,
    encoding: "utf8",
    timeout: 30_000,
  });
  const refs = [];
  if (fetched.status === 0) refs.push("FETCH_HEAD");
  refs.push("gitee/main");
  let lastError = "run `git fetch gitee` first";
  for (const ref of refs) {
    const raw = git(["show", `${ref}:release/latest.json`]);
    if (!raw) {
      lastError = `cannot read ${ref}:release/latest.json`;
      continue;
    }
    const parsed = parseManifestText(raw);
    if (parsed.version) return parsed;
    lastError = parsed.error;
  }
  return { version: null, error: lastError };
}

function inspectTag(version) {
  const name = `v${version}`;
  const head = git(["rev-parse", "HEAD"]);
  if (!version || !head) return null;
  return {
    name,
    head,
    treeVersion: tagTreeVersion(name),
    local: git(["rev-list", "-n", "1", name]),
    origin: remoteTagSha("origin", name),
    gitee: remoteTagSha("gitee", name),
  };
}

/**
 * 读取远程 tag 指向的 commit。
 *
 * 网络抖动时 `ls-remote` 会瞬时失败（2026-12-14 实测：刚发布完的 preflight 报
 * `tag.origin: null`，同一刻手工 `git ls-remote` 能查到）。这种假阴性会让人以为
 * 「远端缺 tag」而走删除重建 tag 的破坏性分支，所以失败时重试一次。
 */
function remoteTagSha(remote, tag, attempts = 2) {
  for (let attempt = 1; attempt <= attempts; attempt += 1) {
    const result = spawnSync("git", ["ls-remote", "--tags", remote, `refs/tags/${tag}`], {
      cwd: REPO_ROOT,
      encoding: "utf8",
      timeout: 30_000,
    });
    if (result.status !== 0) continue;
    const lines = (result.stdout ?? "")
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean);
    const shaFor = (suffix) => {
      const line = lines.find((candidate) => candidate.endsWith(`refs/tags/${tag}${suffix}`));
      return line ? line.split(/\s+/)[0] : null;
    };
    // annotated tag 的 peeled 行（`^{}`）才是提交，优先用它。
    return shaFor("^{}") ?? shaFor("");
  }
  return null;
}

function inspectUpdaterPubkey() {
  try {
    const pubkey = JSON.parse(readFileSync(TAURI_CONF, "utf8")).plugins?.updater?.pubkey;
    if (!pubkey) return { ok: false, keyId: null, error: "plugins.updater.pubkey is missing" };
    return decodeUpdaterPubkey(pubkey);
  } catch (error) {
    return { ok: false, keyId: null, error: `tauri.conf.json unreadable: ${error.message}` };
  }
}

/** 签名 key 路径：内容注入写临时 key 文件，显式路径优先，最后回落到用户默认 key。 */
function signingKeyPath(workDir) {
  if (process.env.TAURI_SIGNING_PRIVATE_KEY) {
    const keyPath = join(workDir, "adlo.key");
    writeFileSync(keyPath, process.env.TAURI_SIGNING_PRIVATE_KEY);
    return keyPath;
  }
  if (process.env.TAURI_SIGNING_PRIVATE_KEY_PATH) {
    return process.env.TAURI_SIGNING_PRIVATE_KEY_PATH;
  }
  return process.env.USERPROFILE ? join(process.env.USERPROFILE, ".tauri", "adlo.key") : null;
}

function firstLine(text) {
  const line =
    String(text ?? "")
      .split(/\r?\n/)
      .find((candidate) => candidate.trim() !== "") ?? "";
  return line.trim().slice(0, 200);
}

/** 用真实密钥试签一段文本，让密码错误或 key 损坏在构建前暴露。 */
function testSign(keyPath, password) {
  if (!keyPath || !existsSync(keyPath)) {
    // 不打印路径：路径可能来自环境变量的敏感注入。
    return { ok: false, error: "signing key file not found" };
  }
  const dir = mkdtempSync(join(tmpdir(), "adl-preflight-sign-"));
  try {
    const messagePath = join(dir, "message.txt");
    writeFileSync(messagePath, `adlo preflight ${new Date().toISOString()}\n`, "utf8");
    const result = spawnSync("cargo", ["tauri", "signer", "sign", "-f", keyPath, messagePath], {
      cwd: ADLO_ROOT,
      env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password ?? "" },
      encoding: "utf8",
      timeout: 120_000,
    });
    if (result.status === 0) return { ok: true, error: null };
    const detail =
      firstLine(result.stderr) ||
      firstLine(result.stdout) ||
      result.error?.message ||
      `signer exited with code ${result.status}`;
    return { ok: false, error: detail.slice(0, 200) };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

async function main() {
  const mode = parsePreflightMode(process.argv.slice(2));
  const local = mode === "local";
  const versions = inspectVersions(REPO_ROOT);
  const password = resolvePasswordConflict(
    process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "",
    userEnvironment("TAURI_SIGNING_PRIVATE_KEY_PASSWORD"),
  );
  const signing = resolveSigningConfig(
    { ...process.env, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password.password ?? "" },
    process.env.USERPROFILE,
  );
  const gitState = inspectGit();
  const disk = inspectDisk();
  const archive = inspectArchive(
    versions.versions.tauri,
    gitState.head,
    referenceCommitMs(versions.versions.tauri),
  );
  // 本地测试包模式跳过所有只对正式发布有意义的远端检查（gh/Gitee 凭据、远端 tag、
  // 发布端点探测与 Gitee 清单拉取），离线也能给出干净的预检结果。
  const network =
    local || process.env.ADL_PREFLIGHT_SKIP_NETWORK === "1"
      ? undefined
      : await probeReleaseEndpoints();

  const workDir = mkdtempSync(join(tmpdir(), "adl-preflight-key-"));
  let report;
  try {
    report = collectPreflight({
      mode,
      versions,
      signing: {
        ...signing,
        pubkey: inspectUpdaterPubkey(),
        testSign: testSign(signingKeyPath(workDir), password.password),
        passwordConflict: password.conflict,
      },
      git: gitState,
      disk,
      archive,
      tag: local ? null : inspectTag(versions.versions.tauri),
      gh: local ? undefined : inspectGh(),
      manifest: inspectManifestVersion(REPO_ROOT),
      publishedManifest: local ? undefined : inspectPublishedManifest(),
      network,
    });
  } finally {
    rmSync(workDir, { recursive: true, force: true });
  }
  console.log(JSON.stringify(report, null, 2));
  if (!report.ok) process.exit(1);
}

const isMain =
  process.argv[1] && resolve(process.argv[1]) === resolve(fileURLToPath(import.meta.url));
if (isMain) {
  let mode;
  try {
    mode = parsePreflightMode(process.argv.slice(2));
  } catch (error) {
    console.error(`[release-preflight] ${error.message}`);
    process.exit(1);
  }
  if (mode !== "local") {
    // 只有正式发版模式会做 Node fetch 探测，才需要代理环境变量重执行。
    const proxy = ensureNodeProxy({ repoRoot: REPO_ROOT, env: process.env, argv: process.argv });
    if (proxy.reexec) {
      process.exit(proxy.status);
    }
  }
  main().catch((error) => {
    console.error(`[release-preflight] ${error.message}`);
    process.exit(1);
  });
}
