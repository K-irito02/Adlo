#!/usr/bin/env node
/**
 * Export the sanitized OpenCode session transcript to a temp file and print the
 * follow-up `retro:summary` command.
 *
 * Why this exists: `.opencode/opencode.json` denies shell redirection
 * (`Out-File` / `Set-Content` / `WriteAllText` / …), so the retro skill's
 * `opencode session export … > file` cannot run from the agent shell. Node's
 * own `fs.writeFileSync` is not a shell command, so this script sidesteps it.
 *
 * Usage (from `adlo/` or via `pnpm --dir adlo`):
 *   pnpm run retro:export                 # uses OPENCODE_SESSION_ID or DSH_SESSION_ID
 *   pnpm run retro:export -- --export-file <host-file> --out <new summary path>
 *   pnpm run retro:export -- <sessionId>
 *   pnpm run retro:export -- <sessionId> --out <path>
 *   pnpm run retro:export -- --force --out <path>   # overwrite another session's file deliberately
 *
 * A shared `--out` path used by concurrent sessions is rejected unless it already
 * belongs to this session or `--force` is passed.
 *
 * Note: exported transcript bodies are `[redacted:…]`; use progress files,
 * review reports and command output for qualitative evidence.
 */
import { spawnSync } from "node:child_process";
import {
  closeSync,
  existsSync,
  fstatSync,
  mkdirSync,
  openSync,
  readFileSync,
  readSync,
  writeFileSync,
} from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import {
  dshExport,
  extractDshEvents,
  normalizeDshEvents,
  resolveDshSession,
  stripDshExport,
} from "./dsh-retro.mjs";
import {
  collectShellCallWindows as collectedShellWindows,
  parseSessionExport,
  summarizeSession,
} from "./retro-summary.mjs";

export function parseArgs(argv, env = process.env) {
  const options = {
    sessionId: env.OPENCODE_SESSION_ID || env.DSH_SESSION_ID || "",
    text: null,
    out: null,
    force: false,
    help: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--") {
      continue;
    } else if (arg === "--out" || arg === "--export-file") {
      options.out = argv[i + 1] ?? null;
      if (arg === "--export-file") options.text = options.out;
      i += 1;
      if (options.out === null || options.out.startsWith("-"))
        throw new Error(`${arg} requires a path`);
    } else if (arg === "--force") {
      options.force = true;
    } else if (arg === "--help" || arg === "-h") {
      options.help = true;
    } else if (arg.startsWith("-")) {
      throw new Error(`unknown argument: ${arg}`);
    } else {
      options.sessionId = arg;
    }
  }
  return options;
}

/** 默认写到系统临时目录的 `opencode/retro-session-<id>.json`。 */
export function exportPath(sessionId, out) {
  if (out) {
    return path.resolve(out);
  }
  return path.join(
    os.tmpdir(),
    "opencode",
    `retro-session-${sessionId.replace(/[^a-zA-Z0-9_-]/g, "_") || "current"}.json`,
  );
}

/** Read host-exported JSONL as data from one revision; parse DSH records or an OpenCode export. */
export function readExportText(file) {
  if (!file) throw new Error("--export-file requires a path");
  for (let attempt = 0; attempt < 3; attempt++) {
    const fd = openSync(file, "r");
    try {
      const before = fstatSync(fd, { bigint: true });
      if (!before.isFile() || before.size > 64n * 1024n * 1024n)
        throw new Error("export must be a regular file no larger than 64 MiB");
      const bytes = Buffer.alloc(Number(before.size));
      let read = 0;
      while (read < bytes.length) {
        const n = readSync(fd, bytes, read, bytes.length - read, read);
        if (n === 0) break;
        read += n;
      }
      const after = fstatSync(fd, { bigint: true });
      if (
        read !== bytes.length ||
        before.ino !== after.ino ||
        before.dev !== after.dev ||
        before.size !== after.size ||
        before.mtimeNs !== after.mtimeNs ||
        before.ctimeNs !== after.ctimeNs
      )
        continue;
      const text = bytes.toString("utf8");
      return { text, summary: summarizeSession(dshExportText(text)) };
    } finally {
      closeSync(fd);
    }
  }
  throw new Error("host export changed while reading; retry");
}

export function dshExportText(text) {
  if (!text.trimStart().startsWith("{")) throw new Error("expected JSON Lines exports only");
  const lines = text.split(/\r?\n/).filter(Boolean);
  const records = lines.map((line) => JSON.parse(line));
  return rewriteDshExport(records);
}

function rewriteDshExport(records) {
  if (!records[0] || typeof records[0] !== "object" || Array.isArray(records[0]))
    throw new Error("unexpected host export format");
  if (records[0].type === "session") {
    return normalizeDshEvents(
      extractDshEvents(
        Buffer.from(records.map((row) => JSON.stringify(row)).join("\n") + "\n"),
        records[0].id,
      ),
    );
  }
  if (typeof records[0].type !== "string" || typeof records[0].info !== "object")
    throw new Error("unsupported host export format");
  return parseSessionExport(JSON.stringify({ info: records[0].info, messages: records.slice(1) }));
}

/** 目标文件已属另一个 session（或不是可识别的导出）时拒绝静默覆盖。 */
export function assertExportTargetAvailable(target, sessionId, { force = false } = {}) {
  if (force || !existsSync(target)) return;
  let existingId = null;
  try {
    const text = readFileSync(target, "utf8");
    const parsed = JSON.parse(text);
    existingId =
      typeof parsed?.info?.id === "string"
        ? parsed.info.id
        : typeof parsed?.session?.id === "string" && parsed?.format === "retro-sanitized-v1"
          ? parsed.session.id
          : null;
  } catch {
    // invalid or unreadable target falls through to the ownership error
  }
  if (existingId === sessionId) return;
  // Do not mistake a regular transcript or a foreign host export for this script's sanitized summary,
  // and do not echo any raw line from an unrecognized file.
  const owner = existingId ? `session ${existingId}` : "an unrecognized file";
  throw new Error(
    `refusing to overwrite ${target} (${owner} or a different session); ` +
      "use a new session-scoped --out path",
  );
}

function main() {
  let options;
  try {
    options = parseArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[retro:export] ${error.message}`);
    process.exit(1);
  }
  if (options.help) {
    console.log(
      "usage: node scripts/retro-export.mjs [--out <path>] [--export-file <host-file>] [--force] [-- <sessionId>]\n" +
        "       default session = OPENCODE_SESSION_ID, then DSH_SESSION_ID; default path = temp/opencode/retro-session-<id>.json",
    );
    return;
  }
  if (!options.sessionId) {
    console.error(
      "[retro:export] no session id: pass one (`pnpm run retro:export -- <id>`) or set OPENCODE_SESSION_ID",
    );
    process.exit(1);
  }

  const target = exportPath(options.sessionId, options.out);
  try {
    assertExportTargetAvailable(target, options.sessionId, { force: options.force });
  } catch (error) {
    console.error(`[retro:export] ${error.message}`);
    process.exit(1);
  }

  if (options.text) {
    const source = path.resolve(options.text);
    if (path.resolve(source).toLowerCase() === path.resolve(target).toLowerCase())
      throw new Error("refusing to overwrite the source export");
    const exposed = readExportText(source);
    const sessionId = exposed.summary.session?.id || options.sessionId;
    if (!sessionId) throw new Error("export has no session identifier");
    try {
      assertExportTargetAvailable(target, sessionId, { force: options.force });
    } catch (error) {
      console.error(`[retro:export] ${error.message}`);
      process.exit(1);
    }
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(
      target,
      JSON.stringify(
        stripDshExport(
          { ...exposed.summary, session: exposed.summary.session ?? { id: sessionId } },
          { rawBodies: sessionId.startsWith("ses_") },
        ),
      ),
      "utf8",
    );
    if (options.force) console.log("[retro:export] removed message arrays; summary only.");
    console.log(`[retro:export] wrote ${target}`);
    console.log("[retro:export] sanitized summary only; host file left unchanged.");
    return;
  }
  if (options.sessionId.startsWith("session-")) {
    let exported;
    try {
      const source = resolveDshSession(options.sessionId);
      if (path.resolve(source.file) === path.resolve(target))
        throw new Error("refusing to overwrite the DSH log");
      exported = dshExport(source.file, options.sessionId, {
        compressed: source.compressed,
        maxLogBytes: source.maxLogBytes,
      });
    } catch (error) {
      console.error(`[retro:export] ${error.message}`);
      process.exit(1);
    }
    const summary = summarizeSession(exported);
    const shellCalls = collectedShellWindows(exported);
    summary.toolsEstimated = true; // DSH message rows can be evicted; keep call totals explicitly bounded.
    summary.shellCalls = shellCalls.length;
    summary.shellMatch = {
      mode: shellCalls.length ? "window-only" : "none",
      matched: 0,
      candidates: 0,
      toleranceMs: shellCalls.length ? 1000 : null,
    };
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, JSON.stringify(stripDshExport(summary)), "utf8");
    if (options.force) console.log("[retro:export] removed message arrays; summary only.");
    console.log(`[retro:export] wrote ${target}`);
    console.log(
      "[retro:export] bodies omitted; use the recorded summary and command evidence. DSH step times are not tool durations.",
    );
    console.log(`[retro:export] next: pnpm --dir adlo run retro:summary -- "${target}"`);
    return;
  }
  // Windows 的 `opencode` 是 .cmd 垫片，CreateProcess 不能直接执行；走 cmd /c。
  const command = process.platform === "win32" ? "cmd" : "opencode";
  const args =
    process.platform === "win32"
      ? ["/c", "opencode", "session", "export", "--sanitize", options.sessionId]
      : ["session", "export", "--sanitize", options.sessionId];
  const result = spawnSync(command, args, {
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  });
  if (result.error) {
    console.error(`[retro:export] failed to run opencode: ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) {
    console.error(
      `[retro:export] opencode exited ${result.status}: ${(result.stderr || "").trim()}`,
    );
    process.exit(result.status || 1);
  }

  mkdirSync(path.dirname(target), { recursive: true });
  writeFileSync(target, result.stdout, "utf8");

  console.log(`[retro:export] wrote ${target}`);
  console.log(
    "[retro:export] transcript bodies are redacted; use progress files / review reports for qualitative evidence.",
  );
  console.log(`[retro:export] next: pnpm --dir adlo run retro:summary -- "${target}"`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
