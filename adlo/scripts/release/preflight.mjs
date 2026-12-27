import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
}

/** 比较 `X.Y.Z` 版本号；返回 -1 / 0 / 1。 */
export function compareVersions(left, right) {
  const parse = (value) =>
    String(value ?? "")
      .trim()
      .split(".")
      .map((part) => Number.parseInt(part, 10));
  const a = parse(left);
  const b = parse(right);
  const length = Math.max(a.length, b.length);
  for (let index = 0; index < length; index += 1) {
    const av = Number.isFinite(a[index]) ? a[index] : 0;
    const bv = Number.isFinite(b[index]) ? b[index] : 0;
    if (av !== bv) return av < bv ? -1 : 1;
  }
  return 0;
}

export function inspectVersions(root) {
  const files = {
    tauri: join(root, "adlo/src-tauri/tauri.conf.json"),
    adlo: join(root, "adlo/package.json"),
    frontend: join(root, "adlo/frontend/package.json"),
  };
  const versions = {};
  const errors = [];
  for (const [name, path] of Object.entries(files)) {
    try {
      versions[name] = readJson(path).version;
      if (typeof versions[name] !== "string") {
        errors.push(`${name} version missing`);
      }
    } catch (error) {
      errors.push(`${name} version unreadable: ${error.message}`);
    }
  }
  const values = Object.values(versions).filter(Boolean);
  if (errors.length === 0 && new Set(values).size !== 1) {
    errors.push("version mismatch across tauri.conf / package.json files");
  }
  return { ok: errors.length === 0, versions, errors };
}

/**
 * 仓库里那份 `release/latest.json` 的版本号。
 *
 * 为什么（2026-12-13 retro，发 v0.1.5 时实测）：`release:publish` 只把新清单提交到
 * Gitee，本地 main 因此落后一版（tag 提交里的清单仍是旧版本）。旧清单留在本地时，
 * 推送会覆盖 `raw/main/release/latest.json`，把更新源降级到上一版，而
 * `release:verify` 只读线上文件、看不出来。
 *
 * 2026-12-17 实测修订：旧实现用「本地清单版本 == 应用版本」钉住；版本号 bump 后
 * 本地清单仍停在上一个已发布版本，等 publish 才更新，该等式在正常发版中途误报。
 * 现改为与 Gitee `main` 上的清单比较：本地 < 远端才阻断（未合并旧清单），
 * 本地 == 远端正常，本地 > 远端只是提示 publish 会刷新。
 */
export function inspectManifestVersion(root) {
  try {
    const parsed = readJson(join(root, "release/latest.json"));
    const version = typeof parsed.version === "string" ? parsed.version : null;
    return { version, error: version ? null : "version field missing" };
  } catch (error) {
    return { version: null, error: error.message };
  }
}

export const RELEASE_NETWORK_ENDPOINTS = [
  {
    name: "github manifest",
    url: "https://github.com/K-irito02/Adlo/releases/latest/download/latest.json",
  },
  {
    name: "gitee manifest",
    url: "https://gitee.com/K_irito/Adlo/raw/main/release/latest.json",
  },
];

/**
 * 用与 `release:verify` 相同的 Node fetch 路径探测发布端点是否可达。
 * 任意 HTTP 状态码都算可达（404/401 也证明 TLS/代理/路由正常）；只有网络层异常才算失败。
 */
export async function probeReleaseEndpoints({
  endpoints = RELEASE_NETWORK_ENDPOINTS,
  timeoutMs = 8_000,
  fetchImpl = fetch,
} = {}) {
  const results = await Promise.all(
    endpoints.map(async (endpoint) => {
      try {
        const response = await fetchImpl(endpoint.url, {
          redirect: "follow",
          signal: AbortSignal.timeout(timeoutMs),
        });
        return {
          name: endpoint.name,
          url: endpoint.url,
          status: response.status,
          ok: true,
          error: null,
        };
      } catch (error) {
        return {
          name: endpoint.name,
          url: endpoint.url,
          status: null,
          ok: false,
          error: error?.cause?.code
            ? `${error.message} (${error.cause.code})`
            : String(error?.message ?? error),
        };
      }
    }),
  );
  const failures = results.filter((result) => !result.ok);
  return { ok: failures.length === 0, results, failures };
}

export function resolveSigningConfig(env, userProfile) {
  const profile = env.USERPROFILE ?? userProfile;
  const defaultKey = profile ? join(profile, ".tauri", "adlo.key") : null;
  let keyConfigured = false;
  let keySource = "missing";
  if (env.TAURI_SIGNING_PRIVATE_KEY) {
    keyConfigured = true;
    keySource = "content";
  } else if (env.TAURI_SIGNING_PRIVATE_KEY_PATH) {
    keyConfigured = existsSync(env.TAURI_SIGNING_PRIVATE_KEY_PATH);
    keySource = keyConfigured ? "explicit-path" : "missing";
  } else if (defaultKey && existsSync(defaultKey)) {
    keyConfigured = true;
    keySource = "default-path";
  }
  return {
    keyConfigured,
    passwordConfigured: Boolean(env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD),
    keySource,
  };
}

/**
 * 把更新器公钥按 base64 解出 UTF-8 文本，校验其中确实有 minisign 的 `RW…` 公钥行。
 * 双重 base64 编码是最常见的配置事故：解码一次只会得到一段 base64 文本，没有 RW 行。
 */
export function decodeUpdaterPubkey(pubkey) {
  if (typeof pubkey !== "string" || pubkey.trim() === "") {
    return { ok: false, keyId: null, error: "pubkey is empty" };
  }
  const compact = pubkey.replace(/\s+/g, "");
  if (!/^[A-Za-z0-9+/]+={0,2}$/.test(compact)) {
    return { ok: false, keyId: null, error: "pubkey is not valid base64" };
  }
  const text = Buffer.from(compact, "base64").toString("utf8");
  if (!/^RW/m.test(text)) {
    return {
      ok: false,
      keyId: null,
      error: "decoded pubkey has no RW minisign key line (double base64 encoding?)",
    };
  }
  // 注释行里 key id 的写法不完全统一，正则放宽到「key 后面跟一段字母数字」。
  const match = /untrusted comment:[^\n]*?key:?\s*([0-9A-Za-z]+)/i.exec(text);
  return { ok: true, keyId: match ? match[1] : null, error: null };
}

/**
 * 进程环境与 HKCU 里的签名密码可能不一致（`setx` 之后旧 shell 仍带着旧值）。
 * 冲突时以用户环境变量为准并标记冲突，交由调用方在前置校验里阻断。
 */
export function resolvePasswordConflict(envPassword, userPassword) {
  const envValue = typeof envPassword === "string" && envPassword !== "" ? envPassword : null;
  const userValue = typeof userPassword === "string" && userPassword !== "" ? userPassword : null;
  if (envValue && userValue) {
    if (envValue === userValue) {
      return { password: envValue, source: "process-env", conflict: false };
    }
    return { password: userValue, source: "user-env", conflict: true };
  }
  if (envValue) return { password: envValue, source: "process-env", conflict: false };
  if (userValue) return { password: userValue, source: "user-env", conflict: false };
  return { password: null, source: "missing", conflict: false };
}

/**
 * 区分「上一次构建遗留的旧产物」与「本次构建刚产出的产物」。
 *
 * 为什么（2026-12-14 retro）：旧实现只看同版本产物是否存在，构建完再跑 preflight 时
 * 刚产出的 exe / .sig 也会被报成 old artifact；一条长期常亮的警告会让人习惯性忽略它，
 * 而它正是挡住「.sig 是旧包」的提示。参照时间取 tag 提交时间（没有 tag 时取 HEAD）：
 * 产物 mtime 晚于它，就是本次构建的。
 */
export function classifyArtifactFreshness(artifacts, referenceMs) {
  const stale = [];
  const fresh = [];
  for (const artifact of artifacts ?? []) {
    const mtimeMs = Number(artifact.mtimeMs);
    const isFresh =
      Number.isFinite(referenceMs) && Number.isFinite(mtimeMs) && mtimeMs >= referenceMs;
    (isFresh ? fresh : stale).push(artifact.path);
  }
  return { stale, fresh };
}

/**
 * 解析 preflight 模式。
 *
 * `release`（默认）= 正式发版前检查：含 gh/Gitee 凭据、远端 tag 与发布端点可达性。
 * `local` = 本地测试包检查：只校验本地构建所需条件（版本、签名、分支/干净树、磁盘、
 * 旧产物、清单可读），不碰网络与发布凭据，离线或代理未起时也能通过。
 */
export function parsePreflightMode(args = []) {
  let mode = "release";
  for (const arg of args) {
    if (arg === "--local") mode = "local";
    else if (arg === "--release") mode = "release";
    else throw new Error(`unknown argument: ${arg}`);
  }
  return mode;
}

export function collectPreflight({
  mode = "release",
  versions,
  signing,
  git,
  disk,
  archive,
  tag,
  gh,
  manifest,
  publishedManifest,
  network,
}) {
  const isLocal = mode === "local";
  const blockers = [];
  const warnings = [];
  if (!versions.ok) blockers.push(`version check failed: ${versions.errors.join("; ")}`);
  if (!signing.keyConfigured) blockers.push("signing private key is not configured");
  if (!signing.passwordConfigured) blockers.push("signing password is not configured");
  if (signing.pubkey && !signing.pubkey.ok) {
    blockers.push(`updater pubkey invalid: ${signing.pubkey.error}`);
  }
  if (signing.testSign && !signing.testSign.ok) {
    blockers.push(`signing test failed: ${signing.testSign.error}`);
  }
  if (signing.passwordConflict) {
    blockers.push(
      "TAURI_SIGNING_PRIVATE_KEY_PASSWORD differs between process env and HKCU (stale shell env likely)",
    );
  }
  if (!git.branch || git.branch === "HEAD") blockers.push("Git branch is detached or missing");
  else if (git.branch !== "main") {
    blockers.push(
      `release commands must run in the main worktree on branch "main" ` +
        `(current branch: ${git.branch}); switch to the main worktree and rerun`,
    );
  }
  if (git.isMainWorktree === false) {
    blockers.push(
      `release commands must run in the main worktree on branch "main" ` +
        `(current worktree is not ${git.mainWorktree ?? "the main worktree"}); ` +
        "switch to the main worktree and rerun",
    );
  }
  if (git.dirty) blockers.push("working tree is dirty");
  if (!git.remotes?.origin) blockers.push("missing origin remote");
  if (!git.remotes?.gitee) blockers.push("missing gitee remote");
  if (!isLocal && gh) {
    if (gh.authenticated !== true) {
      blockers.push(
        "gh is not authenticated (run `gh auth login`; behind a proxy set HTTPS_PROXY)",
      );
    }
    if (gh.giteeToken !== true) blockers.push("GITEE_TOKEN is not set");
  }
  if (!isLocal && network && !network.ok) {
    const detail = network.failures
      .map((failure) => `${failure.name}: ${failure.error ?? "unreachable"}`)
      .join("; ");
    blockers.push(
      `Node fetch cannot reach release endpoints (${detail}); ` +
        "configure git http.proxy or set HTTPS_PROXY / HTTP_PROXY (scripts set NODE_USE_ENV_PROXY=1 automatically)",
    );
  }
  if (disk.freeBytes < disk.minBytes) {
    blockers.push(
      `disk free ${disk.freeBytes} bytes is below required ${disk.minBytes} ` +
        "(reclaim: `pnpm --dir adlo run worktree:disk` then `-- --only <slot> --clean`; " +
        "dev-only, in adlo/: `pwsh -NoProfile -File .cargo/clean-target.ps1`)",
    );
  }
  if (archive.exists) blockers.push("archive target already exists");
  const staleArtifacts = archive.staleArtifactPaths ?? [];
  if (staleArtifacts.length > 0) {
    warnings.push(
      `${staleArtifacts.length} stale artifact(s) from an earlier build: ` +
        `${staleArtifacts.join(", ")} — move them aside so the signature and bundle are ` +
        "this build's",
    );
  }
  if (manifest) {
    if (!manifest.version) {
      blockers.push(`release/latest.json unreadable: ${manifest.error ?? "unknown error"}`);
    } else if (!isLocal && publishedManifest?.version) {
      const drift = compareVersions(manifest.version, publishedManifest.version);
      if (drift < 0) {
        blockers.push(
          `release/latest.json says ${manifest.version} but Gitee main says ${publishedManifest.version} ` +
            "(the Gitee manifest commit is not merged locally; run " +
            "`git fetch gitee && git merge gitee/main` — pushing the stale manifest would " +
            "downgrade the Gitee update source)",
        );
      } else if (drift > 0) {
        warnings.push(
          `release/latest.json says ${manifest.version}, ahead of Gitee main ` +
            `${publishedManifest.version}; publish will update the Gitee manifest`,
        );
      }
    } else if (!isLocal && publishedManifest?.error) {
      warnings.push(
        `could not verify release/latest.json against Gitee main: ${publishedManifest.error}`,
      );
    }
  }
  if (!isLocal && tag) {
    const currentVersion = versions.versions?.tauri ?? null;
    if (!tag.local && !tag.origin && !tag.gitee) {
      warnings.push(`tag ${tag.name} does not exist yet`);
    }
    // 发布完成后 HEAD 通常领先该 tag，这不算漂移；只有 tag 指向的树里版本号对不上才是真漂移。
    if (tag.local && tag.treeVersion && currentVersion && tag.treeVersion !== currentVersion) {
      warnings.push(
        `tag ${tag.name} points at a tree with version ${tag.treeVersion}, expected ${currentVersion}`,
      );
    }
    for (const remote of ["origin", "gitee"]) {
      const sha = tag[remote];
      if (tag.local && sha && sha !== tag.local) {
        warnings.push(
          `remote tag ${tag.name} on ${remote} points to ${sha}, local tag points to ${tag.local}`,
        );
      }
    }
  }
  return {
    ok: blockers.length === 0,
    mode,
    blockers,
    warnings,
    versions,
    signing,
    git,
    disk,
    archive,
    tag: tag ?? null,
    gh: gh ?? null,
    network: network ?? null,
  };
}

export function resolveArchiveRoot(env) {
  return env.ADLO_BUILD_ARCHIVE_ROOT || resolve("E:/AI-DIGITAL-LIFE/Adlo-builds");
}
