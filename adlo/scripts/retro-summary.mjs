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
  const stripped = String(line).replace(ANSI_RE, "").trim();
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
  const raw = isCommand ? first.replace(/^\$\s*/, "") : first;
  const head = raw.split(/\s+--| > | 2>&1/)[0]?.trim() ?? raw;
  const truncated = head.length > 120 ? `${head.slice(0, 117)}...` : head;
  return isCommand ? truncated : `(output headline) ${truncated}`;
}

/** 统计 shell 输出的命令频次与体积，供 retro 判断重复的昂贵命令。 */
export function summarizeShellOutputs(dir, { since = 0 } = {}) {
  if (!existsSync(dir)) {
    throw new Error(`--shell-dir not found: ${dir}`);
  }
  const commands = new Map();
  for (const name of readdirSync(dir)) {
    if (!name.endsWith(".out")) continue;
    const file = resolve(dir, name);
    if (since > 0) {
      try {
        if (statSync(file).mtimeMs < since) continue;
      } catch {
        continue;
      }
    }
    const text = readFileSync(file, "utf8");
    const key = commandKey(text);
    const prev = commands.get(key) ?? { key, count: 0, bytes: 0 };
    prev.count += 1;
    prev.bytes += Buffer.byteLength(text);
    commands.set(key, prev);
  }
  return [...commands.values()].sort((a, b) => b.bytes - a.bytes);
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
export function resolveShellOutputDir({ explicitDir, projectId, since, env = process.env }) {
  const explicit = explicitDir ? resolve(explicitDir) : null;
  const candidates = [...(explicit ? [explicit] : []), ...candidateShellDirs(projectId, env)];
  const existing = candidates.filter((dir) => existsSync(dir));
  if (explicit && !existsSync(explicit) && existing.length === 0) {
    throw new Error(`--shell-dir not found: ${explicitDir}`);
  }
  for (const dir of existing) {
    if (summarizeShellOutputs(dir, { since }).length > 0) return dir;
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
  const allMessages = data.messages ?? [];
  const messages =
    since === undefined
      ? allMessages
      : allMessages.filter((message) => (message.time?.created ?? 0) >= since);
  const tools = messages.flatMap((message) =>
    (message.content ?? [])
      .filter((item) => item.type === "tool")
      .map((item) => ({ message, ...item })),
  );
  const byType = {};
  const byName = {};
  const byStatus = {};
  let toolMs = 0;
  for (const message of messages) byType[message.type] = (byType[message.type] ?? 0) + 1;
  for (const tool of tools) {
    byName[tool.name] = (byName[tool.name] ?? 0) + 1;
    const status = tool.state?.status ?? "unknown";
    byStatus[status] = (byStatus[status] ?? 0) + 1;
    toolMs += duration(tool);
  }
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
  const errors = tools
    .filter((tool) => tool.state?.status === "error")
    .map((tool) => ({ id: tool.id, name: tool.name, created: tool.message.time?.created }));
  const errorsByTool = {};
  for (const error of errors) errorsByTool[error.name] = (errorsByTool[error.name] ?? 0) + 1;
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
  const readGrepCalls = (byName.read ?? 0) + (byName.grep ?? 0);
  // `execute` 的脱敏输入不可见：它可能内部调用了 codegraph，不能据此断言 gap。
  const executeCalls = byName.execute ?? 0;
  const codegraphHeavy = codegraphCalls === 0 && readGrepCalls > 100;
  const codegraphGapUnverifiable = codegraphHeavy && executeCalls > 0;
  return {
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
    shellOver60s: tools.filter((tool) => tool.name === "shell" && duration(tool) > 60_000).length,
    shellOver120s: tools.filter((tool) => tool.name === "shell" && duration(tool) > 120_000).length,
    errorCount: errors.length,
    errorsByTool,
    errors: errors.slice(0, 20),
    errorsTruncated: errors.length > 20,
    repeats: repeats.sort((a, b) => b.count - a.count).slice(0, 12),
    tokenPeaks,
    slowest,
    codegraphCalls,
    codegraphGap: codegraphHeavy && executeCalls === 0,
    codegraphGapUnverifiable,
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
  const sessionStart = Number(data.info?.time?.created);
  const shellSince = Number.isFinite(since)
    ? since
    : Number.isFinite(sessionStart)
      ? sessionStart
      : 0;
  const effectiveShellDir = resolveShellOutputDir({
    explicitDir: shellDir,
    projectId: data.info?.projectID,
    since: shellSince,
  });
  if (shellDir && effectiveShellDir && effectiveShellDir !== resolve(shellDir)) {
    console.error(
      `[retro-summary] --shell-dir had no matching outputs; using ${effectiveShellDir}`,
    );
  }
  if (effectiveShellDir) {
    summary.shellDir = effectiveShellDir;
    summary.shellCommands = summarizeShellOutputs(effectiveShellDir, {
      since: shellSince,
    }).slice(0, 20);
    summary.shellOutputsSince = shellSince || null;
  } else if (shellDir) {
    throw new Error(`--shell-dir not found: ${shellDir}`);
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
