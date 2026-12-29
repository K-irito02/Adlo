import test from "node:test";
import assert from "node:assert/strict";
import { derivePublicKey, parseSeed, signInstaller } from "./rune-sign.mjs";
import {
  parsePublicKey,
  readSignatureText,
  verifyRuneSignature,
} from "./rune-verify-signature.mjs";

function testPubkeyForSeed(seed, keyId) {
  const { publicKey } = derivePublicKey(seed);
  const bin = Buffer.concat([Buffer.from([0x45, 0x64]), keyId, publicKey]);
  const text = `untrusted comment: minisign public key: TEST\n${bin.toString("base64")}\n`;
  return { pubkeyB64: Buffer.from(text, "utf8").toString("base64"), keyId };
}

test("signthen verify round-trips with prehashed ED signature", () => {
  const seed = Buffer.alloc(32, 7);
  const keyId = Buffer.from("0102030405060708", "hex");
  const { pubkeyB64 } = testPubkeyForSeed(seed, keyId);
  const data = Buffer.from("installer-bytes");
  const signed = signInstaller({
    data,
    seed,
    pubkeyB64,
    version: "0.3.0",
    fileName: "Adlo_0.3.0_x64-setup.exe",
    timestamp: 1700000000,
  });
  assert.equal(signed.keyId, "0102030405060708");
  assert.ok(signed.trustedComment.includes("version:0.3.0"));
  const result = verifyRuneSignature({ data, signatureText: signed.signatureText, pubkeyB64 });
  assert.equal(result.ok, true);
  assert.equal(result.alg, "ED");
  const tampered = verifyRuneSignature({
    data: Buffer.from("tampered"),
    signatureText: signed.signatureText,
    pubkeyB64,
  });
  assert.equal(tampered.ok, false);
  assert.equal(readSignatureText(signed.signatureB64), signed.signatureText);
});

test("signInstaller rejects seed that does not match configured public key", () => {
  const seed = Buffer.alloc(32, 7);
  const otherSeed = Buffer.alloc(32, 9);
  const { pubkeyB64 } = testPubkeyForSeed(otherSeed, Buffer.alloc(8, 1));
  assert.throws(() =>
    signInstaller({ data: Buffer.from("x"), seed, pubkeyB64, version: "0.3.0", fileName: "x.exe" }),
  );
  assert.throws(() => parseSeed(Buffer.from([1, 2, 3]).toString("base64")), /32 or 64/);
  assert.equal(parsePublicKey(pubkeyB64).keyId.toString("hex"), "0101010101010101");
});
