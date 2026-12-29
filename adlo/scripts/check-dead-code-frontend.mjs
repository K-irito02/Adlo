#!/usr/bin/env node
/**
 * Run the legacy frontend dead-code gate while the React transition shell is
 * still present. Once `adlo/frontend` is removed (Slice 8), this becomes a
 * no-op so `check:fast` keeps working for the Rune-only workspace.
 */
import { existsSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const script = path.join(repoRoot, "adlo/frontend/scripts/check-dead-code.mjs");

if (!existsSync(script)) {
  console.log("[check-dead-code] frontend not present, skipped");
  process.exit(0);
}

const result = spawnSync(process.execPath, [script, ...process.argv.slice(2)], {
  cwd: path.join(repoRoot, "adlo"),
  stdio: "inherit",
});
process.exit(result.status ?? 1);
