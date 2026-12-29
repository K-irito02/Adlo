import test from "node:test";
import assert from "node:assert/strict";
import {
  parsePublicKey,
  readSignatureText,
  verifyRuneSignature,
} from "./rune-verify-signature.mjs";

const PUBKEY = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
const SIGNATURE = `untrusted comment: signature from minisign secret key
RWQf6LRCGA9i59SLOFxz6NxvASXDJeRtuZykwQepbDEGt87ig1BNpWaVWuNrm73YiIiJbq71Wi+dP9eKL8OC351vwIasSSbXxwA=
trusted comment: timestamp:1555779966\tfile:test
QtKMXWyYcwdpZAlPF7tE2ENJkRd1ujvKjlj1m9RtHTBnZPa5WKU5uWRs5GoP5M/VqE81QFuMKI5k/SfNQUaOAA==`;

test("parsePublicKey extracts key id and 32-byte key", () => {
  const key = parsePublicKey(PUBKEY);
  assert.equal(key.keyId.length, 8);
  assert.equal(key.pubKey.length, 32);
  assert.equal(key.keyId.toString("hex"), "1fe8b442180f62e7");
});

test("verifyRuneSignature accepts legacy Ed signature and rejects tampered data", () => {
  const ok = verifyRuneSignature({
    data: Buffer.from("test"),
    signatureText: SIGNATURE,
    pubkeyB64: PUBKEY,
  });
  assert.equal(ok.ok, true);
  assert.equal(ok.alg, "Ed");
  const bad = verifyRuneSignature({
    data: Buffer.from("Test"),
    signatureText: SIGNATURE,
    pubkeyB64: PUBKEY,
  });
  assert.equal(bad.ok, false);
});

test("readSignatureText accepts base64-wrapped signature text", () => {
  const encoded = Buffer.from(SIGNATURE, "utf8").toString("base64");
  assert.equal(readSignatureText(encoded), SIGNATURE);
  assert.equal(readSignatureText(SIGNATURE), SIGNATURE);
});
