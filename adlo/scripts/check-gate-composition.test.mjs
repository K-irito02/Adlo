import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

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
    "check-rune-i18n.mjs",
    "check-rust-dead-code.mjs",
    "check-vendored-pristine.mjs",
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
    "rune i18n dynamic text",
    "rust dead-code allows",
    "vendored pristine",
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

test("lint:changed:fix formats with prettier and surfaces comment claims early", () => {
  const text = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  const fixStart = text.indexOf("if (options.fix) {");
  const fixEnd = text.indexOf("// 改动文件按", fixStart);
  assert.ok(fixStart > 0 && fixEnd > fixStart, "fix block must be identifiable");
  const block = text.slice(fixStart, fixEnd);
  assert.match(block, /prettierable\.length === 0/);
  assert.match(block, /npx eslint --fix/);
  assert.match(block, /npx prettier --write/);
  assert.match(block, /check-comment-claims\.mjs --base/);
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

test("changed gates come from the shared category plan", async () => {
  const { planForChanged } = await import("../frontend/scripts/changed-gate-plan.mjs");
  const plan = planForChanged({ changed: ["adlo/frontend/src/app/App.tsx"] });
  assert.deepEqual(
    Object.keys(plan.gates).sort(),
    [
      "notices",
      "cssArchitecture",
      "cssGlobals",
      "cssCascade",
      "cssVars",
      "deadCode",
      "testSelectors",
      "sourceAssertions",
      "cssGuardTests",
      "rustPlatformCfg",
      "unsafeSafety",
      "uiEvidence",
      "noCjkSource",
    ].sort(),
  );
  assert.equal(plan.gates.deadCode, true);
  assert.equal(plan.gates.testSelectors, true);
  assert.equal(plan.gates.sourceAssertions, true);
  assert.equal(plan.gates.cssGuardTests, true);
  assert.equal(plan.gates.noCjkSource, true);
  assert.equal(plan.gates.cssArchitecture, false);
  assert.equal(plan.gates.cssGlobals, false);
  assert.equal(plan.gates.cssCascade, false);
  assert.equal(plan.gates.cssVars, false);
  assert.equal(plan.gates.uiEvidence, false);
  assert.equal(plan.gates.rustPlatformCfg, false);
  assert.equal(plan.gates.unsafeSafety, false);
  assert.equal(plan.steps.typecheck, true);
  assert.deepEqual(plan.testPlan.srcChanges, ["src/app/App.tsx"]);

  const cssPlan = planForChanged({ changed: ["adlo/frontend/src/styles/regions/x.css"] });
  for (const key of ["cssArchitecture", "cssGlobals", "cssCascade", "cssVars", "uiEvidence"]) {
    assert.equal(cssPlan.gates[key], true, `CSS change should gate ${key}`);
  }
  assert.equal(cssPlan.gates.cssGuardTests, true);
  assert.equal(cssPlan.gates.deadCode, false);

  const docsPlan = planForChanged({ changed: ["docs/architecture/reviews/x.md"] });
  assert.equal(docsPlan.docs, true);
  assert.equal(docsPlan.mjs, false);
  assert.deepEqual(docsPlan.testPlan, { srcChanges: [], cssChanges: [] });

  const changed = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changed, /import \{[^}]*planForChanged[^}]*\} from '\.\/changed-gate-plan\.mjs'/);
  assert.match(
    changed,
    /const plan = planForChanged\(\{ changed: repoChanged, options: \{ frontendPrefix: prefix \} \}\)/,
  );
  for (const consumption of [
    "if (gates.notices)",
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
    "if (plan.steps.i18nScans)",
    "if (plan.docs)",
    "for (const file of mjsFiles)",
    "if (plan.steps.typecheck)",
    "const { srcChanges, cssChanges } = plan.testPlan",
  ]) {
    assert.ok(changed.includes(consumption), `${consumption} must consume the plan`);
  }
  assert.doesNotMatch(changed, /docsChanged = repoChanged\.filter/);
  assert.doesNotMatch(changed, /changed\.filter\(\(f\) => f\.endsWith\('\.mjs'\)\)/);
});

function parsePlanEnv(text) {
  const env = {};
  const assignment = /([A-Z_]+)='([\s\S]*?)'(?=\n[A-Z_]+='|\n?$)/g;
  let match;
  while ((match = assignment.exec(text))) {
    env[match[1]] = match[2].replaceAll("'\\''", "'");
  }
  return env;
}

test("pre-commit hook delegates staged category flags to the shared plan", async () => {
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /pre-commit-plan\.mjs/);
  assert.match(hook, /eval "\$PLAN_ENV"/);
  assert.doesNotMatch(hook, /^HAS_(?:TS|CSS|RUST|DOCS)=/m);

  const { planForChanged } = await import("../frontend/scripts/changed-gate-plan.mjs");
  const helper = fileURLToPath(new URL("../frontend/scripts/pre-commit-plan.mjs", import.meta.url));
  const samples = [
    ["docs/architecture/core/x.md"],
    ["adlo/frontend/src/app/App.tsx"],
    ["adlo/packages/plugin-sdk/src/manifest.ts", "adlo/scripts/tool.ts"],
    ["adlo/frontend/src/styles/a.css", "adlo/packages/plugin-sdk/panel/style.css"],
    ["adlo/crates/adl-env/src/lib.rs"],
    ["adlo/browser-engine/src/cef_runtime.rs", "adlo/rune-app/src/lib.rs"],
    ["adlo/Cargo.toml", "adlo/Cargo.lock"],
    ["adlo/frontend/scripts/tool.mjs", "adlo/scripts/other.mjs"],
  ];
  for (const changed of samples) {
    const result = spawnSync(process.execPath, [helper], {
      input: `${changed.join("\n")}\n`,
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    const env = parsePlanEnv(result.stdout);
    const plan = planForChanged({ changed });
    assert.equal(env.HAS_TS.length > 0, plan.categories.ts, `HAS_TS parity: ${changed.join(", ")}`);
    assert.equal(
      env.HAS_CSS.length > 0,
      plan.categories.css,
      `HAS_CSS parity: ${changed.join(", ")}`,
    );
    assert.equal(
      env.HAS_RUST.length > 0,
      plan.categories.rust,
      `HAS_RUST parity: ${changed.join(", ")}`,
    );
    assert.equal(
      env.HAS_DOCS.length > 0,
      plan.categories.docs,
      `HAS_DOCS parity: ${changed.join(", ")}`,
    );
    assert.equal(
      env.MJSFILES.length > 0,
      plan.categories.mjs,
      `MJSFILES parity: ${changed.join(", ")}`,
    );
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
  assert.match(text, /if \(gates\.notices\)/);
  assert.match(text, /generate-third-party-notices\.mjs --check --offline/);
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

test("rune i18n and rust dead-code allows are wired into fast, changed and pre-commit gates", () => {
  assert.equal(pkg.scripts["check:rune-i18n"], "node ./scripts/check-rune-i18n.mjs");
  assert.equal(pkg.scripts["check:rust-dead-code"], "node ./scripts/check-rust-dead-code.mjs");
  assert.match(pkg.scripts["check:fast"], /check-rune-i18n\.mjs/);
  assert.match(pkg.scripts["check:fast"], /check-rust-dead-code\.mjs/);
  const changedGate = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changedGate, /check-rune-i18n\.mjs/);
  assert.match(changedGate, /check-rust-dead-code\.mjs/);
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /STEP="check:rune-i18n"/);
  assert.match(hook, /STEP="check:rust-dead-code"/);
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
  assert.match(hook, /check-bridge-parity\.mjs --base "\$BASE"/);
});

test("diff gates use the shared git scope and check:changed passes its base to all of them", () => {
  const changed = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changed, /from '\.\.\/\.\.\/scripts\/lib\/git-scope\.mjs'/);
  assert.match(changed, /resolveBase\(git, options\.base\)/);
  assert.match(changed, /changedFiles\(git, base, \{ detailed: true \}\)/);
  assert.doesNotMatch(changed, /function resolveBase\(/);

  const lines = changed.split(/\r?\n/);
  for (const script of [
    "check-comment-claims.mjs",
    "check-rune-i18n.mjs",
    "check-rust-dead-code.mjs",
    "check-source-hygiene.mjs",
    "check-no-new-any.mjs",
    "check-bridge-parity.mjs",
    "check-css-architecture.mjs",
    "check-css-vars.mjs",
    "check-dead-code.mjs",
    "check-ui-evidence.mjs",
    "check-unsafe-safety.mjs",
    "check-no-cjk-source.mjs",
    "check-i18n-orphans.ts",
    "check-vendored-pristine.mjs",
  ]) {
    const invocation = lines.find((line) => /(?:node|tsx)\b/.test(line) && line.includes(script));
    assert.ok(invocation, `${script} must be invoked by check:changed`);
    assert.ok(
      invocation.includes("--base ${quote(base)}"),
      `${script} invocation must receive --base`,
    );
  }
  assert.match(changed, /const baseArg = ` --base \$\{quote\(base\)\}`/);

  const modules = [
    "../scripts/check-comment-claims.mjs",
    "../scripts/check-rune-i18n.mjs",
    "../scripts/check-rust-dead-code.mjs",
    "../scripts/check-source-hygiene.mjs",
    "../scripts/check-no-new-any.mjs",
    "../scripts/check-bridge-parity.mjs",
    "../scripts/check-css-vars.mjs",
    "../scripts/check-ui-evidence.mjs",
    "../scripts/check-unsafe-safety.mjs",
    "../scripts/check-rust-changed.mjs",
    "../scripts/check-vendored-pristine.mjs",
    "../frontend/scripts/check-css-architecture.mjs",
    "../frontend/scripts/check-dead-code.mjs",
    "../frontend/scripts/check-no-cjk-source.mjs",
    "../frontend/scripts/check-i18n-orphans.ts",
  ];
  for (const moduleUrl of modules) {
    const source = readFileSync(new URL(moduleUrl, import.meta.url), "utf8");
    assert.match(source, /git-scope\.mjs/, `${moduleUrl} must import the shared git scope`);
    assert.match(source, /parseBaseArg|--base/, `${moduleUrl} must accept --base`);
    assert.doesNotMatch(
      source,
      /function resolveBase\b/,
      `${moduleUrl} must not duplicate resolveBase`,
    );
  }
  for (const [url, expected] of [
    ["./check-source-hygiene.mjs", /function parseAddedLines\b/],
    ["./check-unsafe-safety.mjs", /function addedLineNumbers\b/],
    ["../frontend/scripts/check-no-cjk-source.mjs", /function parseAddedLines\b/],
    ["../frontend/scripts/check-css-architecture.mjs", /function parseAddedLines\b/],
  ]) {
    const source = readFileSync(new URL(url, import.meta.url), "utf8");
    assert.doesNotMatch(source, expected, `${url} must use parseAddedLines from git-scope`);
  }
});

test("diff gates share the base parser (parseBaseArg/parseBaseCli) instead of local --base parsers", () => {
  const modules = [
    "./check-css-vars.mjs",
    "./check-unsafe-safety.mjs",
    "./check-source-hygiene.mjs",
    "./check-bridge-parity.mjs",
    "./check-vendored-pristine.mjs",
    "./check-no-new-any.mjs",
    "./check-comment-claims.mjs",
    "./check-ui-evidence.mjs",
    "../frontend/scripts/check-no-cjk-source.mjs",
    "../frontend/scripts/check-css-architecture.mjs",
    "../frontend/scripts/check-dead-code.mjs",
    "../frontend/scripts/check-i18n-orphans.ts",
  ];
  for (const moduleUrl of modules) {
    const source = readFileSync(new URL(moduleUrl, import.meta.url), "utf8");
    assert.match(
      source,
      /parseBaseArg|parseBaseCli/,
      `${moduleUrl} must use the shared base parser`,
    );
    assert.doesNotMatch(
      source,
      /function (?:parseBase|parseBaseArg|parseBaseCli|explicitBaseArg)\b/,
      `${moduleUrl} must not define its own --base parser`,
    );
  }
  for (const moduleUrl of [
    "./check-no-new-any.mjs",
    "./check-comment-claims.mjs",
    "./check-ui-evidence.mjs",
  ]) {
    const source = readFileSync(new URL(moduleUrl, import.meta.url), "utf8");
    assert.doesNotMatch(
      source,
      /function parseArgs\b/,
      `${moduleUrl} must not keep a local parseArgs`,
    );
  }
  const shared = readFileSync(new URL("./lib/git-scope.mjs", import.meta.url), "utf8");
  assert.match(shared, /export function parseBaseArg\b/);
  assert.match(shared, /export function parseBaseCli\b/);
});

test("diff gates reject a missing --base value instead of falling back", () => {
  const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
  const scripts = [
    "adlo/scripts/check-comment-claims.mjs",
    "adlo/scripts/check-no-new-any.mjs",
    "adlo/scripts/check-ui-evidence.mjs",
  ];
  for (const script of scripts) {
    for (const args of [["--base"], ["--base="], ["--base", "--verbose"]]) {
      const result = spawnSync(process.execPath, [script, ...args], {
        cwd: repoRoot,
        encoding: "utf8",
      });
      assert.notEqual(result.status, 0, `${script} ${args.join(" ")} must fail`);
      assert.match(
        result.stderr,
        /--base needs a ref/,
        `${script} ${args.join(" ")} must report the missing ref`,
      );
    }
  }
});

test("diff gates reject an unknown --base ref instead of ignoring it", () => {
  const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
  const scripts = [
    "adlo/scripts/check-comment-claims.mjs",
    "adlo/scripts/check-source-hygiene.mjs",
    "adlo/scripts/check-no-new-any.mjs",
    "adlo/scripts/check-bridge-parity.mjs",
    "adlo/scripts/check-css-vars.mjs",
    "adlo/scripts/check-ui-evidence.mjs",
    "adlo/scripts/check-unsafe-safety.mjs",
    "adlo/scripts/check-rust-changed.mjs",
    "adlo/scripts/check-vendored-pristine.mjs",
    "adlo/frontend/scripts/check-css-architecture.mjs",
    "adlo/frontend/scripts/check-dead-code.mjs",
    "adlo/frontend/scripts/check-no-cjk-source.mjs",
  ];
  for (const script of scripts) {
    const result = spawnSync(process.execPath, [script, "--base", "__missing_ref__"], {
      cwd: repoRoot,
      encoding: "utf8",
    });
    assert.notEqual(result.status, 0, `${script} must fail on an unknown --base ref`);
  }
});

test("vendored pristine gate is wired into check:fast, check:changed, pre-commit and check:repo", () => {
  assert.match(pkg.scripts["check:fast"], /check-vendored-pristine\.mjs/);
  assert.match(pkg.scripts["check:repo"], /check:vendored-pristine/);
  const changed = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changed, /check-vendored-pristine\.mjs --base \$\{quote\(base\)\}/);
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /check-vendored-pristine\.mjs --base "\$BASE"/);
});

test("new Rust pub docs gate is wired into check:fast, pre-commit, check:repo and check:rust:changed", () => {
  assert.equal(pkg.scripts["check:rust-pub-docs"], "node ./scripts/check-rust-pub-docs.mjs");
  assert.match(pkg.scripts["check:fast"], /check-rust-pub-docs\.mjs/);
  assert.match(pkg.scripts["check:repo"], /check:rust-pub-docs/);
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /check-rust-pub-docs\.mjs --base "\$BASE"/);
  const rustGate = readFileSync(new URL("./check-rust-changed.mjs", import.meta.url), "utf8");
  assert.match(rustGate, /check-rust-pub-docs\.mjs/);
  // check:changed runs the Rust gate with the resolved base, so new pub docs fail early.
  const changedGate = readFileSync(
    new URL("../frontend/scripts/check-changed.mjs", import.meta.url),
    "utf8",
  );
  assert.match(changedGate, /check-rust-changed\.mjs/);
});

test("documented git scope default base policy is merge-base origin/HEAD then origin/main", () => {
  const source = readFileSync(new URL("./lib/git-scope.mjs", import.meta.url), "utf8");
  assert.match(source, /origin\/HEAD/);
  assert.match(source, /origin\/main/);
  assert.match(source, /merge-base/);
  assert.match(source, /core\.quotepath=false/);
  assert.match(source, /GIT_/);
  assert.match(source, /maxBuffer/);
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
