import fs from 'node:fs/promises';
import path from 'node:path';

const PERF_WINDOW_MS = 2 * 60 * 60 * 1000;
const PERF_MAX_FILES = 12;
const PERF_MAX_FILE_BYTES = 16 * 1024 * 1024;

function perfWindowStamp(now: Date): string {
  const pad = (value: number) => String(value).padStart(2, '0');
  return (
    `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}` +
    `-${pad(now.getHours())}${pad(now.getMinutes())}${pad(now.getSeconds())}`
  );
}

/**
 * 浏览器预览模式的自动性能遥测（JSONL）：按 2 小时本地时间窗切分，
 * 单文件超 16 MiB 追加 `-pN` 分片，保留最近 PERF_MAX_FILES 个文件（与桌面 Rust PerfLog 同口径）。
 */
export async function appendPerfLog(
  rootPath: string,
  line: string,
  now: Date = new Date(),
): Promise<boolean> {
  try {
    const logDir = path.resolve(rootPath, '.adl-logs');
    await fs.mkdir(logDir, { recursive: true });
    const windowStart = Math.floor(now.getTime() / PERF_WINDOW_MS) * PERF_WINDOW_MS;
    const stamp = perfWindowStamp(new Date(windowStart));
    const payload = line.endsWith('\n') ? line : `${line}\n`;
    const payloadBytes = Buffer.byteLength(payload, 'utf8');
    let part = 0;
    let target = '';
    for (;;) {
      const name = part === 0 ? `perf-logs-${stamp}.jsonl` : `perf-logs-${stamp}-p${part}.jsonl`;
      target = path.join(logDir, name);
      let existing = 0;
      try {
        existing = (await fs.stat(target)).size;
      } catch {
        existing = 0;
      }
      if (existing === 0 || existing + payloadBytes <= PERF_MAX_FILE_BYTES) {
        break;
      }
      part += 1;
    }
    await fs.appendFile(target, payload, 'utf8');

    const entries = await fs.readdir(logDir);
    const files = entries
      .filter((name) => name.startsWith('perf-logs-') && name.endsWith('.jsonl'))
      .map((name) => {
        const rest = name.slice('perf-logs-'.length, -'.jsonl'.length);
        const match = /^(.*)-p(\d+)$/.exec(rest);
        return {
          name,
          base: match ? match[1] : rest,
          part: match ? Number(match[2]) : 0,
        };
      })
      .sort((a, b) => a.base.localeCompare(b.base) || a.part - b.part);
    for (const stale of files.slice(0, Math.max(0, files.length - PERF_MAX_FILES))) {
      await fs.rm(path.join(logDir, stale.name), { force: true });
    }
    return true;
  } catch {
    return false;
  }
}

/** 浏览器模式调试日志文件名（`multi` 另写一份按时间戳的会话文件）。 */
export function browserDebugLogFileNames(
  mode: 'overwrite' | 'append' | 'multi',
  now: Date = new Date(),
): { fixed: string; session: string | null } {
  const fixed = 'debug-logs-browser.txt';
  if (mode !== 'multi') {
    return { fixed, session: null };
  }
  const stamp =
    `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}` +
    `_${String(now.getHours()).padStart(2, '0')}${String(now.getMinutes()).padStart(2, '0')}${String(now.getSeconds()).padStart(2, '0')}`;
  return { fixed, session: `debug-logs-browser-${stamp}.txt` };
}

/**
 * 写入浏览器模式的调试日志到 `<rootPath>/.adl-logs/`。
 *
 * 文件名固定为 `debug-logs-browser*.txt`：Tauri 桌面壳写的是 `debug-logs*.txt`
 * （同为 `<仓库根>/.adl-logs/`），二者若同名会在 `dev:both`（双端并行）下互相
 * 覆盖；按进程/模式分名后互不干扰。
 *
 * `now` 可注入（Closing L7）：默认当前时间；单测传入固定时间可断言会话文件名。
 * 失败返回 `false`（兑现 `Promise<boolean>` 签名），不抛异常。
 * 同秒内两次 `multi` 写入落同一会话文件名（秒级精度），后写覆盖前写。
 */
export async function writeDebugLogs(
  rootPath: string,
  content: string,
  mode: 'overwrite' | 'append' | 'multi' = 'overwrite',
  now: Date = new Date(),
): Promise<boolean> {
  try {
    const logDir = path.resolve(rootPath, '.adl-logs');
    await fs.mkdir(logDir, { recursive: true });

    const { fixed, session } = browserDebugLogFileNames(mode, now);
    const fixedFile = path.join(logDir, fixed);

    switch (mode) {
      case 'overwrite':
        await fs.writeFile(fixedFile, content, 'utf8');
        break;
      case 'append':
        await fs.appendFile(fixedFile, content, 'utf8');
        break;
      case 'multi': {
        // `session` 在 multi 分支恒非空（见 browserDebugLogFileNames）：显式守卫
        // 代替 `as string`，避免未来 mode 联合扩展而此处忘更新时把 null 变成运行时
        // TypeError（Phase 4 F11；编译期即可发现）。
        if (session === null) {
          throw new Error('browserDebugLogFileNames returned no session file for multi mode');
        }
        await fs.writeFile(fixedFile, content, 'utf8');
        await fs.writeFile(path.join(logDir, session), content, 'utf8');
        break;
      }
    }
    return true;
  } catch {
    return false;
  }
}
