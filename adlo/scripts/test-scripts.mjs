#!/usr/bin/env node
/**
 * Run all repo-level script tests (`adlo/scripts/*.test.mjs`).
 */
import { existsSync, readdirSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const adloRoot = path.join(repoRoot, "adlo");

function collect(dir) {
  if (!existsSync(dir)) {
    return [];
  }
  return readdirSync(dir)
    .filter((name) => name.endsWith(".test.mjs"))
    .sort()
    .map((name) => path.join(dir, name));
}

const files = collect(path.join(adloRoot, "scripts"));
if (files.length === 0) {
  console.log("[test:scripts] no script tests found, skipped");
  process.exit(0);
}
const result = spawnSync(process.execPath, ["--test", ...files], {
  cwd: adloRoot,
  stdio: "inherit",
});
process.exit(result.status ?? 1);
