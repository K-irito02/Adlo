import test from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { parseBuildArgs, resolveBuildPlan } from "./build-rune.mjs";

test("parseBuildArgs reads profile/out/skip-cargo", () => {
  assert.deepEqual(parseBuildArgs(["--profile", "release", "--out", "dist", "--skip-cargo"]), {
    profile: "release",
    outDir: "dist",
    skipCargo: true,
  });
  assert.deepEqual(parseBuildArgs([]), { profile: "debug", outDir: null, skipCargo: false });
});

test("resolveBuildPlan stages rune shell with media-session and pdf-render helpers", () => {
  const plan = resolveBuildPlan({
    profile: "release",
    platform: "win32",
    root: "E:/repo/adlo",
    targetDir: "E:/repo/adlo/target",
  });
  assert.deepEqual(plan.cargoArgs, [
    "build",
    "-p",
    "adlo-rune",
    "--bin",
    "adlo-rune",
    "--bin",
    "adlo-media-session",
    "--bin",
    "adlo-pdf-render",
    "--release",
  ]);
  assert.equal(plan.artifacts.length, 3);
  assert.equal(
    plan.artifacts[0].dest,
    path.join("E:/repo/adlo", "rune-app", "dist", "adlo-rune.exe"),
  );
  assert.equal(
    plan.artifacts[1].dest,
    path.join("E:/repo/adlo", "rune-app", "dist", "adlo-media-session.exe"),
  );
  assert.equal(
    plan.artifacts[2].dest,
    path.join("E:/repo/adlo", "rune-app", "dist", "adlo-pdf-render.exe"),
  );
  const linux = resolveBuildPlan({ platform: "linux", root: "/repo/adlo" });
  assert.ok(linux.artifacts.every((artifact) => !artifact.dest.endsWith(".exe")));
  assert.ok(!linux.cargoArgs.includes("--release"));
});
