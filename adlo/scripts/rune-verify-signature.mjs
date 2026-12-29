#!/usr/bin/env node
/**
 * Verify a minisign/Tauri updater signature for a Rune installer (Slice 8).
 * Mirrors `verify-local-signature.mjs` but reads the key from `rune.conf.json`
 * instead of `src-tauri/tauri.conf.json`.
 *
 * Usage:
 *   node scripts/rune-verify-signature.mjs --installer <setup.exe> --signature <file|base64> [--pubkey <b64|@file>]
 */
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const adloRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

export function defaultPubkey(root = adloRoot) {
  const conf = JSON.parse(fs.readFileSync(path.join(root, "rune-app", "rune.conf.json"), "utf8"));
  const pubkey = conf.updater?.pubkey;
  if (!pubkey) {
    throw new Error("updater.pubkey missing in rune.conf.json");
  }
  return pubkey;
}

export function parsePublicKey(pubkeyB64) {
  const first = Buffer.from(pubkeyB64.trim(), "base64");
  let bin = first;
  const asText = first.toString("utf8");
  if (asText.includes("untrusted comment:")) {
    const lines = asText
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter(Boolean);
    const keyLine = lines.find((line) => !line.startsWith("untrusted comment:")) ?? lines[0];
    bin = Buffer.from(keyLine, "base64");
  }
  if (bin.length < 42) {
    throw new Error("malformed minisign public key");
  }
  return { keyId: bin.subarray(2, 10), pubKey: bin.subarray(10, 42) };
}

export function decodeSignature(signatureText) {
  const lines = signatureText.trim().split(/\r?\n/);
  if (lines.length < 4) {
    throw new Error("malformed signature file");
  }
  const sigBin = Buffer.from(lines[1], "base64");
  if (sigBin.length !== 74) {
    throw new Error("malformed signature payload");
  }
  const trustedPrefix = "trusted comment: ";
  if (!lines[2].startsWith(trustedPrefix)) {
    throw new Error("missing trusted comment");
  }
  const globalSig = Buffer.from(lines[3], "base64");
  if (globalSig.length !== 64) {
    throw new Error("malformed global signature");
  }
  const alg = sigBin.subarray(0, 2).toString();
  if (alg !== "Ed" && alg !== "ED") {
    throw new Error(`unsupported signature algorithm: ${alg}`);
  }
  return {
    alg,
    keyId: sigBin.subarray(2, 10),
    signature: sigBin.subarray(10, 74),
    trustedComment: lines[2].slice(trustedPrefix.length),
    globalSig,
  };
}

export function verifyRuneSignature({ data, signatureText, pubkeyB64 }) {
  const pub = parsePublicKey(pubkeyB64);
  const sig = decodeSignature(signatureText);
  if (!pub.keyId.equals(sig.keyId)) {
    return { ok: false, reason: "key id mismatch", alg: sig.alg, keyId: sig.keyId.toString("hex") };
  }
  const payload = sig.alg === "ED" ? crypto.createHash("blake2b512").update(data).digest() : data;
  const der = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), pub.pubKey]);
  const key = crypto.createPublicKey({ key: der, format: "der", type: "spki" });
  const okData = crypto.verify(null, payload, key, sig.signature);
  const globalMessage = Buffer.concat([sig.signature, Buffer.from(sig.trustedComment, "utf8")]);
  const okGlobal = crypto.verify(null, globalMessage, key, sig.globalSig);
  return {
    ok: okData && okGlobal,
    reason: okData ? (okGlobal ? null : "global signature mismatch") : "signature mismatch",
    alg: sig.alg,
    keyId: sig.keyId.toString("hex"),
    trustedComment: sig.trustedComment,
  };
}

function parseArgs(argv) {
  const out = { pubkey: null };
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--installer") {
      out.installer = argv[index + 1] ?? null;
      index += 1;
    } else if (arg === "--signature") {
      out.signature = argv[index + 1] ?? null;
      index += 1;
    } else if (arg === "--pubkey") {
      out.pubkey = argv[index + 1] ?? null;
      index += 1;
    }
  }
  return out;
}

export function readSignatureText(value) {
  if (!value) {
    throw new Error("missing --signature");
  }
  const raw = fs.existsSync(value) ? fs.readFileSync(value, "utf8") : value;
  const trimmed = raw.trim();
  // Update manifests carry the whole signature text base64-encoded.
  if (!trimmed.includes("untrusted comment:") && !trimmed.includes("\n")) {
    try {
      const decoded = Buffer.from(trimmed, "base64").toString("utf8");
      if (decoded.includes("untrusted comment:")) {
        return decoded;
      }
    } catch {
      // fall through to raw text
    }
  }
  return trimmed;
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  if (!args.installer || !args.signature) {
    console.error(
      "usage: node scripts/rune-verify-signature.mjs --installer <setup.exe> --signature <file|base64> [--pubkey <b64|@file>]",
    );
    process.exit(1);
  }
  const installerPath = path.resolve(args.installer);
  const data = fs.readFileSync(installerPath);
  const pubkey = args.pubkey
    ? args.pubkey.startsWith("@")
      ? fs.readFileSync(args.pubkey.slice(1), "utf8").trim()
      : args.pubkey
    : defaultPubkey();
  const signatureText = readSignatureText(args.signature);
  const result = verifyRuneSignature({ data, signatureText, pubkeyB64: pubkey });
  console.log(`file: ${path.basename(installerPath)}`);
  console.log(`bytes: ${data.length}`);
  console.log(`sha256: ${crypto.createHash("sha256").update(data).digest("hex")}`);
  console.log(`alg: ${result.alg ?? "unknown"}`);
  console.log(`keyId: ${result.keyId ?? "unknown"}`);
  console.log(`trusted: ${result.trustedComment ?? ""}`);
  if (result.reason) {
    console.log(`reason: ${result.reason}`);
  }
  console.log(`SIGNATURE_OK= ${result.ok}`);
  if (!result.ok) {
    process.exit(1);
  }
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
