import test from "node:test";
import assert from "node:assert/strict";
import {
  claimKind,
  isCommentLine,
  parseDiffClaims,
  scanFileClaims,
  splitDiffByFile,
} from "./comment-claims.mjs";

test("only comment lines are considered", () => {
  assert.equal(isCommentLine("// 注释"), true);
  assert.equal(isCommentLine("  /// 文档注释"), true);
  assert.equal(isCommentLine(" * 块注释"), true);
  assert.equal(isCommentLine("<!-- html -->"), true);
  assert.equal(isCommentLine("# toml 注释"), true);
  assert.equal(isCommentLine("const label = '唯一入口';"), false);
});

test("classifies absolute and numeric claims", () => {
  assert.equal(claimKind("// 这是唯一入口"), "absolute");
  assert.equal(claimKind("// 永远不要这样做"), "absolute");
  assert.equal(claimKind("// 覆盖 3 个用例"), "numeric");
  assert.equal(claimKind("// 上限 50"), "numeric");
  assert.equal(claimKind("// 普通说明"), null);
});

test("catches the claim shapes that slipped through in the 2026-12-07 session", () => {
  // 那一轮 15+ 条注释漂移里只有一个被旧模式抓到；以下每条都是实际写错并被
  // R1/R2 审查抓出来的假断言，现在必须当场被门禁拦下。
  assert.equal(claimKind("// 运行状态在主区内只此一处表达"), "absolute");
  assert.equal(claimKind("// 该图标槽仅此一处声明"), "absolute");
  assert.equal(claimKind("// 全应用只有这一份清洗"), "absolute");
  assert.equal(claimKind("// 语义与改造前完全一致"), "absolute");
  assert.equal(claimKind("// 与 themes.css 逐值一致"), "absolute");
  assert.equal(claimKind("// 图片尺寸与书签 favicon 同尺寸"), "absolute");
  assert.equal(claimKind("// 下拉框与菜单卡片同宽"), "absolute");
  assert.equal(claimKind("// 提示文字最多两行不喧宾夺主"), "absolute");
  assert.equal(claimKind("// 该标记恒为 false"), "absolute");
});

test("catches the wording that cost the 2026-12-13 review rounds", () => {
  // 那一轮 7 个 R1 rev 里约一半只改注释措辞；以下每条都是实际被复审抓出的假断言。
  assert.equal(claimKind("// 落地统一带解析回调"), "absolute");
  assert.equal(claimKind("// 常规批次不得越过该值"), "absolute");
  assert.equal(claimKind("// 各行不会越界"), "absolute");
  assert.equal(claimKind("// 与该常量同量级"), "absolute");
  assert.equal(claimKind("// sentinel 必须在 terminated 之前到达"), "absolute");
});

test("keeps ordinary description wording out of the absolute-claim gate", () => {
  // 2026-12-26 retro：普通连接词/测试要求词反复误伤门禁。测试文件里的要求词、
  // hedge 前缀（可能/通常…）和「统一格式」这类普通搭配不是可证伪断言。
  assert.equal(
    claimKind("// 恢复按钮不得切换为禁用", {
      file: "adlo/frontend/src/app/features/terminal-settings/TerminalSettings.test.tsx",
    }),
    null,
  );
  assert.equal(
    claimKind("// 所有入口都必须走该校验", { file: "adlo/frontend/src/a.test.ts" }),
    null,
  );
  assert.equal(
    claimKind("// 可能都会触发 mousedown", { file: "adlo/frontend/src/menuSurface.tsx" }),
    null,
  );
  assert.equal(claimKind("// 可能存在多条路径都会触发"), null);
  assert.equal(claimKind("// 统一格式与命名"), null);
  assert.equal(claimKind("// 这个值不一定会命中缓存"), null);
  // 强断言词与生产代码的软断言仍拦截。
  assert.equal(
    claimKind("// 唯一入口不得切换", { file: "adlo/frontend/src/a.test.ts" }),
    "absolute",
  );
  assert.equal(
    claimKind("// 生产分支不得越过该值", { file: "adlo/frontend/src/a.ts" }),
    "absolute",
  );
  assert.equal(
    claimKind("// 所有请求都经过该校验", { file: "adlo/frontend/src/a.ts" }),
    "absolute",
  );
});

test("keeps provable-by-shape wording out of the net", () => {
  // `同构` 是架构对称描述，不是可证伪取值；`最多等待 N ms` 是超时预算，不是行数上限。
  assert.equal(claimKind("// 与 DSH 块同构"), null);
  assert.equal(claimKind("// 最多等待 2.5s，失败回退 GitHub"), null);
  assert.equal(claimKind("// 单次任务内最多写入轮数封顶"), null);
  // 「单一定义点」属于词内子串；独立使用的断言词仍拦截。
  assert.equal(claimKind("// WebView2 附加启动参数的单一定义点"), null);
  assert.equal(claimKind("// 这个值一定是缓存命中"), "absolute");
});

test("claim-allow suppresses the line", () => {
  assert.equal(claimKind("// 唯一入口 claim-allow: 由 router 单点构造"), null);
});

test("diff parsing keeps final-file line numbers", () => {
  const diff = [
    "diff --git a/src/a.ts b/src/a.ts",
    "--- a/src/a.ts",
    "+++ b/src/a.ts",
    "@@ -10,0 +11,2 @@",
    "+// 这是唯一入口",
    "+const x = 1;",
    "@@ -20,1 +23,1 @@",
    "-// old",
    "+// 覆盖 4 个用例",
  ].join("\n");
  assert.deepEqual(parseDiffClaims(diff, "src/a.ts"), [
    { file: "src/a.ts", line: 11, text: "// 这是唯一入口", kind: "absolute" },
    { file: "src/a.ts", line: 23, text: "// 覆盖 4 个用例", kind: "numeric" },
  ]);
});

test("non-comment additions are ignored", () => {
  const diff = [
    "--- a/a.rs",
    "+++ b/a.rs",
    "@@ -0,0 +1,2 @@",
    '+let s = "唯一";',
    "+// 正常注释",
  ].join("\n");
  assert.deepEqual(parseDiffClaims(diff, "a.rs"), []);
});

test("untracked file scan reports 1-based lines", () => {
  assert.deepEqual(scanFileClaims("let a = 1;\n// 唯一入口\n", "new.ts"), [
    { file: "new.ts", line: 2, text: "// 唯一入口", kind: "absolute" },
  ]);
});

test("block-comment continuation lines are comments", () => {
  const css = ["/* header", "   it is always true", "   */", "const x = 1; // 唯一"].join("\n");
  assert.deepEqual(scanFileClaims(css, "a.css"), [
    { file: "a.css", line: 2, text: "it is always true", kind: "absolute" },
  ]);
});

test("diff parsing tracks a newly added block comment across lines", () => {
  const diff = [
    "--- a/a.css",
    "+++ b/a.css",
    "@@ -0,0 +1,3 @@",
    "+/* header",
    "+   it is always true",
    "+   */",
  ].join("\n");
  assert.deepEqual(parseDiffClaims(diff, "a.css"), [
    { file: "a.css", line: 2, text: "it is always true", kind: "absolute" },
  ]);
});

test("diff parsing uses final file content to classify a continuation of an unchanged block", () => {
  const diff = ["--- a/a.css", "+++ b/a.css", "@@ -1,0 +2,1 @@", "+   it is always true"].join(
    "\n",
  );
  const file = ["/* header", "   it is always true", "   */"].join("\n");
  assert.deepEqual(parseDiffClaims(diff, "a.css", file), [
    { file: "a.css", line: 2, text: "it is always true", kind: "absolute" },
  ]);
  // 没有最终文件内容时，回退状态无法知道前面有未变更的 /*，保持旧行为。
  assert.deepEqual(parseDiffClaims(diff, "a.css"), []);
});

test("splits a multi-file diff into per-file chunks", () => {
  const diff = [
    "diff --git a/adlo/a.ts b/adlo/a.ts",
    "index 111..222 100644",
    "--- a/adlo/a.ts",
    "+++ b/adlo/a.ts",
    "@@ -0,0 +1 @@",
    "+// 唯一入口",
    "diff --git a/adlo/b.rs b/adlo/b.rs",
    "--- a/adlo/b.rs",
    "+++ b/adlo/b.rs",
    "@@ -0,0 +1 @@",
    "+// 覆盖 2 个用例",
    "",
  ].join("\n");
  const chunks = splitDiffByFile(diff);
  assert.deepEqual(
    chunks.map((chunk) => chunk.file),
    ["adlo/a.ts", "adlo/b.rs"],
  );
  assert.deepEqual(parseDiffClaims(chunks[0].text, chunks[0].file), [
    { file: "adlo/a.ts", line: 1, text: "// 唯一入口", kind: "absolute" },
  ]);
});

test("splitDiffByFile ignores the preamble and deletion targets", () => {
  const diff = [
    "diff --git a/gone.ts b/gone.ts",
    "deleted file mode 100644",
    "--- a/gone.ts",
    "+++ /dev/null",
  ].join("\n");
  assert.deepEqual(splitDiffByFile(diff), []);
});
