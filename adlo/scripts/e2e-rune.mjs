#!/usr/bin/env node
/**
 * Rune desktop-end-to-end smoke: build the Rune shell binary (unless
 * `ADLO_RUNE_BIN`/`--skip-build` is provided), then run every headless scene
 * with `--tree` and verify the rendered accessibility tree is non-empty.
 */
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const adloRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const SCENES = ["shell", "ready", "wizard", "workspace", "terminal", "browser", "error"];

export function parseE2eArgs(argv) {
  return {
    skipBuild: argv.includes("--skip-build"),
    scenes: SCENES,
  };
}

function run(command, args, options) {
  return spawnSync(command, args, { encoding: "utf8", ...options });
}

function resolveBinary(skipBuild) {
  const configured = process.env.ADLO_RUNE_BIN;
  if (configured) return configured;
  const exe = path.join(
    adloRoot,
    "target",
    "debug",
    process.platform === "win32" ? "adlo-rune.exe" : "adlo-rune",
  );
  if (!skipBuild) {
    const build = run("cargo", ["build", "-p", "adlo-rune", "--bin", "adlo-rune"], {
      cwd: adloRoot,
      stdio: "inherit",
    });
    if (build.status !== 0) {
      throw new Error(`cargo build failed with status ${build.status}`);
    }
  }
  if (!existsSync(exe)) {
    throw new Error(`missing Rune binary: ${exe}`);
  }
  return exe;
}

export function runRuneE2e({ skipBuild = false } = {}) {
  const binary = resolveBinary(skipBuild);
  const tempRoot = mkdtempSync(path.join(tmpdir(), "adl-rune-e2e-"));
  const results = [];
  try {
    for (const scene of SCENES) {
      const treePath = path.join(tempRoot, `tree-${scene}.json`);
      const result = run(binary, ["--scene", scene, "--tree", treePath], {
        cwd: adloRoot,
        timeout: 60_000,
      });
      if (result.status !== 0) {
        throw new Error(`scene ${scene} exited ${result.status}: ${result.stderr || ""}`);
      }
      if (!existsSync(treePath)) {
        throw new Error(`scene ${scene} did not write ${treePath}`);
      }
      const text = readFileSync(treePath, "utf8");
      const tree = JSON.parse(text);
      if (!tree || typeof tree !== "object" || Object.keys(tree).length === 0) {
        throw new Error(`scene ${scene} rendered an empty tree`);
      }
      results.push({ scene, bytes: text.length });
    }
    return results;
  } finally {
    rmSync(tempRoot, { recursive: true, force: true });
  }
}

function main() {
  const args = parseE2eArgs(process.argv.slice(2));
  try {
    const results = runRuneE2e(args);
    for (const item of results) {
      console.log(`[e2e:rune] scene=${item.scene} OK bytes=${item.bytes}`);
    }
  } catch (error) {
    console.error(`[e2e:rune] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
