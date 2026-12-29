#!/usr/bin/env node
/**
 * Generate `latest.json` update manifests and checksum for the Rune installer
 * (Slice 8). Reuses the existing release manifest contract (ADR-0026):
 *   { version, notes, pub_date, platforms: { "windows-x86_64": { url, signature } } }
 *
 * Usage:
 *   node scripts/rune-manifest.mjs \
 *     --version 0.3.0 --installer <path> --signature <base64|@file> \
 *     [--notes-file <path>] [--pub-date <iso>] [--out <dir>] [--host both|gitee|github]
 */
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { buildManifest, downloadUrl, sha256Line } from "./release/manifest.mjs";

export function parseManifestArgs(argv) {
  const out = { host: "both", outDir: null };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    const next = argv[index + 1] ?? null;
    if (arg === "--version") {
      out.version = next;
      index += 1;
    } else if (arg === "--installer") {
      out.installer = next;
      index += 1;
    } else if (arg === "--signature") {
      out.signature = next;
      index += 1;
    } else if (arg === "--notes-file") {
      out.notesFile = next;
      index += 1;
    } else if (arg === "--pub-date") {
      out.pubDate = next;
      index += 1;
    } else if (arg === "--out") {
      out.outDir = next;
      index += 1;
    } else if (arg === "--host") {
      out.host = next === "gitee" || next === "github" ? next : "both";
      index += 1;
    }
  }
  return out;
}

export function readSignature(value) {
  if (!value) {
    throw new Error("missing --signature (base64 or @file)");
  }
  if (value.startsWith("@")) {
    return readFileSync(value.slice(1), "utf8").trim();
  }
  return value.trim();
}

export function sha256Hex(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

export function buildRuneManifests({
  version,
  notes = "",
  pubDate = null,
  installerName,
  signature,
  host = "both",
}) {
  const hosts = host === "both" ? ["gitee", "github"] : [host];
  const manifests = {};
  for (const source of hosts) {
    const url = downloadUrl(source, version, installerName);
    manifests[source] = buildManifest({ version, notes, pubDate, url, signature });
  }
  return manifests;
}

function main() {
  const args = parseManifestArgs(process.argv.slice(2));
  if (!args.version || !args.installer) {
    console.error(
      "usage: node scripts/rune-manifest.mjs --version <v> --installer <path> --signature <b64|@file>",
    );
    process.exit(1);
  }
  const installerPath = path.resolve(args.installer);
  if (!existsSync(installerPath)) {
    console.error(`[rune:manifest] installer not found: ${installerPath}`);
    process.exit(1);
  }
  const bytes = readFileSync(installerPath);
  const installerName = path.basename(installerPath);
  const signature = readSignature(args.signature);
  const notes = args.notesFile ? readFileSync(path.resolve(args.notesFile), "utf8") : "";
  const manifests = buildRuneManifests({
    version: args.version,
    notes,
    pubDate: args.pubDate ?? null,
    installerName,
    signature,
    host: args.host,
  });
  const outDir = args.outDir ? path.resolve(args.outDir) : path.dirname(installerPath);
  mkdirSync(outDir, { recursive: true });
  for (const [host, manifest] of Object.entries(manifests)) {
    const fileName = args.host === "both" ? `latest-${host}.json` : "latest.json";
    const outPath = path.join(outDir, fileName);
    writeFileSync(outPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    console.log(`[rune:manifest] wrote ${outPath}`);
  }
  const shaPath = path.join(outDir, `${installerName}.sha256`);
  writeFileSync(shaPath, `${sha256Line(installerName, sha256Hex(bytes))}\n`, "utf8");
  console.log(`[rune:manifest] wrote ${shaPath}`);
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
