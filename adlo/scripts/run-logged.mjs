#!/usr/bin/env node
import { spawn, spawnSync } from "node:child_process";
import crypto from "node:crypto";
import {
  closeSync,
  existsSync,
  mkdirSync,
  openSync,
  readFileSync,
  readdirSync,
  renameSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { activeRedProofBlocker } from "./worktree-lock.mjs";

const SCRIPT_PATH = fileURLToPath(import.meta.url);
const WORKTREE_DIR = resolve(dirname(SCRIPT_PATH), "../..");
const DEFAULT_TIMEOUT_MS = 1_800_000;

function arg(argv, name, fallback = undefined) {
  const index = argv.indexOf(name);
  return index >= 0 ? argv[index + 1] : fallback;
}

export function parseArgs(argv) {
  const command = argv[0] ?? "help";
  if (command === "help" || command === "--help" || command === "-h") {
    return { command: "help", help: true };
  }
  if (!["start", "wait", "status", "tail"].includes(command)) {
    throw new Error(`unknown command: ${command}`);
  }
  const name = arg(argv, "--name");
  if (!name || !/^[a-zA-Z0-9._-]+$/.test(name)) {
    throw new Error("invalid --name; use letters, digits, dot, underscore or dash only");
  }
  const separator = argv.indexOf("--");
  const commandText =
    command === "start" ? (separator >= 0 ? argv.slice(separator + 1).join(" ") : "") : "";
  if (command === "start" && !commandText) {
    throw new Error("missing command; use: start --name <name> -- <command>");
  }
  const tail = Number(arg(argv, "--tail", "80"));
  const timeoutMs = Number(arg(argv, "--timeout-ms", String(DEFAULT_TIMEOUT_MS)));
  if (!Number.isInteger(tail) || tail <= 0) {
    throw new Error("--tail must be a positive integer");
  }
  if (!Number.isInteger(timeoutMs) || timeoutMs <= 0) {
    throw new Error("--timeout-ms must be a positive integer");
  }
  return {
    command,
    name,
    commandText,
    cwd: process.cwd(),
    root: arg(argv, "--root", process.env.ADL_LOG_ROOT),
    tail,
    timeoutMs,
    force: argv.includes("--force"),
    help: false,
  };
}

/** 默认日志根按当前工作树隔离：`<tmp>/adl-logs/<worktree>/`，避免并行会话串台。 */
export function worktreeLogRoot(worktreeDir = WORKTREE_DIR) {
  const label = basename(worktreeDir).replace(/[^a-zA-Z0-9._-]/g, "-") || "worktree";
  return join(tmpdir(), "adl-logs", label);
}

export function buildPaths(root, name) {
  const base = root ?? worktreeLogRoot();
  return {
    dir: base,
    logPath: join(base, `${name}.log`),
    resultPath: join(base, `${name}.json`),
    metaPath: join(base, `${name}.meta.json`),
  };
}

export function tailText(text, lines) {
  const normalized = text.replace(/\r\n/g, "\n");
  const trailingNewline = normalized.endsWith("\n") ? "\n" : "";
  const body = trailingNewline ? normalized.slice(0, -1) : normalized;
  const parts = body.split("\n");
  return `${parts.slice(-lines).join("\n")}${trailingNewline}`;
}

function readJson(path) {
  try {
    return JSON.parse(readFileSync(path, "utf8"));
  } catch {
    return null;
  }
}

function isPidAlive(pid) {
  if (!Number.isInteger(pid) || pid <= 0) return false;
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/**
 * 工作树输入指纹：用于判断等待/失败重跑时门禁结果是否仍对应当前代码。
 * 没有 git（临时测试目录）或 git 失败时返回 null，调用方按“不可判定”处理。
 */
export function worktreeFingerprint(cwd) {
  const run = (args) => spawnSync("git", ["-C", cwd, ...args], { encoding: "utf8" });
  const diff = run(["diff", "HEAD"]);
  if (diff.status !== 0) return null;
  const untracked = run(["ls-files", "--others", "--exclude-standard"]);
  if (untracked.status !== 0) return null;
  const files = (untracked.stdout || "")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
    .sort();
  const chunks = [diff.stdout || ""];
  for (const file of files) {
    try {
      chunks.push(`\n---untracked:${file}---\n${readFileSync(join(cwd, file), "utf8")}`);
    } catch {
      // 文件在扫描后被删除：仍用文件名变化参与指纹，内容不可读时只保留空内容。
      chunks.push(`\n---untracked:${file}---\n`);
    }
  }
  return crypto.createHash("sha256").update(chunks.join("")).digest("hex");
}

function staleNote(previousFingerprint, cwd) {
  if (!previousFingerprint) return "";
  const current = worktreeFingerprint(cwd);
  if (!current) return "";
  return previousFingerprint === current
    ? "; 工作树输入与任务启动时一致，可复用本次结果"
    : "; 工作树输入在该任务启动后已变化，结果可能过期，需等待结束后重跑";
}

export function runWorker(metaPath) {
  const meta = JSON.parse(readFileSync(metaPath, "utf8"));
  const paths = buildPaths(meta.root ?? dirname(metaPath), meta.name);
  mkdirSync(paths.dir, { recursive: true });
  const fd = openSync(paths.logPath, "w");
  let result;
  try {
    result = spawnSync(meta.command, {
      cwd: meta.cwd,
      env: process.env,
      shell: true,
      stdio: ["ignore", fd, fd],
      windowsHide: true,
    });
  } finally {
    closeSync(fd);
  }
  const payload = {
    name: meta.name,
    pid: process.pid,
    startedAt: meta.startedAt,
    completedAt: new Date().toISOString(),
    exitCode: result.status ?? 1,
    signal: result.signal ?? null,
  };
  writeFileSync(paths.resultPath, `${JSON.stringify(payload, null, 2)}\n`, "utf8");
  return payload;
}

/** 列出日志根下仍在运行的 logged job（尚无结果文件且 worker pid 存活）。 */
export function activeLoggedJobs(root = worktreeLogRoot()) {
  if (!existsSync(root)) return [];
  const active = [];
  for (const entry of readdirSync(root)) {
    if (!entry.endsWith(".meta.json")) continue;
    const meta = readJson(join(root, entry));
    if (!meta || !isPidAlive(meta.workerPid)) continue;
    if (existsSync(join(root, `${meta.name}.json`))) continue;
    active.push({
      name: meta.name,
      pid: meta.workerPid,
      startedAt: meta.startedAt,
      command: meta.command,
    });
  }
  return active;
}

export function startLogged({
  name,
  commandText,
  cwd = process.cwd(),
  root,
  force = false,
  worktreeRoot,
}) {
  const blocker = activeRedProofBlocker(worktreeRoot);
  if (blocker) {
    throw new Error(`${blocker} Refusing to start logged job ${name}.`);
  }
  const paths = buildPaths(root, name);
  const existing = [paths.metaPath, paths.resultPath, paths.logPath].filter((path) =>
    existsSync(path),
  );
  if (existing.length > 0) {
    if (!force) {
      throw new Error(`log target already exists for ${name}; pass --force to archive and rerun`);
    }
    const meta = readJson(paths.metaPath);
    if (meta && !readJson(paths.resultPath) && isPidAlive(meta.workerPid)) {
      const elapsedSeconds = Number.isFinite(Date.parse(meta.startedAt))
        ? Math.max(0, Math.round((Date.now() - Date.parse(meta.startedAt)) / 1000))
        : "?";
      throw new Error(
        `logged job ${name} is still running (pid=${meta.workerPid} started=${meta.startedAt} elapsed=${elapsedSeconds}s); ` +
          `wait for it before --force: pnpm run wait:logged -- --name ${name}; log=${paths.logPath}` +
          staleNote(meta.inputFingerprint, meta.cwd ?? cwd),
      );
    }
    const stamp = new Date()
      .toISOString()
      .replace(/[-:]/g, "")
      .replace(/\.\d{3}Z$/, "");
    const archiveDir = join(paths.dir, `${name}.previous-${stamp}`);
    mkdirSync(archiveDir, { recursive: true });
    for (const source of existing) {
      renameSync(source, join(archiveDir, source.split(/[\\/]/).at(-1)));
    }
  }
  mkdirSync(paths.dir, { recursive: true });
  const meta = {
    name,
    command: commandText,
    cwd,
    root: paths.dir,
    startedAt: new Date().toISOString(),
    inputFingerprint: worktreeFingerprint(cwd),
  };
  writeFileSync(paths.metaPath, `${JSON.stringify(meta, null, 2)}\n`, "utf8");
  const child = spawn(process.execPath, [SCRIPT_PATH, "__worker", paths.metaPath], {
    detached: true,
    stdio: "ignore",
    windowsHide: true,
    env: process.env,
  });
  child.unref();
  writeFileSync(
    paths.metaPath,
    `${JSON.stringify({ ...meta, workerPid: child.pid }, null, 2)}\n`,
    "utf8",
  );
  return { ...paths, pid: child.pid };
}

function logExcerpt(logPath, tail) {
  const text = existsSync(logPath) ? readFileSync(logPath, "utf8") : "";
  return text.trim() === "" ? "(log is empty)" : tailText(text, tail);
}

export async function waitLogged({ name, root, tail = 80, timeoutMs = DEFAULT_TIMEOUT_MS }) {
  const paths = buildPaths(root, name);
  const meta = readJson(paths.metaPath);
  if (!meta) {
    throw new Error(`no logged job metadata found for ${name}`);
  }
  const deadline = Date.now() + timeoutMs;
  let result = readJson(paths.resultPath);
  while (!result) {
    if (!isPidAlive(meta.workerPid)) {
      throw new Error(
        `logged job ${name} stopped without a result file; log=${paths.logPath}\n` +
          logExcerpt(paths.logPath, tail),
      );
    }
    if (Date.now() >= deadline) {
      throw new Error(
        `timed out waiting for ${name}; log=${paths.logPath}\n` + logExcerpt(paths.logPath, tail),
      );
    }
    await new Promise((resolveDelay) => setTimeout(resolveDelay, 100));
    result = readJson(paths.resultPath);
  }
  const log = existsSync(paths.logPath) ? readFileSync(paths.logPath, "utf8") : "";
  const currentFingerprint = worktreeFingerprint(meta.cwd);
  const stale = Boolean(
    meta.inputFingerprint && currentFingerprint && meta.inputFingerprint !== currentFingerprint,
  );
  return { ...result, stale, paths, tail: tailText(log, tail) };
}

export function statusLogged({ name, root }) {
  const paths = buildPaths(root, name);
  const meta = readJson(paths.metaPath);
  const result = readJson(paths.resultPath);
  if (!meta && !result) {
    return { name, status: "missing", paths };
  }
  return {
    name,
    status: result ? (result.exitCode === 0 ? "succeeded" : "failed") : "running",
    result,
    paths,
  };
}

export function tailLogged({ name, root, tail = 80 }) {
  const paths = buildPaths(root, name);
  if (!existsSync(paths.logPath)) {
    throw new Error(`no log found for ${name}`);
  }
  return tailText(readFileSync(paths.logPath, "utf8"), tail);
}

function printUsage() {
  console.log(
    [
      "Usage: node scripts/run-logged.mjs <start|wait|status|tail> --name <name> [options]",
      "  start [--force] -- <command>  start a detached logged command; --force archives prior evidence",
      "  wait                   wait and print the final tail",
      "  status                 print machine-readable status",
      "  tail --tail <N>        print the last N log lines",
    ].join("\n"),
  );
}

async function main() {
  const argv = process.argv.slice(2);
  if (argv[0] === "__worker") {
    runWorker(argv[1]);
    return;
  }
  const options = parseArgs(argv);
  if (options.help) {
    printUsage();
    return;
  }
  if (options.command === "start") {
    const started = startLogged(options);
    console.log(
      `[run-logged] started ${options.name} pid=${started.pid} log=${started.logPath} result=${started.resultPath}`,
    );
    return;
  }
  if (options.command === "wait") {
    const result = await waitLogged(options);
    if (result.tail) console.log(result.tail);
    console.log(`[run-logged] ${result.name} exit=${result.exitCode} log=${result.paths.logPath}`);
    if (result.stale) {
      console.log(
        `[run-logged] warning: working tree changed after ${result.name} started; result may be stale — rerun if needed`,
      );
    }
    process.exitCode = result.exitCode;
    return;
  }
  if (options.command === "status") {
    console.log(JSON.stringify(statusLogged(options), null, 2));
    return;
  }
  console.log(tailLogged(options));
}

const isMain = process.argv[1] && resolve(process.argv[1]) === resolve(SCRIPT_PATH);
if (isMain) {
  main().catch((error) => {
    console.error(`[run-logged] ${error.message}`);
    process.exit(1);
  });
}
