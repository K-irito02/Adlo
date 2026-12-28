#!/usr/bin/env node
/**
 * Assemble an `Adlo Browser Engine/` stage directory from an extracted CEF 158
 * Windows x64 minimal build and the Adlo wrapper binary/library, then leave it
 * ready for `package-browser-engine.mjs` + `env-deps.json`. (ADR-0072 / Slice 3)
 *
 * Usage:
 *   node scripts/assemble-browser-engine-stage.mjs \
 *     --cef <extracted cef_windows_x86_64/Release> \
 *     --wrapper <adlo-browser-engine.exe> \
 *     --wrapper-dll <adlo_browser_engine.dll> \
 *     --out <stage-dir>
 */
import { copyFileSync, existsSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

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

export function assembleStage({ cefDir, wrapperExe, wrapperDll, outDir }) {
  if (!existsSync(cefDir) || !readdirSync(cefDir).length) {
    throw new Error(`extracted CEF release directory is empty or missing: ${cefDir}`);
  }
  requiredWrapper(wrapperExe, wrapperDll);
  const missingCef = CEF_RUNTIME_FILES.filter((name) => !existsSync(path.join(cefDir, name)));
  if (missingCef.length > 0) {
    throw new Error(`CEF release is missing runtime files: ${missingCef.join(", ")}`);
  }
  const bundle = path.join(outDir, STAGE_BUNDLE_DIR);
  rmSync(bundle, { recursive: true, force: true });
  mkdirSync(bundle, { recursive: true });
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
  return { bundle, locales };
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
      "usage: node scripts/assemble-browser-engine-stage.mjs --cef <dir> --wrapper <exe> --wrapper-dll <dll> --out <stage>",
    );
    process.exit(2);
  }
  try {
    const result = assembleStage({
      cefDir: path.resolve(args.cef),
      wrapperExe: path.resolve(args.wrapper),
      wrapperDll: path.resolve(args["wrapper-dll"]),
      outDir: path.resolve(args.out),
    });
    console.log(JSON.stringify(result, null, 2));
  } catch (error) {
    console.error(
      `assemble-browser-engine-stage: ${error instanceof Error ? error.message : String(error)}`,
    );
    process.exit(1);
  }
}
