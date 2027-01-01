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
 *     --cef <extracted cef_windows_x86_64/Release> \
 *     --wrapper <adlo-browser-engine.exe> \
 *     --wrapper-dll <adlo-browser-engine.dll> \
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

function requiredWrapper(wrapperExe, wrapperDll) {
  for (const file of [wrapperExe, wrapperDll]) {
    if (!existsSync(file)) {
      throw new Error(`wrapper input not found: ${file}`);
    }
  }
}

export function assembleStage({
  cefDir,
  wrapperExe,
  wrapperDll,
  outDir,
  version = CEF_BUILD_VERSION,
}) {
  if (!existsSync(cefDir) || !readdirSync(cefDir).length) {
    throw new Error(`extracted CEF release directory is empty or missing: ${cefDir}`);
  }
  requiredWrapper(wrapperExe, wrapperDll);
  const missingCef = CEF_RUNTIME_FILES.filter((name) => !existsSync(path.join(cefDir, name)));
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
    copyFileSync(path.join(cefDir, name), path.join(bundle, name));
  }
  // The wrapper replaces CEF's bootstrap.exe (same bootstrap role, Adlo identity).
  copyFileSync(wrapperExe, path.join(bundle, "adlo-browser-engine.exe"));
  copyFileSync(wrapperDll, path.join(bundle, "adlo-browser-engine.dll"));
  const chromeElf = path.join(cefDir, "chrome_elf.dll");
  copyFileSync(chromeElf, path.join(bundle, "chrome_elf.dll"));
  let locales = 0;
  const cefLocales = path.join(cefDir, "locales");
  if (existsSync(cefLocales)) {
    const target = path.join(bundle, "locales");
    mkdirSync(target, { recursive: true });
    for (const name of readdirSync(cefLocales).filter((entry) => entry.endsWith(".pak"))) {
      copyFileSync(path.join(cefLocales, name), path.join(target, name));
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
  if (!args.cef || !args.wrapper || !args["wrapper-dll"] || !args.out) {
    console.error(
      "usage: node scripts/assemble-browser-engine-stage.mjs --cef <dir> --wrapper <exe> --wrapper-dll <dll> --out <stage> [--version 158.1.0]",
    );
    process.exit(2);
  }
  try {
    const result = assembleStage({
      cefDir: path.resolve(args.cef),
      wrapperExe: path.resolve(args.wrapper),
      wrapperDll: path.resolve(args["wrapper-dll"]),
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
