import { existsSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"));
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

export function collectPreflight({ versions, signing, git, disk, archive, tag, gh }) {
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
  if (git.dirty) blockers.push("working tree is dirty");
  if (!git.remotes?.origin) blockers.push("missing origin remote");
  if (!git.remotes?.gitee) blockers.push("missing gitee remote");
  if (gh) {
    if (gh.authenticated !== true) {
      blockers.push(
        "gh is not authenticated (run `gh auth login`; behind a proxy set HTTPS_PROXY)",
      );
    }
    if (gh.giteeToken !== true) blockers.push("GITEE_TOKEN is not set");
  }
  if (disk.freeBytes < disk.minBytes) {
    blockers.push(
      `disk free ${disk.freeBytes} bytes is below required ${disk.minBytes} ` +
        "(reclaim: `pnpm --dir adlo run worktree:disk` then `-- --only <slot> --clean`; " +
        "dev-only, in adlo/: `pwsh -NoProfile -File .cargo/clean-target.ps1`)",
    );
  }
  if (archive.exists) blockers.push("archive target already exists");
  if (archive.oldArtifacts > 0) {
    warnings.push(`${archive.oldArtifacts} old artifact(s) will be backed up before local build`);
  }
  if (tag) {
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
    blockers,
    warnings,
    versions,
    signing,
    git,
    disk,
    archive,
    tag: tag ?? null,
    gh: gh ?? null,
  };
}

export function resolveArchiveRoot(env) {
  return env.ADLO_BUILD_ARCHIVE_ROOT || resolve("E:/AI-DIGITAL-LIFE/Adlo-builds");
}
