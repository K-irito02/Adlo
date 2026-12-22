#!/usr/bin/env node
/**
 * 源码字符串断言守卫。
 *
 * 大量接线用例用 `readFileSync` 读目标源码再 `expect(source).toContain('<identifier>')`
 * 做「删掉修复会变红」的回归锁。若字符串命中的是 `import` 语句或 props/interface
 * 声明，而不是真正调用/消费位置，删掉实现后用例仍然通过（2026-12-13 R1 实测 3 处）。
 *
 * 本检查只报「命中行均落在 import / interface / type 声明」的断言；允许：
 * - `toContain('foo(')` / `toContain('foo={')` 这类带调用/赋值标记的写法
 * - 行级 `source-assertion-allow` 或文件级同标记
 * - 负向断言（`not.toContain`）不检查（常用于断言旧引用已删除）
 *
 * 用法：node scripts/check-source-assertions.mjs
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..", "..");
const ALLOW_MARKER = "source-assertion-allow";

/** 候选测试文件：前端 src/dev 下的 .test.ts(x)。 */
export function listTestFiles(root) {
  const bases = [path.join(root, "adlo/frontend/src"), path.join(root, "adlo/frontend/dev")];
  const files = [];
  const walk = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        if (entry.name === "node_modules") continue;
        walk(full);
      } else if (/\.test\.tsx?$/.test(entry.name)) {
        files.push(full);
      }
    }
  };
  for (const base of bases) if (fs.existsSync(base)) walk(base);
  return files;
}

function stripComments(text) {
  return text.replace(/\/\*[\s\S]*?\*\//g, (match) => match.replace(/[^\n]/g, " "));
}

/** 从测试文件收集 `变量 → 目标源码路径`。 */
export function collectSourceTargets(text, testFile) {
  const targets = new Map();
  const pattern =
    /(?:const|let|var)\s+(\w+)\s*=\s*readFileSync\(\s*new URL\(\s*['"]([^'"]+)['"]\s*,\s*import\.meta\.url\s*\)/g;
  for (const match of text.matchAll(pattern)) {
    targets.set(match[1], path.resolve(path.dirname(testFile), match[2]));
  }
  return targets;
}

function lineKind(line, inDeclarationBlock) {
  if (/^\s*import\b/.test(line) || /^\s*export\b[^;]*\bfrom\b/.test(line)) return "import";
  if (inDeclarationBlock) return "declaration";
  return "code";
}

/** 只有真正的块声明（`interface X {` / `type X = {`）才影响后续行分类。 */
function opensDeclarationBlock(line) {
  return /^\s*(?:export\s+)?(?:interface\s+\w+|type\s+\w+\s*=)\s*\{/.test(line);
}

/**
 * 返回违规列表：
 * - `toContain` literal 在目标源码的命中行均落在 import / interface / type 声明；
 * - `toMatch` 正则在源码断言中使用跨行通配（`[\s\S]` / `[^]` / dotAll `s`），
 *   可能跨函数匹配到无关分支导致删掉实现后用例仍通过。
 * @returns {{testFile: string, line: number, variable: string, literal: string, target: string, kind?: string}[]}
 */
export function findViolations(testFile, testText, readTarget = fs.readFileSync) {
  if (testText.includes(ALLOW_MARKER)) return [];
  const targets = collectSourceTargets(testText, testFile);
  if (targets.size === 0) return [];
  const violations = [];
  const lines = testText.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    if (line.includes(ALLOW_MARKER)) continue;
    const match = /expect\(\s*(\w+)\s*\)\s*\.toContain\(\s*(['"`])([^'"`]+)\2\s*\)/.exec(line);
    if (!match) continue;
    const [, variable, , literal] = match;
    const target = targets.get(variable);
    if (!target || !fs.existsSync(target)) continue;
    // 带调用/赋值标记的断言天然只能命中实现行，不需要逐行扫描。
    if (/[(={]/.test(literal)) continue;
    // 懒加载消费位：`.then((m) => ({ default: m.X }))` 是消费，不是 import。
    if (/default:\s*m\.[A-Za-z_$][\w$]*/.test(literal)) continue;
    const targetText = stripComments(readTarget(target, "utf8"));
    const hitLines = targetText
      .split(/\r?\n/)
      .map((text, number) => ({ text, number: number + 1 }));
    const hits = hitLines.filter(({ text }) => text.includes(literal));
    if (hits.length === 0) continue;
    let inInterface = false;
    const kinds = [];
    for (const hit of hitLines) {
      if (opensDeclarationBlock(hit.text)) inInterface = true;
      if (hit.text.includes(literal)) kinds.push(lineKind(hit.text, inInterface));
      if (inInterface && /^\}/.test(hit.text)) inInterface = false;
    }
    if (kinds.length > 0 && kinds.every((kind) => kind !== "code")) {
      violations.push({
        testFile: path.relative(repoRoot, testFile),
        line: index + 1,
        variable,
        literal,
        target: path.relative(repoRoot, target),
      });
    }
  }

  for (const match of testText.matchAll(
    /expect\(\s*(\w+)\s*\)\s*\.toMatch\(\s*\/((?:\\.|[^/\n])+)\/([a-z]*)/g,
  )) {
    const variable = match[1];
    const pattern = match[2];
    const flags = match[3];
    const target = targets.get(variable);
    if (!target || !fs.existsSync(target)) continue;
    const index = match.index ?? 0;
    const lineStart = testText.lastIndexOf("\n", index - 1) + 1;
    const lineEnd = testText.indexOf("\n", index);
    const lineText = testText.slice(lineStart, lineEnd === -1 ? testText.length : lineEnd);
    if (lineText.includes(ALLOW_MARKER)) continue;
    if (!regexCrossesLines(pattern, flags)) continue;
    violations.push({
      testFile: path.relative(repoRoot, testFile),
      line: testText.slice(0, index).split("\n").length,
      variable,
      literal: `/${pattern}/${flags}`,
      target: path.relative(repoRoot, target),
      kind: "cross-line-regex",
    });
  }
  return violations;
}

/** 当前正则是否可能跨行匹配（`[\s\S]` / `[^]` / dotAll `s`）。 */
export function regexCrossesLines(pattern, flags = "") {
  if (flags.includes("s")) return true;
  return /\[\\[sSwWdD]\\[sSwWdD]\]|\[\^\]/.test(pattern);
}

function main() {
  const files = listTestFiles(repoRoot);
  const violations = [];
  for (const file of files) {
    const text = fs.readFileSync(file, "utf8");
    violations.push(...findViolations(file, text));
  }
  if (violations.length > 0) {
    console.error("[check-source-assertions] 源码断言存在失效风险：");
    for (const item of violations) {
      if (item.kind === "cross-line-regex") {
        console.error(
          `  - ${item.testFile}:${item.line} expect(${item.variable}).toMatch(${item.literal}) 使用跨行通配，可能匹配到其它函数/分支 → ${item.target}`,
        );
      } else {
        console.error(
          `  - ${item.testFile}:${item.line} expect(${item.variable}).toContain('${item.literal}') → ${item.target}`,
        );
      }
    }
    const first = violations[0];
    console.error(
      first.kind === "cross-line-regex"
        ? `  修法：toMatch 改成精确片段、单行正则或 [^}]* 等有界匹配；确需例外时在该行加 ${ALLOW_MARKER}。`
        : `  修法：toContain 断言改成调用/消费位置（如 '${first.literal}(' 或 '${first.literal}={{'），或在该行加 ${ALLOW_MARKER}。`,
    );
    process.exit(1);
  }
  console.log(`[check-source-assertions] OK (${files.length} test files)`);
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`[check-source-assertions] ${error.message}`);
    process.exit(1);
  }
}
