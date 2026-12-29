#!/usr/bin/env node
/**
 * Sign a Rune installer with a minisign-compatible Ed25519 key (Slice 8).
 *
 * Usage:
 *   node scripts/rune-sign.mjs --installer <setup.exe> --seed <base64 32-byte seed>
 *        [--pubkey <b64|@file>] [--version <v>] [--out <file.sig>]
 *
 * Writes `<installer>.sig` containing base64(minisign signature text), matching
 * the Tauri updater `.sig` contract so both `rune-verify-signature.mjs` and the
 * Rune updater (`minisign-verify`) accept it.
 */
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { defaultPubkey, parsePublicKey } from "./rune-verify-signature.mjs";

const SPKI_ED25519_PREFIX = Buffer.from("302a300506032b6570032100", "hex");
const PKCS8_ED25519_PREFIX = Buffer.from("302e020100300506032b657004220420", "hex");

export function derivePublicKey(seed) {
  if (seed.length !== 32) {
    throw new Error("seed must be 32 bytes");
  }
  const privateKey = crypto.createPrivateKey({
    key: Buffer.concat([PKCS8_ED25519_PREFIX, seed]),
    format: "der",
    type: "pkcs8",
  });
  const spki = crypto.createPublicKey(privateKey).export({ format: "der", type: "spki" });
  return { privateKey, publicKey: spki.subarray(spki.length - 32) };
}

export function parseSeed(value) {
  if (!value) {
    throw new Error("missing --seed");
  }
  const raw = value.startsWith("@") ? fs.readFileSync(value.slice(1), "utf8").trim() : value.trim();
  const bytes = Buffer.from(raw, "base64");
  if (bytes.length === 64) {
    // minisign secret key payload: seed (32) + public (32)
    return bytes.subarray(0, 32);
  }
  if (bytes.length !== 32) {
    throw new Error(`seed must decode to 32 or 64 bytes, got ${bytes.length}`);
  }
  return bytes;
}

export function signInstaller({
  data,
  seed,
  pubkeyB64,
  version = "0.0.0",
  fileName = "installer.exe",
  timestamp = Math.floor(Date.now() / 1000),
}) {
  const pub = parsePublicKey(pubkeyB64);
  const { privateKey, publicKey } = derivePublicKey(seed);
  if (!publicKey.equals(pub.pubKey)) {
    throw new Error("seed does not match the configured updater public key");
  }
  const digest = crypto.createHash("blake2b512").update(data).digest();
  const signature = crypto.sign(null, digest, privateKey);
  const sigBlob = Buffer.concat([Buffer.from([0x45, 0x44]), pub.keyId, signature]);
  const trustedComment = `timestamp:${timestamp}\tfile:${fileName}\tversion:${version}`;
  const globalSignature = crypto.sign(
    null,
    Buffer.concat([signature, Buffer.from(trustedComment, "utf8")]),
    privateKey,
  );
  const text = [
    "untrusted comment: signature from minisign secret key",
    sigBlob.toString("base64"),
    `trusted comment: ${trustedComment}`,
    globalSignature.toString("base64"),
    "",
  ].join("\n");
  const signatureText = text.trim();
  return {
    signatureText,
    signatureB64: Buffer.from(signatureText, "utf8").toString("base64"),
    keyId: pub.keyId.toString("hex"),
    trustedComment,
  };
}

export function parseSignArgs(argv) {
  const out = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    const next = argv[index + 1] ?? null;
    if (arg === "--installer") {
      out.installer = next;
      index += 1;
    } else if (arg === "--seed") {
      out.seed = next;
      index += 1;
    } else if (arg === "--pubkey") {
      out.pubkey = next;
      index += 1;
    } else if (arg === "--version") {
      out.version = next;
      index += 1;
    } else if (arg === "--out") {
      out.out = next;
      index += 1;
    }
  }
  return out;
}

function main() {
  const args = parseSignArgs(process.argv.slice(2));
  if (!args.installer || !args.seed) {
    console.error(
      "usage: node scripts/rune-sign.mjs --installer <setup.exe> --seed <base64 32-byte seed> [--pubkey <b64|@file>] [--version <v>] [--out <file.sig>]",
    );
    process.exit(1);
  }
  const installerPath = path.resolve(args.installer);
  const data = fs.readFileSync(installerPath);
  const seed = parseSeed(args.seed);
  const pubkey = args.pubkey
    ? args.pubkey.startsWith("@")
      ? fs.readFileSync(args.pubkey.slice(1), "utf8").trim()
      : args.pubkey
    : defaultPubkey();
  const version = args.version ?? "0.0.0";
  const signed = signInstaller({
    data,
    seed,
    pubkeyB64: pubkey,
    version,
    fileName: path.basename(installerPath),
  });
  const sigPath = args.out ? path.resolve(args.out) : `${installerPath}.sig`;
  fs.writeFileSync(sigPath, `${signed.signatureB64}\n`, "utf8");
  console.log(`[rune:sign] wrote ${sigPath}`);
  console.log(`[rune:sign] keyId=${signed.keyId} trusted=${signed.trustedComment}`);
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}

export { SPKI_ED25519_PREFIX };
