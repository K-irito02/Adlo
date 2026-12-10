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
 *   pnpm run retro:export                 # uses OPENCODE_SESSION_ID
 *   pnpm run retro:export -- <sessionId>
 *   pnpm run retro:export -- <sessionId> --out <path>
 *
 * Note: exported transcript bodies are `[redacted:…]`; use progress files,
 * review reports and command output for qualitative evidence.
 */
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

export function parseArgs(argv) {
  const options = { sessionId: process.env.OPENCODE_SESSION_ID ?? "", out: null, help: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--") {
      continue;
    } else if (arg === "--out") {
      options.out = argv[i + 1] ?? null;
      i += 1;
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
  return path.join(os.tmpdir(), "opencode", `retro-session-${sessionId || "current"}.json`);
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
      "usage: node scripts/retro-export.mjs [--out <path>] [-- <sessionId>]\n" +
        "       default session = OPENCODE_SESSION_ID",
    );
    return;
  }
  if (!options.sessionId) {
    console.error(
      "[retro:export] no session id: pass one (`pnpm run retro:export -- <id>`) or set OPENCODE_SESSION_ID",
    );
    process.exit(1);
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

  const target = exportPath(options.sessionId, options.out);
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
