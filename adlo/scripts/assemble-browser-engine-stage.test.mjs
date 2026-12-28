import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  CEF_RUNTIME_FILES,
  STAGE_BUNDLE_DIR,
  assembleStage,
} from "./assemble-browser-engine-stage.mjs";

function fixture() {
  const root = mkdtempSync(path.join(os.tmpdir(), "adl-cef-stage-assemble-"));
  const cef = path.join(root, "cef");
  mkdirSync(path.join(cef, "locales"), { recursive: true });
  for (const name of CEF_RUNTIME_FILES) {
    writeFileSync(path.join(cef, name), name);
  }
  writeFileSync(path.join(cef, "chrome_elf.dll"), "chrome_elf");
  writeFileSync(path.join(cef, "locales", "en-US.pak"), "en");
  const wrapperExe = path.join(root, "wrapper.exe");
  const wrapperDll = path.join(root, "wrapper.dll");
  writeFileSync(wrapperExe, "exe");
  writeFileSync(wrapperDll, "dll");
  return { root, cef, wrapperExe, wrapperDll, out: path.join(root, "out") };
}

test("assembles Adlo Browser Engine stage from CEF release + wrapper", () => {
  const { root, cef, wrapperExe, wrapperDll, out } = fixture();
  try {
    const result = assembleStage({ cefDir: cef, wrapperExe, wrapperDll, outDir: out });
    const bundle = path.join(out, STAGE_BUNDLE_DIR);
    assert.equal(result.bundle, bundle);
    assert.equal(result.locales, 1);
    for (const name of [
      "adlo-browser-engine.exe",
      "adlo-browser-engine.dll",
      "chrome_elf.dll",
      "libcef.dll",
      "dxcompiler.dll",
      "resources.pak",
      "locales/en-US.pak",
    ]) {
      assert.ok(existsSync(path.join(bundle, name)), `${name} must exist`);
    }
    assert.ok(!existsSync(path.join(bundle, "bootstrap.exe")));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("rejects missing CEF runtime files and missing wrapper", () => {
  const { root, cef, wrapperExe, wrapperDll, out } = fixture();
  try {
    rmSync(path.join(cef, "libcef.dll"));
    assert.throws(
      () => assembleStage({ cefDir: cef, wrapperExe, wrapperDll, outDir: out }),
      /libcef\.dll/,
    );
    assert.throws(
      () =>
        assembleStage({
          cefDir: cef,
          wrapperExe: path.join(root, "missing.exe"),
          wrapperDll,
          outDir: out,
        }),
      /wrapper input not found/,
    );
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
