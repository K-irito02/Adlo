import test from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { parsePackageArgs, renderManifest, resolvePackagePlan } from "./package-rune.mjs";

test("parsePackageArgs reads profile/out/skip-build", () => {
  assert.deepEqual(parsePackageArgs(["--profile", "release", "--out", "pkg", "--skip-build"]), {
    profile: "release",
    outDir: "pkg",
    skipBuild: true,
  });
});

test("resolvePackagePlan collects server, rune shell and media-session helper", () => {
  const plan = resolvePackagePlan({
    profile: "release",
    platform: "win32",
    root: "E:/repo/adlo",
    targetDir: "E:/repo/adlo/target",
  });
  assert.deepEqual(
    plan.binaries.map((binary) => path.basename(binary.dest)),
    ["adl-server.exe", "adlo-rune.exe", "adlo-media-session.exe", "adlo-pdf-render.exe"],
  );
  assert.equal(plan.profile, "release");
  assert.ok(plan.resourcesDir.endsWith(path.join("src-tauri", "resources")));
});

test("renderManifest writes version, profile and files", () => {
  const text = renderManifest({
    config: { productName: "Adlo", version: "0.3.0", identifier: "com.adlo.app" },
    profile: "release",
    files: ["adlo-rune.exe", "resources/"],
  });
  const manifest = JSON.parse(text);
  assert.equal(manifest.version, "0.3.0");
  assert.equal(manifest.profile, "release");
  assert.deepEqual(manifest.files, ["adlo-rune.exe", "resources/"]);
});
