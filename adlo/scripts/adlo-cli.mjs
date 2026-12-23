#!/usr/bin/env node
/**
 * Root-level thin wrapper for commands that belong in `adlo/`:
 *   pnpm run adlo -- <adlo-package-script> [args...]
 *   pnpm run adlo -- cargo <cargo args...>
 *   pnpm run adlo -- pnpm <pnpm args...>
 *   pnpm run adlo -- node <script args...>
 *
 * Avoids `ENOENT adlo/adlo` / `root/frontend` cwd mistakes when switching
 * between repo root and `adlo/`.
 */
import { spawnSync } from "node:child_process";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const SCRIPT_PATH = fileURLToPath(import.meta.url);
export const ADLO_DIR = path.resolve(path.dirname(SCRIPT_PATH), "..");

export function parseWrapperArgs(argv) {
  const args = [...argv];
  if (args[0] === "--") args.shift();
  if (args.length === 0 || args[0] === "--help" || args[0] === "-h") {
    return { help: true, command: null, args: [] };
  }
  const [first, ...rest] = args;
  if (["cargo", "pnpm", "node"].includes(first)) {
    return { help: false, command: first, args: rest };
  }
  return { help: false, command: "pnpm", args: ["run", first, ...rest] };
}

function main() {
  const parsed = parseWrapperArgs(process.argv.slice(2));
  if (parsed.help) {
    console.log(
      [
        "usage: pnpm run adlo -- <adlo-script> [args...]",
        "       pnpm run adlo -- cargo <args...>",
        "       pnpm run adlo -- pnpm <args...>",
        "       pnpm run adlo -- node <args...>",
        "Runs the command with cwd resolved to <repo>/adlo.",
      ].join("\n"),
    );
    return;
  }
  const result = spawnSync(parsed.command, parsed.args, {
    cwd: ADLO_DIR,
    stdio: "inherit",
    shell: process.platform === "win32",
    env: process.env,
  });
  if (result.error) {
    console.error(`[adlo-cli] failed to run ${parsed.command}: ${result.error.message}`);
    process.exit(1);
  }
  process.exit(result.status ?? 1);
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === SCRIPT_PATH.toLowerCase();
if (isMain) main();
