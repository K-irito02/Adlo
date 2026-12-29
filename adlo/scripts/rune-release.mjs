#!/usr/bin/env node
/**
 * End-to-end local Rune release flow (Slice 8): sign the NSIS installer with
 * the minisign key, verify the signature with the configured public key, then
 * emit dual-source `latest.json` manifests and checksums.
 *
 * Usage:
 *   node scripts/rune-release.mjs --version <v> --installer <setup.exe> \
 *     --seed <b64|@file> [--notes-file <path>] [--pub-date <iso>] \
 *     [--out <dir>] [--host both|gitee|github] [--skip-verify]
 */
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { buildManifest, downloadUrl, sha256Line } from "./release/manifest.mjs";
import { assertMainWorktree } from "./release/main-worktree.mjs";
import { defaultPubkey, verifyRuneSignature } from "./rune-verify-signature.mjs";
import { parseSeed, signInstaller } from "./rune-sign.mjs";

const adloRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function parseReleaseArgs(argv) {
  const out = { host: "both", skipVerify: false };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    const next = argv[index + 1] ?? null;
    if (arg === "--version") {
      out.version = next;
      index += 1;
    } else if (arg === "--installer") {
      out.installer = next;
      index += 1;
    } else if (arg === "--seed") {
      out.seed = next;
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
    } else if (arg === "--skip-verify") {
      out.skipVerify = true;
    }
  }
  return out;
}

export function sha256Hex(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

/**
 * Pure release build: signs `data`, verifies it, and returns the signature
 * plus the dual-source manifests and checksum. Throws on signature mismatch.
 */
export function buildRuneRelease({
  version,
  data,
  installerName,
  seed,
  pubkeyB64,
  notes = "",
  pubDate = null,
  host = "both",
  fileName = installerName,
  timestamp = Math.floor(Date.now() / 1000),
  verify = true,
}) {
  const signed = signInstaller({
    data,
    seed,
    pubkeyB64,
    version,
    fileName,
    timestamp,
  });
  if (verify) {
    const checked = verifyRuneSignature({
      data,
      signatureText: signed.signatureText,
      pubkeyB64,
    });
    if (!checked.ok) {
      throw new Error(`rune release signature verification failed: ${checked.reason}`);
    }
  }
  const hosts = host === "both" ? ["gitee", "github"] : [host];
  const manifests = {};
  for (const source of hosts) {
    manifests[source] = buildManifest({
      version,
      notes,
      pubDate,
      url: downloadUrl(source, version, installerName),
      signature: signed.signatureB64,
    });
  }
  return {
    signed,
    manifests,
    checksum: sha256Line(installerName, sha256Hex(data)),
  };
}

function main() {
  const args = parseReleaseArgs(process.argv.slice(2));
  if (!args.version || !args.installer || !args.seed) {
    console.error(
      "usage: node scripts/rune-release.mjs --version <v> --installer <setup.exe> --seed <b64|@file> [--notes-file <path>] [--pub-date <iso>] [--out <dir>] [--host both|gitee|github]",
    );
    process.exit(1);
  }
  try {
    assertMainWorktree(path.resolve(adloRoot, ".."), "rune:release");
  } catch (error) {
    console.error(`[rune:release] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
  const installerPath = path.resolve(args.installer);
  if (!existsSync(installerPath)) {
    console.error(`[rune:release] installer not found: ${installerPath}`);
    process.exit(1);
  }
  const installerName = path.basename(installerPath);
  const data = readFileSync(installerPath);
  const seed = parseSeed(args.seed);
  const pubkeyB64 = defaultPubkey();
  const notes = args.notesFile ? readFileSync(path.resolve(args.notesFile), "utf8") : "";
  let result;
  try {
    result = buildRuneRelease({
      version: args.version,
      data,
      installerName,
      seed,
      pubkeyB64,
      notes,
      pubDate: args.pubDate ?? null,
      host: args.host,
      verify: !args.skipVerify,
    });
  } catch (error) {
    console.error(`[rune:release] ${error instanceof Error ? error.message : String(error)}`);
    process.exit(1);
  }
  const outDir = args.outDir ? path.resolve(args.outDir) : path.dirname(installerPath);
  mkdirSync(outDir, { recursive: true });
  const sigPath = path.join(outDir, `${installerName}.sig`);
  writeFileSync(sigPath, `${result.signed.signatureB64}\n`, "utf8");
  for (const [host, manifest] of Object.entries(result.manifests)) {
    const fileName = args.host === "both" ? `latest-${host}.json` : "latest.json";
    const manifestPath = path.join(outDir, fileName);
    writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
    console.log(`[rune:release] wrote ${manifestPath}`);
  }
  const shaPath = path.join(outDir, `${installerName}.sha256`);
  writeFileSync(shaPath, `${result.checksum}\n`, "utf8");
  writeFileSync(
    path.join(outDir, "rune-release.json"),
    `${JSON.stringify(
      {
        version: args.version,
        installer: installerName,
        signature: path.basename(sigPath),
        keyId: result.signed.keyId,
        trustedComment: result.signed.trustedComment,
        hosts: Object.keys(result.manifests),
        verified: !args.skipVerify,
      },
      null,
      2,
    )}\n`,
    "utf8",
  );
  console.log(`[rune:release] wrote ${sigPath}`);
  console.log(`[rune:release] wrote ${shaPath}`);
  console.log(
    `[rune:release] keyId=${result.signed.keyId} hosts=${Object.keys(result.manifests).join(",")}`,
  );
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
