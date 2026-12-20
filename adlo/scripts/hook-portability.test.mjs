import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * Husky hooks run under whatever shell Git hands them (Git Bash / MSYS on
 * Windows, sh on macOS and Linux). GNU/MSYS `xargs` aborts during startup when
 * the computed arg_max is smaller than LINE_MAX — `assertion
 * "bc_ctl.arg_max >= LINE_MAX" failed` — which turns a normal commit into a
 * hard failure with a message that points at xargs, not at the hook.
 *
 * The hooks are the repo's only guardrail (there is no CI), so a hook that
 * dies on its own plumbing blocks every commit. Keep them on plain shell.
 */

const repoRoot = dirname(dirname(dirname(fileURLToPath(import.meta.url))));
const hooksDir = join(repoRoot, ".husky");

function hookFiles() {
  return readdirSync(hooksDir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && !entry.name.startsWith("."))
    .map((entry) => entry.name)
    .sort();
}

test("husky hooks do not call xargs", () => {
  const offenders = [];
  for (const name of hookFiles()) {
    const lines = readFileSync(join(hooksDir, name), "utf8").split(/\r?\n/);
    lines.forEach((line, index) => {
      const code = line.trim();
      // 注释里说明「为什么不用 xargs」是允许的
      if (code.startsWith("#")) {
        return;
      }
      if (/(^|[\s|;(])xargs(\s|$)/.test(code)) {
        offenders.push(`${name}:${index + 1}`);
      }
    });
  }
  assert.deepEqual(
    offenders,
    [],
    "husky hooks must batch arguments with shell loops; xargs aborts on MSYS (bc_ctl.arg_max)",
  );
});

test("pre-commit bounds lint-staged argument length for large Windows commits", () => {
  const hook = readFileSync(join(hooksDir, "pre-commit"), "utf8");
  const line = hook
    .split(/\r?\n/)
    .find((candidate) => candidate.includes("node node_modules/lint-staged/bin/lint-staged.js"));
  assert.ok(line, "pre-commit must invoke local lint-staged directly");
  // lint-staged 17.6.1 以相对路径长度判断分块，但 Windows spawn 展开绝对路径；
  // 显式限制单块长度，避免 68 个前端文件时 prettier 报「参数太长」。
  assert.match(
    line,
    /--max-arg-length\s+4096\b/,
    "lint-staged invocation must pass a bounded --max-arg-length",
  );
});

test("pre-commit eslint batching succeeds when staged count is an exact multiple of 40", (t) => {
  const hook = readFileSync(join(hooksDir, "pre-commit"), "utf8");
  const start = hook.indexOf('STEP="eslint"');
  const end = hook.indexOf('STEP="lint-staged"');
  assert.ok(start >= 0 && end > start, "pre-commit must contain the eslint batch block");
  const block = hook.slice(start, end);
  const root = mkdtempSync(join(tmpdir(), "adl-precommit-eslint-"));
  const frontendDir = join(root, "adlo", "frontend");
  mkdirSync(frontendDir, { recursive: true });
  const callLog = join(root, "calls.log");
  const toPosix = (p) => p.replace(/\\/g, "/");
  try {
    for (const count of [40, 41, 80]) {
      const lintable = Array.from(
        { length: count },
        (_, index) => `adlo/frontend/src/f${index}.ts`,
      ).join("\n");
      const script = [
        "npx() {",
        "  files=0",
        '  for arg in "$@"; do',
        '    case "$arg" in *.ts) files=$((files + 1));; esac',
        "  done",
        '  echo "$files" >> "$CALL_LOG"',
        "}",
        "set -e",
        block,
      ].join("\n");
      const result = spawnSync("sh", ["-c", script], {
        encoding: "utf8",
        env: {
          ...process.env,
          ROOT: toPosix(root),
          LINTABLE: lintable,
          CALL_LOG: toPosix(callLog),
        },
      });
      if (result.error?.code === "ENOENT") {
        t.skip("sh not available on this platform");
        return;
      }
      assert.equal(
        result.status,
        0,
        `eslint batching should succeed for ${count} staged files: ${result.stderr}`,
      );
      const expected = count === 40 ? "40\n" : count === 41 ? "40\n1\n" : "40\n40\n";
      assert.equal(readFileSync(callLog, "utf8"), expected, `chunk sizes for ${count} files`);
      rmSync(callLog, { force: true });
    }
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
