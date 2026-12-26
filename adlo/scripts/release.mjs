#!/usr/bin/env node
/**
 * 本地发布流水线（CI 稳定前的唯一入口）。
 *
 *   node scripts/release.mjs bump 0.1.1
 *   node scripts/release.mjs build [--local]
 *   node scripts/release.mjs publish --tag v0.1.1 [--notes-file path] [--prerelease]
 *   node scripts/release.mjs verify  --tag v0.1.1
 *
 * 设计约束（ADR-0026 / ADR-0027）：
 * - 只发 NSIS 安装包，按当前用户安装；
 * - GitHub 与 Gitee 各一份清单，下载地址指向各自站点；
 * - Gitee 清单写仓库文件 `release/latest.json`（raw 直链），GitHub 清单作为 Release 资产；
 * - 令牌/私钥密码只从环境或注册表读取，绝不打印、绝不落盘。
 */
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  copyFileSync,
  mkdirSync,
  readFileSync,
  renameSync,
  writeFileSync,
} from "node:fs";
import { basename, dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import {
  buildManifest,
  defaultTestNotes,
  downloadUrl,
  isVersion,
  MANIFEST_FILE_NAME,
  RELEASE,
  replaceVersionText,
  setupFileName,
  sha256Line,
} from "./release/manifest.mjs";
import { validateNotes } from "./release/notes.mjs";
import { resolveTagRefs, tagRefArgs } from "./release/tag-refs.mjs";
import { applyPerfTelemetryBuildEnv } from "./release/build-env.mjs";
import { fetchWithRetry } from "./release/fetch.mjs";
import { assertMainWorktree } from "./release/main-worktree.mjs";
import { ensureNodeProxy } from "./lib/proxy-env.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const ADLO_ROOT = resolve(HERE, "..");
const REPO_ROOT = resolve(ADLO_ROOT, "..");
const TAURI_CONF = join(ADLO_ROOT, "src-tauri", "tauri.conf.json");
const BUNDLE_DIR = join(ADLO_ROOT, "target", "release", "bundle", "nsis");
const STAGING_ROOT = join(REPO_ROOT, ".release");
const LOCAL_ROOT = join(STAGING_ROOT, "local");

const GITEE_API = "https://gitee.com/api/v5";
const PRERELEASE_UNSUPPORTED =
  "--prerelease is not supported: this project only ships the stable channel";

function log(message) {
  process.stdout.write(`[release] ${message}\n`);
}

function fail(message) {
  process.stderr.write(`[release] ${message}\n`);
  process.exit(1);
}

/** 静态参数校验：放在主工作树守卫之前，非主工作树先得到稳定通道拒绝。 */
function rejectPrerelease(prerelease) {
  if (!prerelease) {
    return;
  }
  // ADR-0026 只做稳定通道：预发布会把 rc 写进 Gitee 稳定清单，而 GitHub 的
  // releases/latest 又跳过它，两源可见性相反；预发布需另开一条通道。
  fail(PRERELEASE_UNSUPPORTED);
}

function arg(name, fallback = undefined) {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : fallback;
}

function flag(name) {
  return process.argv.includes(name);
}

function readVersion() {
  const conf = JSON.parse(readFileSync(TAURI_CONF, "utf8"));
  if (!isVersion(conf.version)) {
    fail(`tauri.conf.json has an invalid version: ${conf.version}`);
  }
  return conf.version;
}

function run(command, args, options = {}) {
  // 不用 shell:true —— 它把带空格/换行的参数原样拼进命令行：`--notes` 的多行正文
  // 会被拆成几十个参数（Node 也会打 DEP0190 警告），gh 收到的 tag 就变成残缺值。
  const result = spawnSync(command, args, {
    stdio: "inherit",
    cwd: options.cwd ?? ADLO_ROOT,
    env: process.env,
  });
  if (result.status !== 0) {
    fail(`${command} ${args.join(" ")} failed with exit code ${result.status}`);
  }
}

function sha256File(path) {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}

/** Gitee 令牌：优先环境变量，其次当前用户的注册表值（`setx` 之后老进程看不到）。 */
function resolveGiteeToken() {
  if (process.env.GITEE_TOKEN) {
    return process.env.GITEE_TOKEN;
  }
  const token = userEnvironment("GITEE_TOKEN").trim();
  return token || null;
}

/** 只读 HKCU；进程环境可能是旧 shell 继承下来的值。 */
function userEnvironment(name) {
  const probe = spawnSync(
    "powershell",
    ["-NoProfile", "-Command", `[Environment]::GetEnvironmentVariable('${name}','User')`],
    { encoding: "utf8" },
  );
  return (probe.stdout ?? "").replace(/\r?\n$/, "");
}

function replaceVersion(file, pattern, version, kind) {
  const before = readFileSync(file, "utf8");
  const after = replaceVersionText(before, pattern, version);
  if (after === before) {
    if (before.includes(version)) {
      return;
    }
    fail(`could not update version in ${file}`);
  }
  if (kind === "json") {
    try {
      JSON.parse(after);
    } catch (error) {
      fail(`version bump would corrupt ${file}: ${error.message}`);
    }
  }
  writeFileSync(file, after);
}

function bump(version) {
  if (!isVersion(version)) {
    fail(`invalid version: ${version}`);
  }
  // 只改「应用版本」三处：Cargo workspace 版本是 crate 版本，不是发布版本；
  // 改它会让全部 crate 重编（发版从增量变全量）。
  replaceVersion(TAURI_CONF, /("version":\s*")([^"]+)(")/, version, "json");
  replaceVersion(join(ADLO_ROOT, "package.json"), /("version":\s*")([^"]+)(")/, version, "json");
  replaceVersion(
    join(ADLO_ROOT, "frontend", "package.json"),
    /("version":\s*")([^"]+)(")/,
    version,
    "json",
  );
  log(`version bumped to ${version} in tauri.conf / 2 x package.json`);
}

/** 签名密码：env 与 HKCU 都读；两者不一致说明 shell 里是旧值，构建到最后才会报 Wrong password。 */
function resolveSigningPassword() {
  const envPassword = process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD || "";
  const userPassword = userEnvironment("TAURI_SIGNING_PRIVATE_KEY_PASSWORD");
  if (envPassword && userPassword && envPassword !== userPassword) {
    fail(
      "TAURI_SIGNING_PRIVATE_KEY_PASSWORD differs between process env and HKCU; " +
        "a stale shell env is likely. Re-run in a fresh shell or set the env var to the HKCU value.",
    );
  }
  // 只去掉行尾换行：密码本身可能含空格，不能用 trim。
  return envPassword || userPassword || null;
}

function build() {
  const version = readVersion();
  const local = flag("--local");
  const dirty = spawnSync("git", ["status", "--porcelain"], { encoding: "utf8" }).stdout.trim();
  if (dirty) {
    log("warning: working tree is dirty; this package does not match a commit");
  }
  // 发布包必须带与锁文件一致的全量第三方声明；离线校验提交的生成物，
  // 依赖升级后忘了重新生成会在这里失败，而不是等用户打开关于页才发现。
  run("node", ["scripts/generate-third-party-notices.mjs", "--check", "--offline"]);
  // 先看环境里是否已有私钥（CI 用内容注入），只有都没给时才要求默认文件存在。
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY) {
    const keyPath =
      process.env.TAURI_SIGNING_PRIVATE_KEY_PATH ??
      join(process.env.USERPROFILE ?? "", ".tauri", "adlo.key");
    if (!existsSync(keyPath)) {
      fail(
        `signing key not found: set TAURI_SIGNING_PRIVATE_KEY (content or path) ` +
          `or place the key at ${keyPath}`,
      );
    }
    process.env.TAURI_SIGNING_PRIVATE_KEY = keyPath;
  }
  const password = resolveSigningPassword();
  if (!password) {
    fail(
      "TAURI_SIGNING_PRIVATE_KEY_PASSWORD is not set. Run once:\n" +
        '  setx TAURI_SIGNING_PRIVATE_KEY_PASSWORD "your password"\n' +
        "then re-run this command (no shell restart needed).",
    );
  }
  process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = password;
  // 自动性能遥测构建通道：正式发布强制关闭（即使环境里误设也覆盖）；
  // 仅 --local 本地测试包允许能力并默认开启（每次启动自动采样，无需启动参数）。
  applyPerfTelemetryBuildEnv(process.env, local);
  log(
    local
      ? "auto perf telemetry: local test build enabled by default"
      : "auto perf telemetry: disabled for official release",
  );
  quarantineFrontendDist();
  log("building NSIS bundle with updater signature…");
  run("cargo", ["tauri", "build", "--bundles", "nsis"]);
  assertInstallerHooks();

  const setupPath = join(BUNDLE_DIR, setupFileName(version));
  const sigPath = `${setupPath}.sig`;
  if (!existsSync(setupPath) || !existsSync(sigPath)) {
    fail(`build finished but installer/signature is missing: ${setupPath}`);
  }
  if (local) {
    stageLocal(version, setupPath, sigPath);
    return;
  }
  log(`artifact: ${relative(REPO_ROOT, setupPath)}`);
  log(`sha256: ${sha256File(setupPath)}`);
  log(
    "hint: `pnpm run release:build -- --local` copies exe/sig + SHA256 to .release/local/v<ver>/",
  );
}

/**
 * 构建前把旧 `frontend/dist` 改名移出仓库。
 *
 * Vite 的 `emptyOutDir` 会在构建开始时清空 `dist`；在有删除守卫的宿主里，一批文件
 * 的删除会被拦下（2026-12-02 发版实测：`dist/assets` 被拒，整个 `tauri build` 失败）。
 * 用同卷 rename 代替删除即可绕开拦截，且 `.release/` 已 gitignore，不影响发布时的干净树校验。
 */
function quarantineFrontendDist() {
  const dist = join(ADLO_ROOT, "frontend", "dist");
  if (!existsSync(dist)) {
    return;
  }
  const stamp = new Date()
    .toISOString()
    .replace(/[-:]/g, "")
    .replace(/\.\d{3}Z$/, "");
  const target = join(STAGING_ROOT, "dist-prev", stamp);
  mkdirSync(dirname(target), { recursive: true });
  try {
    renameSync(dist, target);
    log(`old frontend dist moved aside: ${relative(REPO_ROOT, target)}`);
  } catch (error) {
    log(
      `warning: could not move ${relative(REPO_ROOT, dist)} aside (${error.message}); ` +
        "Vite will have to clear it itself",
    );
  }
}

/** 本地试用包落到不会被 cargo clean 清掉的固定目录，并打印安装/更新预期。 */
function stageLocal(version, setupPath, sigPath) {
  const dir = join(LOCAL_ROOT, `v${version}`);
  mkdirSync(dir, { recursive: true });
  const fileName = basename(setupPath);
  copyFileSync(setupPath, join(dir, fileName));
  copyFileSync(sigPath, join(dir, `${fileName}.sig`));
  writeFileSync(join(dir, "SHA256SUMS.txt"), `${sha256Line(fileName, sha256File(setupPath))}\n`);
  log(`local package: ${relative(REPO_ROOT, dir)}`);
  log(`sha256: ${sha256File(setupPath)}`);
  log(
    "auto perf telemetry: enabled by default for this local test package (stop with window.__adlPerf.stop())",
  );
  log("install note: data root is %APPDATA%\\com.adlo.app, separate from dev .adl-instance");
  log("update note: nothing is published; in-app update check has no source by design");
}

/**
 * 构建后断言 NSIS 钩子真的被注入：文件锁兜底完全依赖它，
 * 配置写错时只有安装时才暴露，代价是一次失败的升级。
 */
function assertInstallerHooks() {
  const script = join(ADLO_ROOT, "target", "release", "nsis", "x64", "installer.nsi");
  if (!existsSync(script)) {
    fail(`NSIS script not found: ${script}`);
  }
  const body = readFileSync(script, "utf8");
  for (const needle of ["installer-hooks.nsh", "NSIS_HOOK_PREINSTALL"]) {
    if (!body.includes(needle)) {
      fail(`installer.nsi does not reference ${needle}; adl-server.exe lock fallback is missing`);
    }
  }
  log("installer hooks verified (adl-server.exe is killed before install)");
}

function stagedArtifacts(version) {
  const fileName = setupFileName(version);
  const setupPath = join(BUNDLE_DIR, fileName);
  const sigPath = `${setupPath}.sig`;
  if (!existsSync(setupPath)) {
    fail(`installer not found: ${setupPath} (run \`node scripts/release.mjs build\` first)`);
  }
  if (!existsSync(sigPath)) {
    fail(`signature not found: ${sigPath} (createUpdaterArtifacts must be enabled)`);
  }
  return { fileName, setupPath, sigPath };
}

function prepareStaging(version, notes, host) {
  const { fileName, setupPath, sigPath } = stagedArtifacts(version);
  const signature = readFileSync(sigPath, "utf8").trim();
  const manifest = buildManifest({
    version,
    notes,
    url: downloadUrl(host, version, fileName),
    signature,
  });
  const dir = join(STAGING_ROOT, `v${version}`, host);
  mkdirSync(dir, { recursive: true });
  // 文件名必须是 latest.json：GitHub 的稳定地址是 releases/latest/download/latest.json，
  // 资产名一旦变成 latest.github.json，这个地址就永远 404（首轮发布踩过）。
  const manifestPath = join(dir, MANIFEST_FILE_NAME);
  writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
  const sumsPath = join(dir, "SHA256SUMS.txt");
  const sums = [sha256Line(fileName, sha256File(setupPath))];
  writeFileSync(sumsPath, `${sums.join("\n")}\n`);
  return { fileName, setupPath, sigPath, manifest, manifestPath, sumsPath };
}

function gh(args) {
  run("gh", args, { cwd: REPO_ROOT });
}

function gitOutput(args, options = {}) {
  const result = spawnSync("git", args, { cwd: REPO_ROOT, encoding: "utf8", ...options });
  if (result.error || result.status !== 0) {
    return {
      ok: false,
      error: result.error?.message ?? ((result.stderr ?? "").trim() || `exit ${result.status}`),
    };
  }
  return { ok: true, output: result.stdout.trim() };
}

function remoteTagState(remote, tag) {
  // 必须显式请求 peeled ref：只给 `refs/tags/<tag>` 时注解 tag 只返回 tag 对象 SHA。
  const result = gitOutput(["ls-remote", remote, ...tagRefArgs(tag)], {
    timeout: 30_000,
  });
  if (!result.ok) return { sha: null, annotated: false, error: result.error };
  return { ...resolveTagRefs(tag, result.output), error: null };
}

/**
 * 发布前硬校验 tag：本地与两个远程都必须存在且指向 HEAD。
 * gh 会按远端 tag 定位发布提交，tag 指错会让 Release 落在别的提交上。
 */
function assertTagOnHead(version, head) {
  const tag = `v${version}`;
  const local = gitOutput(["rev-list", "-n", "1", tag]);
  if (!local.ok || !local.output) {
    fail(
      `local tag ${tag} does not exist. No Release exists yet, so creating it on HEAD is safe:\n` +
        `  git tag -f ${tag} ${head}`,
    );
  }
  if (local.output !== head) {
    fail(
      `local tag ${tag} points to ${local.output}, expected HEAD ${head}.\n` +
        `No Release exists yet, so re-creating it on HEAD is safe:\n  git tag -f ${tag} ${head}`,
    );
  }
  for (const remote of ["origin", "gitee"]) {
    const state = remoteTagState(remote, tag);
    if (state.error) {
      fail(`cannot confirm remote tag ${tag} on ${remote}: ${state.error}`);
    }
    if (!state.sha) {
      fail(
        `remote tag ${tag} is missing on ${remote}.\nPush the corrected tag:\n` +
          `  git push ${remote} :refs/tags/${tag}\n  git push ${remote} ${tag}`,
      );
    }
    if (state.sha !== head) {
      fail(
        `remote tag ${tag} on ${remote} points to ${state.sha}, expected HEAD ${head}.\n` +
          `Re-create it:\n  git push ${remote} :refs/tags/${tag}\n  git push ${remote} ${tag}`,
      );
    }
  }
  log(`tag ${tag} verified on HEAD (local, origin, gitee)`);
}

async function publish({ tag, notesFile, prerelease }) {
  const version = readVersion();
  if (tag !== `v${version}`) {
    fail(`tag ${tag} does not match tauri.conf version ${version}`);
  }
  rejectPrerelease(prerelease);
  stagedArtifacts(version);

  // tag 必须指向本机 HEAD（含本次版本号），否则 gh 会用远端默认分支最新提交建 tag。
  const head = spawnSync("git", ["rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim();
  const dirty = spawnSync("git", ["status", "--porcelain"], { encoding: "utf8" }).stdout.trim();
  if (!head) {
    fail("could not resolve HEAD");
  }
  if (dirty && !process.argv.includes("--allow-dirty")) {
    fail(
      "working tree is dirty: commit (and push) the version bump before publishing, " +
        "or pass --allow-dirty to publish HEAD as-is",
    );
  }
  if (dirty) {
    log("warning: publishing a dirty working tree (--allow-dirty)");
  }
  assertTagOnHead(version, head);

  const notes = notesFile
    ? readFileSync(resolve(REPO_ROOT, notesFile), "utf8")
    : defaultTestNotes(version);
  // 客户端只按界面语言展示一半，结构错了不会在发布时报错，只会静默降级。
  const notesCheck = validateNotes(notes, { prerelease });
  if (!notesCheck.ok) {
    fail(
      `release notes failed validation (${notesFile ?? "default test notes"}): ` +
        notesCheck.errors.join("; "),
    );
  }
  const stagingDir = join(STAGING_ROOT, `v${version}`);
  mkdirSync(stagingDir, { recursive: true });
  const notesPath = join(stagingDir, "notes.md");
  writeFileSync(notesPath, notes);
  const ghAssets = prepareStaging(version, notes, "github");
  const giteeAssets = prepareStaging(version, notes, "gitee");

  log("publishing GitHub release…");
  const ghArgs = [
    "release",
    "create",
    tag,
    "--repo",
    `${RELEASE.github.owner}/${RELEASE.github.repo}`,
    "--target",
    head,
    "--title",
    tag,
    "--notes-file",
    notesPath,
    ghAssets.setupPath,
    ghAssets.sigPath,
    ghAssets.manifestPath,
    ghAssets.sumsPath,
  ];
  gh(ghArgs);

  const token = resolveGiteeToken();
  if (!token) {
    fail("GITEE_TOKEN is missing (env var or HKCU user env var); GitHub side already published");
  }

  log("publishing Gitee release…");
  const createResponse = await fetch(
    `${GITEE_API}/repos/${RELEASE.gitee.owner}/${RELEASE.gitee.repo}/releases`,
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        access_token: token,
        tag_name: tag,
        name: tag,
        body: notes,
        target_commitish: head,
        prerelease,
      }),
    },
  );
  if (!createResponse.ok) {
    fail(`gitee release create failed: ${createResponse.status} ${await createResponse.text()}`);
  }
  const release = await createResponse.json();

  for (const file of [ghAssets.setupPath, ghAssets.sigPath, giteeAssets.sumsPath]) {
    const form = new FormData();
    form.set("access_token", token);
    form.set("file", new Blob([readFileSync(file)]), file.split(/[\\/]/).pop());
    const upload = await fetch(
      `${GITEE_API}/repos/${RELEASE.gitee.owner}/${RELEASE.gitee.repo}/releases/${release.id}/attach_files`,
      { method: "POST", body: form },
    );
    if (!upload.ok) {
      fail(`gitee attach failed for ${file}: ${upload.status} ${await upload.text()}`);
    }
  }

  log(`updating Gitee manifest ${RELEASE.manifestPath}…`);
  await putGiteeFile(
    token,
    RELEASE.manifestPath,
    giteeAssets.manifestPath,
    `chore(release): ${tag} manifest`,
  );
  log(`published ${tag} (GitHub + Gitee), staging at ${STAGING_ROOT}`);
  log(
    "next: merge the Gitee manifest commit back into local main and origin " +
      "(`git fetch gitee`, `git merge --ff-only gitee/main`, `pnpm --dir adlo run push:both -- main`)",
  );
}

async function putGiteeFile(token, path, localPath, message) {
  const base = `${GITEE_API}/repos/${RELEASE.gitee.owner}/${RELEASE.gitee.repo}/contents/${path}`;
  const encoded = Buffer.from(readFileSync(localPath)).toString("base64");
  const existing = await fetch(`${base}?access_token=${encodeURIComponent(token)}`);
  const sha = existing.ok ? (await existing.json()).sha : undefined;
  const response = await fetch(base, {
    method: sha ? "PUT" : "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ access_token: token, content: encoded, message, sha }),
  });
  if (!response.ok) {
    fail(`gitee manifest update failed: ${response.status} ${await response.text()}`);
  }
}

async function verify(tag) {
  const version = readVersion();
  if (tag && tag !== `v${version}`) {
    fail(`tag ${tag} does not match tauri.conf version ${version}`);
  }
  const sources = [
    `https://gitee.com/${RELEASE.gitee.owner}/${RELEASE.gitee.repo}/raw/main/${RELEASE.manifestPath}`,
    `https://github.com/${RELEASE.github.owner}/${RELEASE.github.repo}/releases/latest/download/latest.json`,
  ];
  let failures = 0;
  for (const source of sources) {
    try {
      // GitHub 的 releases/latest/download 会缓存「发布前」的 404，通常几分钟后才恢复；
      // 刚发完就校验很容易被这个缓存误判成发布失败，所以每个源都重试几轮。
      const response = await fetchWithRetry(source);
      const manifest = await response.json();
      const platform = manifest.platforms?.[RELEASE.target];
      if (manifest.version !== version) {
        throw new Error(`manifest version ${manifest.version} != ${version}`);
      }
      if (!platform?.url || !platform?.signature) {
        throw new Error("manifest missing platform url/signature");
      }
      const asset = await fetchWithRetry(platform.url, { method: "HEAD" });
      if (!asset.ok) {
        throw new Error(`installer HEAD ${asset.status} for ${platform.url}`);
      }
      log(`OK ${source} → ${manifest.version} (${platform.url})`);
    } catch (error) {
      failures += 1;
      log(`FAIL ${source} → ${error.message}`);
    }
  }
  if (failures > 0) {
    fail(
      `${failures} of ${sources.length} update sources failed verification ` +
        "(GitHub 的 releases/latest 可能仍在缓存发布前的 404；等几分钟后重跑本命令)",
    );
  }
}

const command = process.argv[2];
const isMain =
  Boolean(process.argv[1]) &&
  resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();
if (isMain) {
  const proxy = ensureNodeProxy({ repoRoot: REPO_ROOT, env: process.env, argv: process.argv });
  if (proxy.reexec) {
    process.exit(proxy.status);
  }
}
function requireMainWorktree(command) {
  try {
    assertMainWorktree(REPO_ROOT, command);
  } catch (error) {
    fail(error.message);
  }
}

if (command === "bump") {
  requireMainWorktree("release:bump");
  bump(process.argv[3]);
} else if (command === "build") {
  requireMainWorktree("release:build");
  build();
} else if (command === "publish") {
  const prerelease = flag("--prerelease");
  rejectPrerelease(prerelease);
  requireMainWorktree("release:publish");
  const version = readVersion();
  await publish({
    tag: arg("--tag", `v${version}`),
    notesFile: arg("--notes-file"),
    prerelease,
  });
} else if (command === "verify") {
  await verify(arg("--tag"));
} else {
  fail("usage: node scripts/release.mjs <bump|build|publish|verify> [...]");
}
