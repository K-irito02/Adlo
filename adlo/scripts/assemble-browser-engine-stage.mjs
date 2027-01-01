#!/usr/bin/env node
/**
 * Assemble an `Adlo Browser Engine/` stage directory from an extracted CEF 158
 * Windows x64 minimal build and the Adlo wrapper binary/library, then leave it
 * ready for `package-browser-engine.mjs`. The stage root is also a valid Adlo
 * CEF distribution: it carries `VERSION` with the CEF build (`158.1.0`, the
 * Adlo `CEF_BASELINE`), matching `adlo-domain` / `adlo-adapters`. (ADR-0072)
 *
 * Usage:
 *   node scripts/assemble-browser-engine-stage.mjs \
 *     --cef <extracted cef build Release dir or extracted root> \
 *     --wrapper <adlo-browser-engine.exe> \
 *     --out <stage-dir> [--version 158.1.0]
 */
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const baseline = JSON.parse(readFileSync(path.join(repoRoot, "resources", "env-baseline.json"), "utf8"));

/** CEF build version required by `adlo-domain::environment::CEF_BASELINE`. */
export const CEF_BUILD_VERSION = baseline.cef?.cef_build ?? "158.1.0";
export const STAGE_VERSION_FILE = "VERSION";
export const STAGE_BUNDLE_DIR = "Adlo Browser Engine";
export const CEF_RUNTIME_FILES = [
  "libcef.dll",
  "dxcompiler.dll",
  "resources.pak",
  "icudtl.dat",
  "chrome_200_percent.pak",
  "v8_context_snapshot.bin",
  "chrome_100_percent.pak",
  "CREDITS.html",
  "LICENSE.txt",
];

function requiredFile(file, label) {
  if (!file || !existsSync(file)) {
    throw new Error(`${label} not found: ${file}`);
  }
}

export function resolveCefSources(cefInput) {
  if (!existsSync(cefInput) || !readdirSync(cefInput).length) {
    throw new Error(`extracted CEF directory is empty or missing: ${cefInput}`);
  }
  // Accept either the extracted CEF root (with Release/ and Resources/) or the
  // Release directory itself (Resources is then its sibling).
  const releaseDir = existsSync(path.join(cefInput, "Release", "libcef.dll"))
    ? path.join(cefInput, "Release")
    : cefInput;
  const resourceCandidates = [
    path.join(cefInput, "Resources"),
    path.join(path.dirname(cefInput), "Resources"),
    releaseDir,
  ];
  const resourcesDir = resourceCandidates.find((dir) => existsSync(path.join(dir, "resources.pak"))) ?? releaseDir;
  const localesDir = [path.join(resourcesDir, "locales"), path.join(releaseDir, "locales")].find((dir) =>
    existsSync(dir),
  );
  const rootDir = existsSync(path.join(cefInput, "Release")) ? cefInput : path.dirname(releaseDir);
  return { rootDir, releaseDir, resourcesDir, localesDir };
}

export function assembleStage({
  cefDir,
  wrapperExe,
  outDir,
  version = CEF_BUILD_VERSION,
}) {
  requiredFile(wrapperExe, "wrapper input");
  const { rootDir, releaseDir, resourcesDir, localesDir } = resolveCefSources(cefDir);
  const runtimeSource = (name) => {
    for (const dir of [resourcesDir, releaseDir, rootDir]) {
      const candidate = path.join(dir, name);
      if (existsSync(candidate)) return candidate;
    }
    return path.join(releaseDir, name);
  };
  const missingCef = CEF_RUNTIME_FILES.filter((name) => !existsSync(runtimeSource(name)));
  if (missingCef.length > 0) {
    throw new Error(`CEF release is missing runtime files: ${missingCef.join(", ")}`);
  }
  mkdirSync(outDir, { recursive: true });
  const bundle = path.join(outDir, STAGE_BUNDLE_DIR);
  rmSync(bundle, { recursive: true, force: true });
  mkdirSync(bundle, { recursive: true });
  // `validate_cef_distribution` reads `VERSION` (or the numeric directory name)
  // and compares it to `CEF_BASELINE` (`158.1.0`), not the engine release
  // version (`158.0.7-77`).
  writeFileSync(path.join(outDir, STAGE_VERSION_FILE), `${version}\n`);
  for (const name of CEF_RUNTIME_FILES) {
    copyFileSync(runtimeSource(name), path.join(bundle, name));
  }
  // The engine (built with the `cef` feature) doubles as the CEF subprocess
  // bootstrap; CEF requires it to be named `adlo-browser-engine.exe`.
  copyFileSync(wrapperExe, path.join(bundle, "adlo-browser-engine.exe"));
  const extraRuntime = [
    "chrome_elf.dll",
    "d3dcompiler_47.dll",
    "vk_swiftshader_icd.json",
    "vk_swiftshader.dll",
    "vulkan-1.dll",
  ];
  for (const name of extraRuntime) {
    const source = path.join(releaseDir, name);
    if (existsSync(source)) copyFileSync(source, path.join(bundle, name));
  }
  let locales = 0;
  if (localesDir && existsSync(localesDir)) {
    const target = path.join(bundle, "locales");
    mkdirSync(target, { recursive: true });
    for (const name of readdirSync(localesDir).filter((entry) => entry.endsWith(".pak"))) {
      copyFileSync(path.join(localesDir, name), path.join(target, name));
      locales += 1;
    }
  }
  return { bundle, locales, version };
}

function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const key = argv[i];
    if (!key.startsWith("--")) continue;
    args[key.slice(2)] = argv[i + 1];
    i += 1;
  }
  return args;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = parseArgs(process.argv.slice(2));
  if (!args.cef || !args.wrapper || !args.out) {
    console.error(
      "usage: node scripts/assemble-browser-engine-stage.mjs --cef <dir> --wrapper <exe> --out <stage> [--version 158.1.0]",
    );
    process.exit(2);
  }
  try {
    const result = assembleStage({
      cefDir: path.resolve(args.cef),
      wrapperExe: path.resolve(args.wrapper),
      outDir: path.resolve(args.out),
      version: args.version ?? CEF_BUILD_VERSION,
    });
    console.log(JSON.stringify(result, null, 2));
  } catch (error) {
    console.error(
      `assemble-browser-engine-stage: ${error instanceof Error ? error.message : String(error)}`,
    );
    process.exit(1);
  }
}
