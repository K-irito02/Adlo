#!/usr/bin/env node
/**
 * Fetch and verify the pinned CEF 158.1.0 (CEF 158.0.7) Windows x64 minimal
 * archive from `anomalyco/cef-builds` (ADR-0072). The verified archive is the
 * build input for the Adlo Browser Engine wrapper (`package-browser-engine.mjs`).
 *
 * Usage:
 *   node scripts/fetch-cef-build.mjs [--out <cache-dir>] [--check-only]
 */
import { createHash } from "node:crypto";
import {
  createReadStream,
  createWriteStream,
  existsSync,
  mkdirSync,
  renameSync,
  statSync,
} from "node:fs";
import path from "node:path";
import process from "node:process";
import { pipeline } from "node:stream/promises";
import { Readable } from "node:stream";
import { fileURLToPath } from "node:url";

export const CEF_VERSION_TAG = "158.0.7+g8900448+chromium-158.0.8127.108";
export const CEF_WINDOWS_X64_SHA256 =
  "c489f316efc1eab60e2d3c7b5af6b6431d1216581d21dfd0e54ff6e6248e32a7";
export const CEF_RELEASE_BASE = `https://github.com/anomalyco/cef-builds/releases/download/${CEF_VERSION_TAG}`;
export const CEF_WINDOWS_X64_ARCHIVE = `cef_binary_${CEF_VERSION_TAG}_windows64_minimal.tar.bz2`;

export function archiveUrl(asset = CEF_WINDOWS_X64_ARCHIVE) {
  return `${CEF_RELEASE_BASE}/${asset}`;
}

export async function sha256File(file) {
  const hash = createHash("sha256");
  await pipeline(createReadStream(file), hash);
  return hash.digest("hex");
}

export async function verifyArchive(file, expected = CEF_WINDOWS_X64_SHA256) {
  if (!existsSync(file)) {
    throw new Error(`CEF archive not found: ${file}`);
  }
  const actual = await sha256File(file);
  if (actual !== expected) {
    throw new Error(`CEF archive checksum mismatch: expected ${expected}, got ${actual}`);
  }
  return actual;
}

export async function fetchCefBuild({ outDir, checkOnly = false }) {
  const file = path.join(outDir, CEF_WINDOWS_X64_ARCHIVE);
  if (checkOnly) {
    if (!existsSync(file)) {
      throw new Error(`CEF archive not cached: ${file}`);
    }
    await verifyArchive(file);
    return { file, downloaded: false };
  }
  if (existsSync(file) && statSync(file).size > 0) {
    try {
      await verifyArchive(file);
      return { file, downloaded: false };
    } catch {
      // fall through to re-download
    }
  }
  mkdirSync(outDir, { recursive: true });
  const url = archiveUrl();
  const response = await fetch(url, { redirect: "follow" });
  if (!response.ok || !response.body) {
    throw new Error(`download ${url}: HTTP ${response.status}`);
  }
  const part = `${file}.part`;
  await pipeline(Readable.fromWeb(response.body), createWriteStream(part));
  await verifyArchive(part);
  renameSync(part, file);
  return { file, downloaded: true };
}

function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const key = argv[i];
    if (!key.startsWith("--")) continue;
    if (key === "--check-only") {
      args.checkOnly = true;
      continue;
    }
    args[key.slice(2)] = argv[i + 1];
    i += 1;
  }
  return args;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = parseArgs(process.argv.slice(2));
  const outDir = path.resolve(args.out ?? path.join(process.cwd(), ".cef-builds"));
  try {
    const result = await fetchCefBuild({ outDir, checkOnly: args.checkOnly === true });
    console.log(JSON.stringify({ ...result, sha256: CEF_WINDOWS_X64_SHA256 }, null, 2));
  } catch (error) {
    console.error(`fetch-cef-build: ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
}
