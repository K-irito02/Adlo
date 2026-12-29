import test from "node:test";
import assert from "node:assert/strict";
import { buildRuneRelease, parseReleaseArgs } from "./rune-release.mjs";
import { derivePublicKey } from "./rune-sign.mjs";

function testPubkey(seed, keyId) {
  const { publicKey } = derivePublicKey(seed);
  const bin = Buffer.concat([Buffer.from([0x45, 0x64]), keyId, publicKey]);
  const text = `untrusted comment: minisign public key: TEST\n${bin.toString("base64")}\n`;
  return Buffer.from(text, "utf8").toString("base64");
}

test("parseReleaseArgs reads version/installer/seed/host/out and flags", () => {
  assert.deepEqual(
    parseReleaseArgs([
      "--version",
      "0.3.0",
      "--installer",
      "Adlo-0.3.0-setup.exe",
      "--seed",
      "@key.txt",
      "--host",
      "github",
      "--out",
      "dist",
      "--skip-verify",
    ]),
    {
      version: "0.3.0",
      installer: "Adlo-0.3.0-setup.exe",
      seed: "@key.txt",
      host: "github",
      outDir: "dist",
      skipVerify: true,
    },
  );
});

test("buildRuneRelease signs, verifies and emits dual-source manifests", () => {
  const seed = Buffer.alloc(32, 5);
  const keyId = Buffer.from("1112131415161718", "hex");
  const pubkeyB64 = testPubkey(seed, keyId);
  const data = Buffer.from("installer-payload");
  const release = buildRuneRelease({
    version: "0.3.0",
    data,
    installerName: "Adlo-0.3.0-setup.exe",
    seed,
    pubkeyB64,
    notes: "notes",
    pubDate: "2026-12-30T00:00:00Z",
    timestamp: 1700000000,
  });
  assert.equal(release.signed.keyId, "1112131415161718");
  assert.ok(release.signed.signatureB64.length > 20);
  assert.ok(release.manifests.gitee);
  assert.ok(release.manifests.github);
  const platform = release.manifests.github.platforms["windows-x86_64"];
  assert.equal(platform.signature, release.signed.signatureB64);
  assert.ok(platform.url.startsWith("https://github.com/K-irito02/Adlo/releases/download/v0.3.0/"));
  assert.match(release.checksum, /Adlo-0\.3\.0-setup\.exe$/);
});

test("buildRuneRelease rejects a seed that does not match the public key", () => {
  const seed = Buffer.alloc(32, 5);
  const pubkeyB64 = testPubkey(Buffer.alloc(32, 6), Buffer.alloc(8, 1));
  assert.throws(() =>
    buildRuneRelease({
      version: "0.3.0",
      data: Buffer.from("x"),
      installerName: "x.exe",
      seed,
      pubkeyB64,
    }),
  );
});
