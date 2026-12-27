import test from "node:test";
import assert from "node:assert/strict";
import {
  extractDocSourcePaths,
  extractDocSymbolRefs,
  findStaleDocPaths,
  findStaleDocPathsInChangedLines,
  resolvesInRepo,
  resolvesSymbolInRepo,
} from "./check-doc-source-paths.mjs";

const existsIn = (suffixes) => (candidate) => suffixes.some((suffix) => candidate.endsWith(suffix));
const noFiles = new Map();

test("extracts backticked source paths and skips globs, commands and prose", () => {
  const text = [
    "见 `terminalXtermPool.applyGrid` 与 `src/app/features/terminal/terminalXtermPool.ts`。",
    "通配 `crates/pty/src/*`、命令 `pnpm run check:changed`、外部 `references/foo.ts`。",
    "锚点 `src/app/stores/slices/tabLocation.ts:12-34` 仍应被抽取。",
  ].join("\n");
  const paths = extractDocSourcePaths(text).map((entry) => entry.path);
  assert.deepEqual(paths, [
    "src/app/features/terminal/terminalXtermPool.ts",
    "src/app/stores/slices/tabLocation.ts",
  ]);
});

test("resolves paths with or without adlo/ and frontend/ prefixes", () => {
  const exists = existsIn(["adlo/frontend/src/app/x.ts", "adlo/crates/server/src/x.rs"]);
  assert.equal(resolvesInRepo("src/app/x.ts", exists), true);
  assert.equal(resolvesInRepo("frontend/src/app/x.ts", exists), true);
  assert.equal(resolvesInRepo("crates/server/src/x.rs", exists), true);
  assert.equal(resolvesInRepo("src/app/gone.ts", exists), false);
});

test("reports stale paths with file and line; only the marked line is exempt", () => {
  const exists = existsIn(["adlo/frontend/src/app/x.ts"]);
  const text = ["line one", "see `src/app/gone.ts`", "see `src/app/x.ts`"].join("\n");
  const stale = findStaleDocPaths(text, "docs/architecture/x.md", exists, noFiles);
  assert.deepEqual(
    stale.map((entry) => [entry.line, entry.path]),
    [[2, "src/app/gone.ts"]],
  );
  assert.deepEqual(
    findStaleDocPaths(
      "see `src/app/gone.ts` doc-path-allow: historical",
      "docs/x.md",
      exists,
      noFiles,
    ),
    [],
  );
  // 文件级标记不再放过整份文档：未标记的行仍会被检查。
  assert.deepEqual(
    findStaleDocPaths(
      "doc-path-allow: historical\nsee `src/app/gone.ts`",
      "docs/x.md",
      exists,
      noFiles,
    ).map((entry) => entry.line),
    [2],
  );
});

test("changed-line scan catches new stale paths and ignores untouched historical lines", () => {
  const exists = existsIn(["adlo/frontend/src/app/x.ts"]);
  const diff = [
    "diff --git a/docs/analysis/adlo/features/builtin-browser.md b/docs/analysis/adlo/features/builtin-browser.md",
    "@@ -1,2 +1,2 @@",
    "-old `src/app/gone-old.ts`",
    "+new `src/app/gone-new.ts`",
    " context `src/app/gone-context.ts`",
    "@@ -10,0 +11,1 @@",
    "+`src/app/gone-later.ts`",
  ].join("\n");
  const stale = findStaleDocPathsInChangedLines(
    diff,
    "docs/analysis/adlo/features/builtin-browser.md",
    exists,
    noFiles,
  );
  assert.deepEqual(
    stale.map((entry) => [entry.line, entry.path]),
    [
      [1, "src/app/gone-new.ts"],
      [11, "src/app/gone-later.ts"],
    ],
  );
});

test("validates module.member symbols only when that module exists", () => {
  const filesByName = new Map([
    ["terminalTiming", ["adlo/frontend/src/app/features/terminal/terminalTiming.ts"]],
  ]);
  const refs = extractDocSymbolRefs(
    "见 `terminalTiming.scheduleTerminalFrame` 与 `externalApi.foo`",
  );
  assert.deepEqual(
    refs.map((entry) => `${entry.module}.${entry.member}`),
    ["terminalTiming.scheduleTerminalFrame", "externalApi.foo"],
  );
  // 同名 module 存在时 member 需在文件里出现；未知 module 跳过。
  assert.equal(resolvesSymbolInRepo(refs[0], filesByName), true);
  assert.equal(
    resolvesSymbolInRepo({ module: "terminalTiming", member: "gone" }, filesByName),
    false,
  );
  assert.equal(resolvesSymbolInRepo(refs[1], filesByName), true);
  // 全小写接收者名撞上同名文件时，成员只要在任一同类源码存在即放行（如 `engine.resize`）。
  const receiverFiles = new Map([
    ["engine", ["adlo/crates/server/src/engine.rs"]],
    ["terminal_engine", ["adlo/crates/server/src/terminal_engine.rs"]],
  ]);
  assert.equal(resolvesSymbolInRepo({ module: "engine", member: "resize" }, receiverFiles), true);
  assert.equal(
    resolvesSymbolInRepo({ module: "engine", member: "gone_receiver_method" }, receiverFiles),
    false,
  );
  // 常量（SCREAMING_SNAKE）也参与校验，不再因为下划线被跳过。
  const constants = extractDocSymbolRefs("`terminalTiming.TERMINAL_READY_TIMEOUT_MS`");
  assert.equal(constants.length, 1);
});
