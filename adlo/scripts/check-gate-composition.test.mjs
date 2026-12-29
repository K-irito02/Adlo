import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));

function read(relativePath) {
  return readFileSync(new URL(relativePath, import.meta.url), "utf8");
}

test("push:both pushes both remotes and verifies the resulting SHAs", () => {
  assert.equal(pkg.scripts["push:both"], "node ./scripts/push-both.mjs");
  const text = read("./push-both.mjs");
  assert.match(text, /origin/);
  assert.match(text, /gitee/);
  assert.match(text, /ls-remote/);
});

test("check:all delegates to the step table that also drives --from resumes", async () => {
  assert.equal(pkg.scripts["check:all"], "node ./scripts/check-all.mjs");
  const { STEPS } = await import("./check-all.mjs");
  for (const gate of [
    "check:repo",
    "cargo:fmt:check",
    "cargo:clippy",
    "cargo:check",
    "notices:check",
    "cargo:test",
  ]) {
    assert.ok(STEPS.includes(gate), `check:all must run ${gate}`);
  }
});

test("pre-push skips code gates for tag-only pushes", () => {
  const hook = readFileSync(new URL("../../.husky/pre-push", import.meta.url), "utf8");
  assert.match(hook, /read -r local_ref local_sha remote_ref remote_sha/);
  assert.match(hook, /refs\/tags\/\*/);
  assert.match(hook, /TAG_ONLY/);
  assert.match(hook, /pnpm run check:repo/);
});

test("pre-commit hook wires the Rune fast gates", () => {
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  for (const script of [
    "check-comment-claims.mjs",
    "check-rune-i18n.mjs",
    "check-rust-dead-code.mjs",
    "check-rust-pub-docs.mjs",
    "check-vendored-pristine.mjs",
  ]) {
    assert.ok(hook.includes(script), `pre-commit must run ${script}`);
  }
  assert.doesNotMatch(hook, /^HAS_(?:TS|CSS)=/m);
  assert.doesNotMatch(hook, /frontend\//);
});

test("bilingual README parity is wired into repo and pre-commit gates", () => {
  assert.equal(pkg.scripts["check:readme-parity"], "node ./scripts/check-readme-parity.mjs");
  assert.match(pkg.scripts["check:repo"], /check:readme-parity/);
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /check:readme-parity/);
});

test("rune i18n and rust dead-code allows are wired into fast and pre-commit gates", () => {
  assert.equal(pkg.scripts["check:rune-i18n"], "node ./scripts/check-rune-i18n.mjs");
  assert.equal(pkg.scripts["check:rust-dead-code"], "node ./scripts/check-rust-dead-code.mjs");
  assert.match(pkg.scripts["check:fast"], /check-rune-i18n\.mjs/);
  assert.match(pkg.scripts["check:fast"], /check-rust-dead-code\.mjs/);
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /STEP="check:rune-i18n"/);
  assert.match(hook, /STEP="check:rust-dead-code"/);
});

test("bridge parity ratchet is wired into repo and pre-commit gates", () => {
  assert.equal(pkg.scripts["check:bridge-parity"], "node ./scripts/check-bridge-parity.mjs");
  assert.match(pkg.scripts["check:repo"], /check:bridge-parity/);
  const hook = readFileSync(new URL("../../.husky/pre-commit", import.meta.url), "utf8");
  assert.match(hook, /check-bridge-parity/);
  assert.match(hook, /check-bridge-parity\.mjs --base "\$BASE"/);
});

test("diff gates share the git scope base parser and added-line helper", () => {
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
  ];
  for (const moduleUrl of modules) {
    const source = readFileSync(new URL(moduleUrl, import.meta.url), "utf8");
    assert.match(source, /git-scope\.mjs/, `${moduleUrl} must import the shared git scope`);
    if (!moduleUrl.includes("check-rust-changed")) {
      assert.match(source, /parseBaseArg|parseBaseCli|--base/, `${moduleUrl} must accept --base`);
    }
    assert.doesNotMatch(
      source,
      /function (?:parseBase|parseBaseArg|parseBaseCli|explicitBaseArg)\b/,
      `${moduleUrl} must not define its own --base parser`,
    );
  }
  for (const [url, expected] of [
    ["./check-source-hygiene.mjs", /function parseAddedLines\b/],
    ["./check-unsafe-safety.mjs", /function addedLineNumbers\b/],
  ]) {
    const source = readFileSync(new URL(url, import.meta.url), "utf8");
    assert.doesNotMatch(source, expected, `${url} must share parseAddedLines helpers`);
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
  ];
  for (const script of scripts) {
    const result = spawnSync(process.execPath, [script, "--base", "__missing_ref__"], {
      cwd: repoRoot,
      encoding: "utf8",
    });
    assert.notEqual(result.status, 0, `${script} must fail on an unknown --base ref`);
  }
});

test("vendored pristine gate is wired into check:fast, pre-commit and check:repo", () => {
  assert.match(pkg.scripts["check:fast"], /check-vendored-pristine\.mjs/);
  assert.match(pkg.scripts["check:repo"], /check:vendored-pristine/);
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
  const repo = pkg.scripts["check:repo"];
  assert.equal(typeof repo, "string", "package.json missing check:repo");
  for (const gate of ["check:bridge-parity", "test:scripts", "check:rust-pub-docs"]) {
    assert.match(repo, new RegExp(gate));
  }
  const { STEPS } = await import("./check-all.mjs");
  assert.ok(STEPS.includes("check:repo"), "check:all must run the shared repo gate");
  const hook = readFileSync(new URL("../../.husky/pre-push", import.meta.url), "utf8");
  assert.match(hook, /pnpm run check:repo/);
});
