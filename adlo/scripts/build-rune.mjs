#!/usr/bin/env node
/**
 * Rune-only build/stage entrypoint (Slice 8):
 *   cargo build -p adlo-rune --bin adlo-rune --bin adlo-media-session --bin adlo-pdf-render
 * and copy the built binaries into `<out>/` (default `rune-app/dist`).
 *
 * Usage:
 *   node scripts/build-rune.mjs [--profile debug|release] [--out <dir>] [--skip-cargo]
 */
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const adloRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function parseBuildArgs(argv) {
  let profile = "debug";
  let outDir = null;
  let skipCargo = false;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--profile") {
      profile = argv[index + 1] === "release" ? "release" : "debug";
      index += 1;
    } else if (arg === "--out") {
      outDir = argv[index + 1] ?? null;
      index += 1;
    } else if (arg === "--skip-cargo") {
      skipCargo = true;
    }
  }
  return { profile, outDir, skipCargo };
}

export function resolveBuildPlan({
  profile = "debug",
  outDir = null,
  platform = process.platform,
  root = adloRoot,
  targetDir = null,
} = {}) {
  const exeSuffix = platform === "win32" ? ".exe" : "";
  const resolvedProfile = profile === "release" ? "release" : "debug";
  const manifestPath = path.join(root, "Cargo.toml");
  const resolvedTarget = targetDir ?? path.join(root, "target");
  const out = outDir ? path.resolve(root, outDir) : path.join(root, "rune-app", "dist");
  const artifacts = ["adlo-rune", "adlo-media-session", "adlo-pdf-render"].map((name) => ({
    name,
    source: path.join(resolvedTarget, resolvedProfile, `${name}${exeSuffix}`),
    dest: path.join(out, `${name}${exeSuffix}`),
  }));
  return {
    profile: resolvedProfile,
    manifestPath,
    outDir: out,
    artifacts,
    cargoArgs: [
      "build",
      "-p",
      "adlo-rune",
      "--bin",
      "adlo-rune",
      "--bin",
      "adlo-media-session",
      "--bin",
      "adlo-pdf-render",
      ...(resolvedProfile === "release" ? ["--release"] : []),
    ],
  };
}

function main() {
  const args = parseBuildArgs(process.argv.slice(2));
  const plan = resolveBuildPlan({
    profile: args.profile,
    outDir: args.outDir,
    targetDir: process.env.CARGO_TARGET_DIR || null,
    root: adloRoot,
  });
  if (!args.skipCargo) {
    const result = spawnSync("cargo", plan.cargoArgs, {
      cwd: path.dirname(plan.manifestPath),
      stdio: "inherit",
    });
    if ((result.status ?? 1) !== 0) {
      process.exit(result.status ?? 1);
    }
  }
  mkdirSync(plan.outDir, { recursive: true });
  for (const artifact of plan.artifacts) {
    if (!existsSync(artifact.source)) {
      console.error(`[rune:build] missing artifact: ${artifact.source}`);
      process.exit(1);
    }
    copyFileSync(artifact.source, artifact.dest);
    console.log(`[rune:build] staged ${artifact.name} -> ${artifact.dest}`);
  }
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
