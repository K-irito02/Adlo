import fs from "node:fs";
import os from "node:os";
import path from "node:path";

/**
 * 技能树文件 digest 的本地缓存（跨 CLI 调用复用）。
 *
 * 指纹 = 绝对路径 + size + mtime + ctime：只有三者全部匹配才复用 digest，
 * 任一变化都回落到重新读文件计算。只持久化本次运行 touch 过的条目，避免
 * 陈旧路径无限累积；读写失败/文件损坏时静默回退为无缓存（不阻断门禁）。
 *
 * `persist: false` 时只有进程内记忆（测试用，不落盘）。
 */
const CACHE_VERSION = 1;

function isEntry(value) {
  return (
    value !== null &&
    typeof value === "object" &&
    typeof value.s === "number" &&
    typeof value.m === "number" &&
    typeof value.c === "number" &&
    typeof value.d === "string"
  );
}

export function createDigestCache(options = {}) {
  const persist = options.persist !== false;
  const cachePath = persist
    ? path.resolve(
        options.cachePath ??
          process.env.ADL_SKILLS_DIGEST_CACHE ??
          path.join(os.tmpdir(), "adlo-skills-digest-cache.json"),
      )
    : null;
  const entries = new Map();
  const touched = new Set();

  if (persist) {
    try {
      const raw = JSON.parse(fs.readFileSync(cachePath, "utf8"));
      if (raw?.version === CACHE_VERSION && raw.entries && typeof raw.entries === "object") {
        for (const [key, value] of Object.entries(raw.entries)) {
          if (isEntry(value)) entries.set(key, value);
        }
      }
    } catch {
      // 首次运行 / 损坏 / 不可读：当作空缓存。
    }
  }

  const keyOf = (fullPath) => path.resolve(String(fullPath));

  return {
    lookup(fullPath, stat) {
      const key = keyOf(fullPath);
      const entry = entries.get(key);
      if (!entry || entry.s !== stat.size || entry.m !== stat.mtimeMs || entry.c !== stat.ctimeMs) {
        return null;
      }
      touched.add(key);
      return entry.d;
    },
    remember(fullPath, stat, digest) {
      const key = keyOf(fullPath);
      entries.set(key, { s: stat.size, m: stat.mtimeMs, c: stat.ctimeMs, d: digest });
      touched.add(key);
    },
    flush() {
      if (!persist) return;
      const output = { version: CACHE_VERSION, entries: {} };
      for (const key of touched) {
        const entry = entries.get(key);
        if (entry) output.entries[key] = entry;
      }
      const tempPath = `${cachePath}.${process.pid}.tmp`;
      try {
        fs.writeFileSync(tempPath, JSON.stringify(output), "utf8");
        fs.renameSync(tempPath, cachePath);
      } catch {
        try {
          fs.rmSync(tempPath, { force: true });
        } catch {
          // 清理失败不改变门禁结果；下次写入会覆盖。
        }
      }
    },
  };
}
