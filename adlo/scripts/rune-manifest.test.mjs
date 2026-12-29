import test from "node:test";
import assert from "node:assert/strict";
import { buildRuneManifests, parseManifestArgs, sha256Hex } from "./rune-manifest.mjs";

test("parseManifestArgs reads version/installer/signature/out/host", () => {
  assert.deepEqual(
    parseManifestArgs([
      "--version",
      "0.3.0",
      "--installer",
      "Adlo_0.3.0_x64-setup.exe",
      "--signature",
      "sig",
      "--out",
      "rel",
      "--host",
      "gitee",
    ]),
    {
      version: "0.3.0",
      installer: "Adlo_0.3.0_x64-setup.exe",
      signature: "sig",
      outDir: "rel",
      host: "gitee",
    },
  );
});

test("buildRuneManifests emits gitee and github urls with shared signature", () => {
  const manifests = buildRuneManifests({
    version: "0.3.0",
    notes: "notes",
    pubDate: "2026-12-30T00:00:00Z",
    installerName: "Adlo_0.3.0_x64-setup.exe",
    signature: "SIG",
  });
  assert.ok(manifests.gitee && manifests.github);
  const gitee = manifests.gitee.platforms["windows-x86_64"];
  const github = manifests.github.platforms["windows-x86_64"];
  assert.equal(gitee.signature, "SIG");
  assert.equal(github.signature, "SIG");
  assert.ok(gitee.url.startsWith("https://gitee.com/K_irito/Adlo/releases/download/v0.3.0/"));
  assert.ok(github.url.startsWith("https://github.com/K-irito02/Adlo/releases/download/v0.3.0/"));
  assert.equal(manifests.github.version, "0.3.0");
});

test("sha256Hex is stable", () => {
  assert.equal(
    sha256Hex(Buffer.from("abc")),
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
  );
});
