import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { infoOutput, resolveStart, STEPS } from "./check-all.mjs";

/**
 * 步骤表同时服务「全量门禁」与「--from 续跑」，两处定义不会漂移。
 * 2026-12-02 发版：门禁在 clippy 之后被环境侧中断，`&&` 链只能整条重跑。
 */

test("the step table keeps the repo gate first and the slow frontend gate last", () => {
  assert.equal(STEPS[0], "check:repo", "cheap repo hygiene must fail first");
  assert.equal(STEPS.at(-1), "frontend:check:full", "the slowest gate runs last");
});

test("the step table still covers every gate check:all promised", () => {
  for (const step of [
    "check:repo",
    "check:local-docs",
    "check:local-worktrees",
    "check:skills-worktrees",
    "cargo:fmt:check",
    "cargo:clippy",
    "cargo:check",
    "notices:check",
    "cargo:test",
    "frontend:check:full",
  ]) {
    assert.ok(STEPS.includes(step), `check:all must run ${step}`);
  }
});

test("the step table never launches the desktop E2E suite", () => {
  for (const step of STEPS) {
    assert.doesNotMatch(step, /(^|:)e2e($|:)/, `${step} must not launch the GUI E2E suite`);
  }
});

test("no arguments mean the whole table", () => {
  assert.deepEqual(resolveStart([]), { start: 0, remaining: STEPS });
});

test("--from resumes at the named step", () => {
  const { start, remaining } = resolveStart(["--from", "cargo:clippy"]);
  // 起点由步骤表本身决定，不写死序号：往表里加步骤时这条断言不该失效。
  assert.equal(start, STEPS.indexOf("cargo:clippy"));
  assert.deepEqual(remaining, STEPS.slice(start));
  assert.equal(remaining[0], "cargo:clippy");
});

test("--from at the last step runs only that step", () => {
  const { remaining } = resolveStart(["--from", "frontend:check:full"]);
  assert.deepEqual(remaining, ["frontend:check:full"]);
});

test("an unknown or missing --from step fails instead of silently running everything", () => {
  assert.throws(() => resolveStart(["--from", "cargo:clipy"]), /unknown --from step/);
  assert.throws(() => resolveStart(["--from"]), /unknown --from step/);
});

test("--help and -h print usage; --list lists steps; real runs stay null", () => {
  for (const args of [["--help"], ["-h"], ["--", "--help"]]) {
    const output = infoOutput(args);
    assert.match(output ?? "", /usage: node scripts\/check-all\.mjs/);
    assert.match(output ?? "", /--from <step>/);
    assert.doesNotMatch(output ?? "", /\[check:all\] check:repo/);
  }
  assert.equal(infoOutput(["--list"]), STEPS.join("\n"));
  assert.equal(infoOutput(["--from", "cargo:clippy"]), null);
  assert.equal(infoOutput([]), null);
});

test("the pnpm wrapper delegates to this step table", () => {
  const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));
  assert.equal(pkg.scripts["check:all"], "node ./scripts/check-all.mjs");
  assert.equal(
    pkg.scripts["check:all:log"],
    "node ./scripts/run-logged.mjs start --name check-all --force -- pnpm run check:all",
  );
});
