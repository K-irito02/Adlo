import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { ARTIFACT_NAME, packageEngine, validateStage } from "./package-browser-engine.mjs";

function makeStage() {
  const root = mkdtempSync(path.join(os.tmpdir(), "adl-cef-stage-"));
  const stage = path.join(root, "stage");
  const bundle = path.join(stage, "Adlo Browser Engine");
  mkdirSync(bundle, { recursive: true });
  for (const name of [
    "adlo-browser-engine.exe",
    "adlo-browser-engine.dll",
    "chrome_elf.dll",
    "libcef.dll",
    "dxcompiler.dll",
    "resources.pak",
    "icudtl.dat",
    "chrome_200_percent.pak",
    "v8_context_snapshot.bin",
    "chrome_100_percent.pak",
    "CREDITS.html",
    "LICENSE.txt",
  ]) {
    writeFileSync(path.join(bundle, name), name);
  }
  return { root, stage, out: path.join(root, "out") };
}

test("packages a valid stage into the Adlo release index and zip", () => {
  const { root, stage, out } = makeStage();
  try {
    const result = packageEngine({
      stageDir: stage,
      outDir: out,
      baseUrl: "https://example.test/cef",
    });
    assert.equal(result.index.version, "158.0.7-77");
    const artifact = result.index.targets["windows-x64"];
    assert.equal(artifact.url, `https://example.test/cef/${ARTIFACT_NAME}`);
    const zip = readFileSync(path.join(out, ARTIFACT_NAME));
    assert.equal(artifact.size, zip.length);
    assert.equal(artifact.sha256, createHash("sha256").update(zip).digest("hex"));
    assert.deepEqual(JSON.parse(readFileSync(path.join(out, "index.json"), "utf8")), result.index);
    // ZIP local headers name every staged file.
    assert.ok(zip.includes(Buffer.from("Adlo Browser Engine/libcef.dll")));
    assert.equal(zip.readUInt32LE(0), 0x04034b50);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("rejects a stage missing required engine files", () => {
  const { root, stage, out } = makeStage();
  try {
    rmSync(path.join(stage, "Adlo Browser Engine", "libcef.dll"));
    assert.throws(() => validateStage(stage), /libcef\.dll/);
    assert.throws(() => packageEngine({ stageDir: stage, outDir: out }), /libcef\.dll/);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
