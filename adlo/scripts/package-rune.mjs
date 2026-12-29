#!/usr/bin/env node
/**
 * Rune release staging (Slice 8): build `adl-server`, `adlo-rune` and the
 * `adlo-media-session` helper, then copy them + bundled resources into an
 * output directory with a version manifest. This replaces the Tauri externalBin
 * staging for the Rune shell.
 *
 * Usage:
 *   node scripts/package-rune.mjs [--profile debug|release] [--out <dir>] [--skip-build]
 */
import { cpSync, copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const adloRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function parsePackageArgs(argv) {
  let profile = "debug";
  let outDir = null;
  let skipBuild = false;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--profile") {
      profile = argv[index + 1] === "release" ? "release" : "debug";
      index += 1;
    } else if (arg === "--out") {
      outDir = argv[index + 1] ?? null;
      index += 1;
    } else if (arg === "--skip-build") {
      skipBuild = true;
    }
  }
  return { profile, outDir, skipBuild };
}

export function readRuneConfig(root = adloRoot) {
  const raw = readFileSync(path.join(root, "rune-app", "rune.conf.json"), "utf8");
  return JSON.parse(raw);
}

export function resolvePackagePlan({
  profile = "debug",
  outDir = null,
  platform = process.platform,
  root = adloRoot,
  targetDir = null,
} = {}) {
  const suffix = platform === "win32" ? ".exe" : "";
  const resolvedProfile = profile === "release" ? "release" : "debug";
  const target = targetDir ?? path.join(root, "target");
  const out = outDir ? path.resolve(root, outDir) : path.join(root, "rune-app", "package");
  const binaries = ["adl-server", "adlo-rune", "adlo-media-session", "adlo-pdf-render"].map(
    (name) => ({
      name,
      source: path.join(target, resolvedProfile, `${name}${suffix}`),
      dest: path.join(out, `${name}${suffix}`),
    }),
  );
  const resourcesDir = path.join(root, "resources");
  return { profile: resolvedProfile, outDir: out, binaries, resourcesDir };
}

export function renderManifest({ config, profile, files }) {
  return `${JSON.stringify(
    {
      productName: config.productName ?? "Adlo",
      version: config.version ?? "0.0.0",
      identifier: config.identifier ?? "com.adlo.app",
      profile,
      files,
    },
    null,
    2,
  )}\n`;
}

function main() {
  const args = parsePackageArgs(process.argv.slice(2));
  const config = readRuneConfig();
  const plan = resolvePackagePlan({
    profile: args.profile,
    outDir: args.outDir,
    targetDir: process.env.CARGO_TARGET_DIR || null,
    root: adloRoot,
  });
  if (!args.skipBuild) {
    const sidecarScript = path.join(adloRoot, "scripts", "build-stage-sidecar.ps1");
    const sidecar = spawnSync(
      "powershell",
      [
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
        sidecarScript,
        "-Profile",
        plan.profile,
      ],
      { cwd: adloRoot, stdio: "inherit" },
    );
    if ((sidecar.status ?? 1) !== 0) {
      process.exit(sidecar.status ?? 1);
    }
    const cargoArgs = [
      "build",
      "-p",
      "adlo-rune",
      "--bin",
      "adlo-rune",
      "--bin",
      "adlo-media-session",
      "--bin",
      "adlo-pdf-render",
      ...(plan.profile === "release" ? ["--release"] : []),
    ];
    const build = spawnSync("cargo", cargoArgs, { cwd: adloRoot, stdio: "inherit" });
    if ((build.status ?? 1) !== 0) {
      process.exit(build.status ?? 1);
    }
  }
  mkdirSync(plan.outDir, { recursive: true });
  const files = [];
  for (const binary of plan.binaries) {
    if (!existsSync(binary.source)) {
      console.error(`[rune:package] missing binary: ${binary.source}`);
      process.exit(1);
    }
    copyFileSync(binary.source, binary.dest);
    files.push(path.basename(binary.dest));
    console.log(`[rune:package] staged ${binary.name} -> ${binary.dest}`);
  }
  if (existsSync(plan.resourcesDir)) {
    const destResources = path.join(plan.outDir, "resources");
    cpSync(plan.resourcesDir, destResources, { recursive: true });
    files.push("resources/");
    console.log(`[rune:package] staged resources -> ${destResources}`);
  }
  const ghosttyDll = path.join(plan.resourcesDir, "libghostty-vt", "x64", "ghostty-vt.dll");
  if (existsSync(ghosttyDll)) {
    const destDll = path.join(plan.outDir, "ghostty-vt.dll");
    copyFileSync(ghosttyDll, destDll);
    files.push("ghostty-vt.dll");
    console.log(`[rune:package] staged ghostty-vt.dll -> ${destDll}`);
  } else {
    console.error(`[rune:package] missing runtime DLL: ${ghosttyDll}`);
    process.exit(1);
  }
  const manifestPath = path.join(plan.outDir, "rune-manifest.json");
  writeFileSync(manifestPath, renderManifest({ config, profile: plan.profile, files }), "utf8");
  console.log(`[rune:package] wrote ${manifestPath}`);
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
