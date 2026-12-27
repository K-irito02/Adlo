#!/usr/bin/env node
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

/**
 * Shell 输出目录（OpenCode `<data>/shell/<project>/`）的 `.out` 通常首行是命令，
 * 但空首行/只有 stdout 的输出也存在：找**首个非空行**，能识别为命令才按命令归组
 * （截到首个 ` --` 之前，避免 `--base` 值各成一类）；否则显式标 `(output headline)`，
 * 不让输出文案冒充 shell 命令。
 */
const ANSI_RE = /\u001b\[[0-9;]*m/g;
const UTF8_PREFIX_RE =
  /^chcp 65001 > \$null; \[Console\]::OutputEncoding = \[Text\.UTF8Encoding\]::new\(\$false\); \$OutputEncoding = \[Console\]::OutputEncoding; /;
const COMMAND_WORDS = new Set([
  "node",
  "npm",
  "npx",
  "pnpm",
  "yarn",
  "cargo",
  "rustup",
  "git",
  "gh",
  "rg",
  "python",
  "py",
  "pwsh",
  "powershell",
  "sh",
  "bash",
  "cmd",
  "mkdir",
  "rm",
  "del",
  "cp",
  "mv",
  "ls",
  "dir",
  "cat",
  "type",
  "echo",
  "taskkill",
  "tasklist",
  "diff",
  "xcopy",
  "robocopy",
  "where",
]);

export function looksLikeCommandLine(line) {
  const stripped = String(line).replace(ANSI_RE, "").replace(UTF8_PREFIX_RE, "").trim();
  if (!stripped) return false;
  if (stripped.startsWith("$")) return stripped.slice(1).trim().length > 0;
  if (/^[A-Za-z]:[\\/]/.test(stripped) || /^\.[\\/]/.test(stripped)) return true;
  if (/^[A-Za-z_][A-Za-z0-9_]*=/.test(stripped)) return true;
  const token = stripped.split(/\s+/)[0]?.toLowerCase() ?? "";
  const base = token.replace(/\.(exe|cmd|bat|ps1|mjs|cjs|js|ts)$/i, "");
  if (COMMAND_WORDS.has(base)) return true;
  if (
    [
      "get",
      "set",
      "new",
      "remove",
      "select",
      "test",
      "invoke",
      "resolve",
      "start",
      "stop",
      "write",
      "copy",
      "move",
    ].some((verb) => base.startsWith(`${verb}-`))
  ) {
    return true;
  }
  return /\.(mjs|cjs|js|ts|tsx|ps1|py|sh|exe|cmd|bat)$/i.test(token);
}

export function commandKey(outputText) {
  const first =
    String(outputText)
      .replace(ANSI_RE, "")
      .split(/\r?\n/)
      .map((line) => line.trim())
      .find(Boolean) ?? "";
  if (!first) return "(no command)";
  const isCommand = looksLikeCommandLine(first);
  const raw = (isCommand ? first.replace(/^\$\s*/, "") : first).replace(UTF8_PREFIX_RE, "");
  const head = raw.split(/\s+--| > | 2>&1/)[0]?.trim() ?? raw;
  const truncated = head.length > 120 ? `${head.slice(0, 117)}...` : head;
  return isCommand ? truncated : `(output headline) ${truncated}`;
}

/** Normalize host-specific tool names at the analytics boundary. */
const SHELL_TOOL_NAMES = new Set(["shell", "pwsh", "PowerShell", "bash"]);

/** Shell output files are written per tool call; completion times can identify this session's files. */
export const SHELL_OUTPUT_MATCH_TOLERANCE_MS = 1000;

/** 从导出数据提取本会话的 shell 调用时间窗（每次 shell 工具调用一个条目）。 */
export function collectShellCallWindows(data, { since = 0 } = {}) {
  const calls = [];
  for (const message of Array.isArray(data.messages) ? data.messages : []) {
    if (since > 0 && (message.time?.created ?? 0) < since) continue;
    for (const part of [...(message.content ?? []), ...(message.parts ?? [])]) {
      if (part?.type !== "tool" || !SHELL_TOOL_NAMES.has(part.name)) continue;
      const time = part.time ?? part.state?.time ?? {};
      let times = [time.completed].filter(Number.isFinite);
      if (times.length === 0) {
        times = [time.ran, time.created].filter(Number.isFinite);
      }
      if (times.length > 0) {
        calls.push({ id: part.id ?? null, times });
      }
    }
  }
  return calls;
}

function aggregateShellFiles(files) {
  const commands = new Map();
  for (const { file } of files) {
    const text = readFileSync(file, "utf8");
    const key = commandKey(text);
    const prev = commands.get(key) ?? { key, count: 0, bytes: 0 };
    prev.count += 1;
    prev.bytes += Buffer.byteLength(text);
    commands.set(key, prev);
  }
  return [...commands.values()].sort((a, b) => b.bytes - a.bytes);
}

/**
 * 统计 shell 输出；提供 `shellCalls` 时按本会话 shell 调用的 ran/completed 时间
 * 逐条匹配 `.out`（项目级 shell 目录跨会话共享，仅按 mtime >= since 会混入并发会话）。
 * `until` 约束导出会话结束时间之后的文件不参与统计。
 */
export function summarizeShellOutputsWithMeta(
  dir,
  { since = 0, until = 0, shellCalls = null, toleranceMs = SHELL_OUTPUT_MATCH_TOLERANCE_MS } = {},
) {
  if (!existsSync(dir)) {
    throw new Error(`--shell-dir not found: ${dir}`);
  }
  const candidates = [];
  for (const name of readdirSync(dir)) {
    if (!name.endsWith(".out")) continue;
    const file = resolve(dir, name);
    try {
      const mtimeMs = statSync(file).mtimeMs;
      if (since > 0 && mtimeMs < since) continue;
      if (until > 0 && mtimeMs > until) continue;
      candidates.push({ name, file, mtimeMs });
    } catch {
      // 并发写入/瞬时文件：跳过
    }
  }
  candidates.sort(
    (left, right) => left.mtimeMs - right.mtimeMs || left.name.localeCompare(right.name),
  );
  if (Array.isArray(shellCalls) && shellCalls.length > 0 && candidates.length > 0) {
    const used = new Set();
    const matched = [];
    for (const call of shellCalls) {
      let bestIndex = -1;
      let bestDistance = Infinity;
      for (let index = 0; index < candidates.length; index += 1) {
        if (used.has(index)) continue;
        const distance = Math.min(
          ...call.times.map((time) => Math.abs(candidates[index].mtimeMs - time)),
        );
        if (distance < bestDistance) {
          bestDistance = distance;
          bestIndex = index;
        }
      }
      if (bestIndex >= 0 && bestDistance <= toleranceMs) {
        used.add(bestIndex);
        matched.push(candidates[bestIndex]);
      }
    }
    if (matched.length > 0) {
      return {
        commands: aggregateShellFiles(matched),
        meta: {
          mode: "session-shell-call-times",
          matched: matched.length,
          candidates: candidates.length,
          toleranceMs,
        },
      };
    }
  }
  return {
    commands: aggregateShellFiles(candidates),
    meta: {
      mode:
        candidates.length === 0
          ? "window-only"
          : shellCalls?.length
            ? "mtime-since-fallback"
            : "mtime-since",
      matched: candidates.length,
      candidates: candidates.length,
      toleranceMs: null,
    },
  };
}

/** 统计 shell 输出的命令频次与体积，供 retro 判断重复的昂贵命令。 */
export function summarizeShellOutputs(dir, options = {}) {
  return summarizeShellOutputsWithMeta(dir, options).commands;
}

/** 本机 OpenCode shell 输出目录候选：环境变量 / 默认用户目录（managed 旧路径由调用方显式传入）。 */
export function candidateShellDirs(projectId, env = process.env) {
  const dirs = [];
  if (env.OPENCODE_SHELL_DIR) {
    dirs.push(resolve(env.OPENCODE_SHELL_DIR));
  }
  const home = env.USERPROFILE || env.HOME || homedir();
  if (projectId) {
    dirs.push(join(home, ".local", "share", "opencode", "shell", projectId));
  }
  return dirs;
}

/**
 * 选择实际可用的 shell 输出目录。
 * 显式目录可能来自已过期的文档（存在但无本会话新文件），此时按候选顺序回退到有匹配输出的目录。
 */
export function resolveShellOutputDir({
  explicitDir,
  projectId,
  since,
  until,
  env = process.env,
  shellCalls = null,
  toleranceMs = SHELL_OUTPUT_MATCH_TOLERANCE_MS,
}) {
  const explicit = explicitDir ? resolve(explicitDir) : null;
  const candidates = [...(explicit ? [explicit] : []), ...candidateShellDirs(projectId, env)];
  const existing = candidates.filter((dir) => existsSync(dir));
  if (explicit && !existsSync(explicit) && existing.length === 0) {
    throw new Error(`--shell-dir not found: ${explicitDir}`);
  }
  for (const dir of existing) {
    if (summarizeShellOutputs(dir, { since, until, shellCalls, toleranceMs }).length > 0) {
      return dir;
    }
  }
  if (explicit && existsSync(explicit)) return explicit;
  return existing[0] ?? null;
}

export function parseSessionExport(input) {
  if (input && typeof input === "object") return input;
  const text = String(input ?? "");
  const start = text.indexOf("{");
  if (start < 0) throw new Error("invalid session export: JSON object not found");
  try {
    return JSON.parse(text.slice(start));
  } catch (error) {
    throw new Error(`invalid session export: ${error.message}`);
  }
}

function duration(tool) {
  const time = tool.state?.time ?? tool.time ?? {};
  return Number.isFinite(time.ran) && Number.isFinite(time.completed)
    ? time.completed - time.ran
    : 0;
}

export function summarizeSession(data, { since } = {}) {
  if (since !== undefined && (!Number.isFinite(since) || since < 0)) {
    throw new Error("--since must be a non-negative epoch milliseconds value");
  }
  if (data.messagesRedacted) {
    if (since !== undefined)
      throw new Error(
        "--since requires the full event timeline; a redacted summary has no per-message timestamps",
      );
    const count = (value) =>
      Object.values(value ?? {}).reduce((sum, item) => sum + (Number.isFinite(item) ? item : 0), 0);
    const errorCount = Number.isFinite(data.errorCount)
      ? data.errorCount
      : count(data.errorsByTool);
    const tools = Number.isFinite(data.tools) ? data.tools : count(data.byName);
    const warnings = new Set();
    if (count(data.byName) !== tools) warnings.add("tools!=byName");
    if (count(data.byStatus) !== tools) warnings.add("tools!=byStatus");
    if (errorCount < count(data.errorsByTool)) warnings.add("errorCount<errorsByTool");
    const shellCalls = Number.isFinite(data.shellCalls)
      ? data.shellCalls
      : Number.isFinite(data.shellToolCalls?.length)
        ? data.shellToolCalls.length
        : collectShellCallWindows(data, { since: data.segmentStart ?? 0 }).length;
    const redacted = {
      format: data.format ?? "retro-sanitized-v1",
      timingNote:
        data.timingNote ?? "Sanitized summary input; tool timings and bodies are unavailable.",
      session: data.session ?? data.info ?? null,
      toolsEstimated: true,
      tools,
      messages: Number.isFinite(data.messages) ? data.messages : (data.messages?.length ?? 0),
      byType: data.byType ?? {},
      byName: data.byName ?? {},
      byStatus: data.byStatus ?? {},
      toolMs: Number.isFinite(data.toolMs) ? data.toolMs : null,
      toolMinutes: Number.isFinite(data.toolMinutes)
        ? data.toolMinutes
        : Number.isFinite(data.toolMs)
          ? data.toolMs / 60_000
          : null,
      consecutiveSameName: data.consecutiveSameName ?? 0,
      shellOver60s: data.shellOver60s ?? null,
      shellOver120s: data.shellOver120s ?? null,
      errorCount,
      errorsByTool: data.errorsByTool ?? {},
      errors: data.errors ?? [],
      errorsTruncated: data.errorsTruncated ?? false,
      errorMessages: data.errorMessages ?? [],
      errorMessagesTruncated: data.errorMessagesTruncated ?? false,
      repeats: data.repeats ?? [],
      tokenPeaks: [],
      slowest: data.slowest ?? [],
      codegraphCalls:
        data.codegraphCalls ??
        Object.entries(data.byName ?? {})
          .filter(([name]) => name.toLowerCase().includes("codegraph"))
          .reduce((sum, [, value]) => sum + value, 0),
      shellCommands: data.shellCommands ?? [],
      shellCalls,
      shellMatch: data.shellMatch ?? { mode: "none", matched: 0, candidates: 0, toleranceMs: null },
      warnings: [...warnings],
    };
    if (shellCalls > 0 && redacted.shellMatch.candidates === 0)
      redacted.shellMatch = { ...redacted.shellMatch, mode: "window-only", toleranceMs: 1000 };
    return redacted;
  }
  const shellOver = (minimum) =>
    tools.filter((tool) => SHELL_TOOL_NAMES.has(tool.name) && duration(tool) > minimum).length;
  const allMessages = Array.isArray(data.messages) ? data.messages : [];
  const messages =
    since === undefined
      ? allMessages
      : allMessages.filter((message) => (message.time?.created ?? 0) >= since);
  const tools = messages.flatMap((message) =>
    [...(message.content ?? []), ...(message.parts ?? [])]
      .filter((item) => item.type === "tool")
      .map((item) => ({ message, ...item })),
  );
  const byType = {};
  const byName = {};
  const byStatus = {};
  let toolMs = 0;
  for (const message of messages)
    byType[message.type ?? message.info?.role ?? "unknown"] =
      (byType[message.type ?? message.info?.role ?? "unknown"] ?? 0) + 1;
  for (const tool of tools) {
    if (tool.duplicate === true) continue;
    byName[tool.name] = (byName[tool.name] ?? 0) + 1;
    const status = tool.state?.status ?? "unknown";
    byStatus[status] = (byStatus[status] ?? 0) + 1;
    toolMs += duration(tool);
  }
  const errorTools = tools.filter(
    (tool) => tool.state?.status === "error" && tool.duplicate !== true,
  );
  const tokenPeaks = messages
    .filter((message) => message.tokens)
    .map((message) => ({
      id: message.id,
      type: message.type,
      created: message.time?.created,
      input: message.tokens.input ?? 0,
      output: message.tokens.output ?? 0,
      reasoning: message.tokens.reasoning ?? 0,
      cacheRead: message.tokens.cache?.read ?? 0,
    }))
    .sort((a, b) => b.input - a.input)
    .slice(0, 10);
  const slowest = tools
    .map((tool) => ({
      id: tool.id,
      name: tool.name,
      ms: duration(tool),
      created: tool.message.time?.created,
    }))
    .sort((a, b) => b.ms - a.ms)
    .slice(0, 15);
  const errors = errorTools.map((tool) => ({
    id: tool.id,
    name: tool.name,
    created: tool.message.time?.created,
  }));
  const errorsByTool = {};
  for (const error of errors) errorsByTool[error.name] = (errorsByTool[error.name] ?? 0) + 1;
  const errorMessageCounts = new Map();
  for (const tool of errorTools) {
    const raw =
      typeof tool.state?.error === "string" ? tool.state.error : (tool.state?.error?.message ?? "");
    const firstLine = String(raw).split(/\r?\n/, 1)[0]?.trim() ?? "";
    if (!firstLine) continue;
    const chars = Array.from(firstLine);
    const message = chars.length > 160 ? `${chars.slice(0, 159).join("")}…` : firstLine;
    errorMessageCounts.set(message, (errorMessageCounts.get(message) ?? 0) + 1);
  }
  const allErrorMessages = [...errorMessageCounts.entries()]
    .map(([message, count]) => ({ message, count }))
    .sort((a, b) => b.count - a.count || a.message.localeCompare(b.message));
  const errorMessages = allErrorMessages.slice(0, 12);
  const repeats = [];
  for (let index = 0; index < tools.length; ) {
    let end = index + 1;
    while (end < tools.length && tools[end].name === tools[index].name) end++;
    if (end - index >= 3) {
      repeats.push({
        name: tools[index].name,
        count: end - index,
        start: tools[index].message.time?.created,
      });
    }
    index = end;
  }
  let consecutiveSameName = 0;
  for (let index = 1; index < tools.length; index++) {
    if (tools[index].name === tools[index - 1].name) consecutiveSameName++;
  }
  const codegraphCalls = Object.entries(byName)
    .filter(([name]) => name.toLowerCase().includes("codegraph"))
    .reduce((sum, [, count]) => sum + count, 0);
  return {
    ...(data.format === "retro-sanitized-v1"
      ? {
          format: data.format,
          timingNote: data.timingNote ?? null,
          toolsEstimated: true,
        }
      : {}),
    session: data.info ?? null,
    segmentStart: since ?? null,
    userTimes: messages
      .filter((message) => message.type === "user")
      .map((message) => ({ id: message.id, created: message.time?.created })),
    messages: messages.length,
    tools: tools.length,
    byType,
    byName,
    byStatus,
    toolMs,
    toolMinutes: Math.round(toolMs / 60_000),
    consecutiveSameName,
    shellOver60s: typeof data.shellOver60s === "number" ? data.shellOver60s : shellOver(60_000),
    shellOver120s: typeof data.shellOver120s === "number" ? data.shellOver120s : shellOver(120_000),
    shellCalls: collectShellCallWindows(data, { since: since ?? 0 }).length,
    errorCount: errors.length,
    errorsByTool,
    errors: errors.slice(0, 20),
    errorsTruncated: errors.length > 20,
    errorMessages,
    errorMessagesTruncated: allErrorMessages.length > errorMessages.length,
    repeats: repeats.sort((a, b) => b.count - a.count).slice(0, 12),
    tokenPeaks,
    slowest: Array.isArray(data.slowest) ? data.slowest : slowest,
    codegraphCalls,
    ...(data.toolsEstimated === true
      ? {
          shellCommands: data.shellCommands ?? [],
          shellMatch: data.shellMatch ?? {
            mode: "none",
            matched: 0,
            candidates: 0,
            toleranceMs: null,
          },
        }
      : {}),
  };
}

function main() {
  const argv = process.argv.slice(2);
  const file = argv[0];
  if (!file || file === "--help" || file === "-h") {
    console.log(
      "Usage: node scripts/retro-summary.mjs <export-file> [--since <epoch-ms>] [--shell-dir <dir>]",
    );
    return;
  }
  const sinceIndex = argv.indexOf("--since");
  const since = sinceIndex >= 0 ? Number(argv[sinceIndex + 1]) : undefined;
  const shellIndex = argv.indexOf("--shell-dir");
  const shellDir = shellIndex >= 0 ? argv[shellIndex + 1] : undefined;
  const data = parseSessionExport(readFileSync(resolve(file), "utf8"));
  const summary = summarizeSession(data, { since });
  const sessionStart = Number(data.info?.time?.created ?? data.session?.time?.created);
  const sessionEnd = Number(data.info?.time?.updated ?? data.session?.time?.updated);
  const shellSince = Number.isFinite(since)
    ? since
    : Number.isFinite(sessionStart)
      ? sessionStart
      : 0;
  const shellUntil = Number.isFinite(sessionEnd) ? sessionEnd : 0;
  const shellCalls = collectShellCallWindows(data, { since: Number.isFinite(since) ? since : 0 });
  const shellToolCount =
    summary.shellCalls ??
    Object.entries(summary.byName ?? {})
      .filter(([name, n]) => SHELL_TOOL_NAMES.has(name) && n > 0)
      .reduce((sum, [, count]) => sum + count, 0);
  if (shellToolCount === 0) {
    summary.shellCommands = [];
    summary.shellMatch = {
      mode: "none",
      matched: 0,
      candidates: 0,
      toleranceMs: null,
    };
  } else {
    const effectiveShellDir = resolveShellOutputDir({
      explicitDir: shellDir,
      projectId: data.info?.projectID,
      since: shellSince,
      until: shellUntil,
      shellCalls,
    });
    if (shellDir && effectiveShellDir && effectiveShellDir !== resolve(shellDir)) {
      console.error(
        `[retro-summary] --shell-dir had no matching outputs; using ${effectiveShellDir}`,
      );
    }
    if (effectiveShellDir) {
      summary.shellDir = effectiveShellDir;
      const shellResult = summarizeShellOutputsWithMeta(effectiveShellDir, {
        since: shellSince,
        until: shellUntil,
        shellCalls,
      });
      summary.shellCommands = shellResult.commands.slice(0, 20);
      summary.shellOutputsSince = shellSince || null;
      summary.shellOutputsUntil = shellUntil || null;
      summary.shellMatch = shellResult.meta;
    } else if (shellDir) {
      throw new Error(`--shell-dir not found: ${shellDir}`);
    }
  }
  console.log(JSON.stringify(summary, null, 2));
}

const isMain =
  process.argv[1] && resolve(process.argv[1]) === resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[retro-summary] ${error.message}`);
    process.exit(1);
  }
}
