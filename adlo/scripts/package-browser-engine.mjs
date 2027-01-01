#!/usr/bin/env node
/**
 * Package an Adlo Browser Engine stage into the Windows x64 release artifact and
 * Adlo release index consumed by `adlo-adapters::environment` (ADR-0072).
 *
 * Usage:
 *   node scripts/package-browser-engine.mjs --stage <dir> --out <dir>
 *        [--version 158.0.7-77] [--base-url https://host/releases]
 *
 * `--stage` must contain `Adlo Browser Engine/` with the engine executables and
 * CEF runtime files checked by `adlo-domain::environment::CEF_REQUIRED_FILES`,
 * plus a `VERSION` file equal to the CEF build (`158.1.0`, `CEF_BASELINE`).
 * The package index `version` is the engine release version (`158.0.7-77`);
 * `VERSION` in the stage is the CEF build baseline (`158.1.0`). Keeping these
 * distinct matters because `meets_baseline("158.0.7-77", "158.1.0")` is false.
 * Output: `adlo-browser-engine-windows-x64.zip` + `index.json` in `--out`.
 */
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..");
const manifestPath = path.join(repoRoot, "resources", "env-baseline.json");

const REQUIRED_REL = JSON.parse(
  readFileSync(path.join(repoRoot, "resources", "cef-required-files.json"), "utf8"),
);
export const TARGET_WINDOWS_X64 = "windows-x64";
export const ARTIFACT_NAME = "adlo-browser-engine-windows-x64.zip";

function crc32(buffer) {
  let crc = 0xffffffff;
  for (let i = 0; i < buffer.length; i += 1) {
    crc ^= buffer[i];
    for (let bit = 0; bit < 8; bit += 1) {
      crc = crc & 1 ? (crc >>> 1) ^ 0xedb88320 : crc >>> 1;
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function collectFiles(dir, base = dir) {
  const out = [];
  for (const name of readdirSync(dir).sort()) {
    const full = path.join(dir, name);
    const stat = statSync(full);
    if (stat.isDirectory()) {
      out.push(...collectFiles(full, base));
    } else if (stat.isFile()) {
      out.push({ path: full, name: path.relative(base, full).split(path.sep).join("/") });
    }
  }
  return out;
}

function buildStoredZip(files) {
  const chunks = [];
  const central = [];
  let offset = 0;
  for (const file of files) {
    const data = readFileSync(file.path);
    const name = Buffer.from(file.name, "utf8");
    const crc = crc32(data);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0, 6);
    local.writeUInt16LE(0, 8); // stored
    local.writeUInt16LE(0, 10);
    local.writeUInt16LE(0, 12);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(data.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(name.length, 26);
    local.writeUInt16LE(0, 28);
    chunks.push(local, name, data);

    const entry = Buffer.alloc(46);
    entry.writeUInt32LE(0x02014b50, 0);
    entry.writeUInt16LE(20, 4);
    entry.writeUInt16LE(20, 6);
    entry.writeUInt16LE(0, 8);
    entry.writeUInt16LE(0, 10);
    entry.writeUInt16LE(0, 12);
    entry.writeUInt16LE(0, 14);
    entry.writeUInt32LE(crc, 16);
    entry.writeUInt32LE(data.length, 20);
    entry.writeUInt32LE(data.length, 24);
    entry.writeUInt16LE(name.length, 28);
    entry.writeUInt16LE(0, 30);
    entry.writeUInt16LE(0, 32);
    entry.writeUInt16LE(0, 34);
    entry.writeUInt16LE(0, 36);
    entry.writeUInt32LE(0, 38);
    entry.writeUInt32LE(offset, 42);
    central.push(entry, name);
    offset += local.length + name.length + data.length;
  }
  const centralSize = central.reduce((sum, part) => sum + part.length, 0);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(0, 4);
  end.writeUInt16LE(0, 6);
  end.writeUInt16LE(files.length, 8);
  end.writeUInt16LE(files.length, 10);
  end.writeUInt32LE(centralSize, 12);
  end.writeUInt32LE(offset, 16);
  end.writeUInt16LE(0, 20);
  return Buffer.concat([...chunks, ...central, end]);
}

export function validateStage(stageDir) {
  const missing = REQUIRED_REL.filter((rel) => !existsSync(path.join(stageDir, rel)));
  if (missing.length > 0) {
    throw new Error(`stage is missing required engine files: ${missing.join(", ")}`);
  }
  const manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  if (!manifest.cef || typeof manifest.cef.version !== "string") {
    throw new Error("env-baseline.json is missing the cef baseline section");
  }
  const versionPath = path.join(stageDir, "VERSION");
  if (!existsSync(versionPath)) {
    throw new Error(
      `stage is missing VERSION (expected CEF build ${manifest.cef.cef_build ?? "158.1.0"})`,
    );
  }
  const stageVersion = readFileSync(versionPath, "utf8").split(/\r?\n/, 1)[0]?.trim() ?? "";
  if (!stageVersion) {
    throw new Error("stage VERSION is empty");
  }
  const expected = manifest.cef.cef_build;
  if (typeof expected === "string" && stageVersion !== expected) {
    throw new Error(
      `stage VERSION ${stageVersion} does not match CEF baseline ${expected} (engine release ${manifest.cef.version})`,
    );
  }
  return REQUIRED_REL;
}

export function packageEngine({ stageDir, outDir, version = "158.0.7-77", baseUrl = "" }) {
  validateStage(stageDir);
  mkdirSync(outDir, { recursive: true });
  const files = collectFiles(stageDir);
  const zip = buildStoredZip(files);
  const zipPath = path.join(outDir, ARTIFACT_NAME);
  writeFileSync(zipPath, zip);
  const sha256 = createHash("sha256").update(zip).digest("hex");
  const url = baseUrl ? `${baseUrl.replace(/\/$/, "")}/${ARTIFACT_NAME}` : ARTIFACT_NAME;
  const index = {
    version,
    targets: {
      [TARGET_WINDOWS_X64]: { url, size: zip.length, sha256 },
    },
  };
  const indexPath = path.join(outDir, "index.json");
  writeFileSync(indexPath, `${JSON.stringify(index, null, 2)}\n`);
  return { zipPath, indexPath, index };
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
  if (!args.stage || !args.out) {
    console.error(
      "usage: node scripts/package-browser-engine.mjs --stage <dir> --out <dir> [--version <v>] [--base-url <url>]",
    );
    process.exit(2);
  }
  try {
    const result = packageEngine({
      stageDir: path.resolve(args.stage),
      outDir: path.resolve(args.out),
      version: args.version,
      baseUrl: args["base-url"],
    });
    console.log(JSON.stringify(result.index, null, 2));
  } catch (error) {
    console.error(
      `package-browser-engine: ${error instanceof Error ? error.message : String(error)}`,
    );
    process.exit(1);
  }
}
