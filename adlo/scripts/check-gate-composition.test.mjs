import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));

test("comment claims and fast checks run before the slow legs in check:changed", () => {
  const text = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  // 2026-11-21 retro：措辞类失败必须排在 Rust / vitest 之前，避免整条门禁重跑。
  const rustLeg = text.indexOf("run('rust (affected crates)'");
  assert.ok(rustLeg > 0, "rust leg must be identifiable in check:changed");
  for (const fast of [
    "check-comment-claims.mjs",
    "check-i18n-coverage.ts",
    "check-glossary.ts",
    "check-bridge-parity.mjs",
  ]) {
    const fastAt = text.indexOf(fast);
    assert.ok(fastAt > 0, `${fast} must be wired into check:changed`);
    assert.ok(fastAt < rustLeg, `${fast} must run before the Rust leg (fast checks first)`);
  }
});

test("cheap deterministic checks precede background tests and slow typecheck/eslint", () => {
  // 2026-12-16 retro：no-new-any 在 typecheck 后失败耗 47s、docs-links 在静态末尾失败耗 122s。
  const text = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  const backgroundStart = text.indexOf("startBackgroundTestJobs();");
  assert.ok(backgroundStart > 0, "background test start must be identifiable");
  const slowLegs = [
    text.indexOf("runFileList('eslint'"),
    text.indexOf("run('typecheck'"),
    text.indexOf("run('typecheck (dev tooling)'"),
  ];
  for (const leg of slowLegs)
    assert.ok(leg > backgroundStart, "slow static legs must overlap tests");
  for (const fast of [
    "comment claims (new code comments)",
    "store cast ratchet",
    "dead code (changed files only)",
    "i18n orphan regressions",
    "docs links",
  ]) {
    const fastAt = text.indexOf(fast);
    assert.ok(fastAt > 0, `${fast} must be wired into check:changed`);
    assert.ok(fastAt < backgroundStart, `${fast} must run before background tests start`);
  }
});

test("push:both pushes both remotes and verifies the resulting SHAs", () => {
  assert.equal(pkg.scripts["push:both"], "node ./scripts/push-both.mjs");
  const text = readFileSync(new URL("./push-both.mjs", import.meta.url), "utf8");
  assert.match(text, /origin/);
  assert.match(text, /gitee/);
  assert.match(text, /ls-remote/);
});

test("check:all delegates to the step table that also drives --from resumes", async () => {
  // 2026-12-02 发版：`&&` 链在 clippy 后被中断只能整条重跑，改为可续跑的步骤表。
  assert.equal(pkg.scripts["check:all"], "node ./scripts/check-all.mjs");
  assert.equal(pkg.scripts["frontend:check:full"], "pnpm --dir frontend run check:full");
  const { STEPS } = await import("./check-all.mjs");
  assert.equal(STEPS.at(-1), "frontend:check:full");
  for (const gate of [
    "check:repo",
    "cargo:fmt:check",
    "cargo:clippy",
    "cargo:check",
    "cargo:test",
    "frontend:check:full",
  ]) {
    assert.ok(STEPS.includes(gate), `check:all must run ${gate}`);
  }
});

test("check:all still runs the cargo gates", async () => {
  const { STEPS } = await import("./check-all.mjs");
  for (const gate of ["cargo:fmt:check", "cargo:clippy", "cargo:check", "cargo:test"]) {
    assert.ok(STEPS.includes(gate), `check:all must run ${gate}`);
  }
});

test("pre-push skips code gates for tag-only pushes", () => {
  // 2026-12-02 发版：发版打 tag 触发的 pre-push 重复跑了整条 check:repo（每次约 5 分钟），
  // 且同一命令里连推两次时第二次偶发失败。tag 指向的提交在推分支时已过门禁。
  const hook = readFileSync(new URL("../../.husky/pre-push", import.meta.url), "utf8");
  assert.match(hook, /read -r local_ref local_sha remote_ref remote_sha/);
  assert.match(hook, /refs\/tags\/\*/);
  assert.match(hook, /TAG_ONLY/);
  // 本用例同时确认门禁本体仍在：钩子照样调用 check:repo。
  assert.match(hook, /pnpm run check:repo/);
});

test("changed gates come from the shared category plan", () => {
  const changed = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changed, /import \{ planChangedGates \} from '\.\/changed-gate-plan\.mjs'/);
  assert.match(changed, /const gates = planChangedGates\(\{ changed, rustChanged \}\)/);
  for (const guard of [
    "if (gates.cssArchitecture)",
    "if (gates.cssGlobals)",
    "if (gates.cssCascade)",
    "if (gates.cssVars)",
    "if (gates.deadCode)",
    "if (gates.testSelectors)",
    "if (gates.sourceAssertions)",
    "if (gates.cssGuardTests)",
    "if (gates.rustPlatformCfg)",
    "if (gates.uiEvidence)",
    "if (gates.unsafeSafety)",
    "if (gates.noCjkSource)",
  ]) {
    assert.ok(changed.includes(guard), `${guard} must gate its category-scoped scan`);
  }
});

test("daily check:changed wires affected Rust tests and accepts --base", () => {
  const text = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(text, /check-rust-changed\.mjs/);
  assert.match(text, /--base/);
  // 中间审查轮次可只跑 lint/format/typecheck；落盘前的最终门禁仍必须跑测试。
  assert.match(text, /--skip-tests/);
  assert.match(text, /tests skipped \(--skip-tests\)/);
});

test("known flaky tests are registered and excluded from check:changed", () => {
  const frontendPkg = JSON.parse(
    readFileSync(new URL("../frontend/package.json", import.meta.url), "utf8"),
  );
  assert.equal(frontendPkg.scripts["test:flaky"], "node scripts/run-flaky-tests.mjs");
  const flaky = JSON.parse(
    readFileSync(new URL("../frontend/scripts/flaky-tests.json", import.meta.url), "utf8"),
  );
  assert.ok(Array.isArray(flaky.tests), "flaky-tests.json must expose a tests array");
  const changedGate = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changedGate, /flaky-tests\.json/);
  assert.match(changedGate, /--exclude/);
});

test("bilingual README parity is wired into repo, changed and pre-commit gates", () => {
  // 2026-11-30 retro：只改中文 README 的提交曾全绿通过，英文版漂移靠用户发现。
  assert.equal(pkg.scripts["check:readme-parity"], "node ./scripts/check-readme-parity.mjs");
  assert.match(pkg.scripts["check:repo"], /check:readme-parity/);
  const changedGate = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changedGate, /check-readme-parity\.mjs/);
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /check:readme-parity/);
});

test("bridge parity ratchet is wired into repo, changed and pre-commit gates", () => {
  // 2026-12-01 retro：UpdateBridge.check(language) 四端签名漂移，TS 少参兼容未拦住。
  assert.equal(pkg.scripts["check:bridge-parity"], "node ./scripts/check-bridge-parity.mjs");
  assert.match(pkg.scripts["check:repo"], /check:bridge-parity/);
  const changedGate = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changedGate, /check-bridge-parity\.mjs/);
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /check-bridge-parity/);
});

test("check:all and pre-push share the repo-level gate (check:repo)", async () => {
  // 曾经的缝隙：check:all 不含 scripts:format:check / e2e:typecheck，合并门禁全绿后
  // 仍会在 pre-push 被拦下。两处必须引用同一个聚合脚本，否则组合会再次漂移。
  const repo = pkg.scripts["check:repo"];
  assert.equal(typeof repo, "string", "package.json 缺少 check:repo");
  for (const gate of [
    "check:css-globals",
    "check:css-vars",
    "check:bridge-parity",
    "test:scripts",
    "scripts:format:check",
    "e2e:typecheck",
  ]) {
    assert.match(repo, new RegExp(gate));
  }
  const { STEPS } = await import("./check-all.mjs");
  assert.ok(STEPS.includes("check:repo"), "check:all must run the shared repo gate");

  const hook = readFileSync(new URL("../../.husky/pre-push", import.meta.url), "utf8");
  assert.match(hook, /pnpm run check:repo/);
});
