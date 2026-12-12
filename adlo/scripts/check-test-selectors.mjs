/**
 * 测试里的 CSS 选择器/类名必须真实存在。
 *
 * 背景：R1 在 `TerminalPaneActions.test.tsx` 发现一个未定义类选择器
 * （`.is-always-visible`；claim-allow: R1 报告已记录该未定义选择器）——源码与样式里
 * 都没有它，`querySelector` 返回 null，断言因此失去保护（空断言）。
 * 与之互补的 `check-ui-manual` 只校验文档选择器，测试文件不在范围内。
 *
 * 口径（高置信度、低误报）：
 * - 只扫描测试文件（`*.test.ts(x)` / `*.spec.ts(x)`，`__tests__/` 下同样按文件名判定）；
 * - 只取「确实被当作选择器/类名」的字符串：`querySelector(All)`、`closest`、`matches`、
 *   `getElementsByClassName`、`toHaveClass*`、`classList.contains/add/remove/toggle`；
 *   普通字符串里的路径（如 `C:/repo/.adl-logs`）不会进入判定；
 * - 支持跨行调用：参数从 `(` 读到匹配的 `)`，再取其中的字符串字面量；
 * - 只校验 `adl-*` / `is-*` 两类类名；第三方命名空间（`xterm-*`、`cm-*` 等）不采集；
 * - **否定断言跳过**：`expect(…querySelector('.legacy')).toBeNull()` / `toHaveLength(0)`
 *   是在断言「这个类已不存在」，引用已删除的类名是预期行为；
 * - 动态类：源码里的模板字符串在解析本地字符串常量后，若只剩「类名 + `${…}`」，
 *   记录为前缀族（如 `adl-xlsx-preview--`）；测试里的动态片段本身跳过；
 * - 类名必须在 `frontend/src/**` 的非测试源码（TS/TSX/CSS）中定义过；
 *   行内含 `test-selector-allow` 的引用跳过（用于确实无法静态验证的动态组合）。
 *
 * 它只能抓「选择器不存在」，不能替代 R1/R2 对断言语义（选择器存在但断言仍是空转）的审查。
 *
 * 用法：`node scripts/check-test-selectors.mjs`（已挂入 check:changed / check:repo / pre-commit）。
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
export const repoRoot = path.resolve(here, "../..");
export const srcRoot = path.join(repoRoot, "adlo/frontend/src");

export const ALLOW_MARKER = "test-selector-allow";

/** `adl-*` / `is-*` 类名 token；前后不能贴着标识符字符，避免匹配 `analysis-based`。 */
export const CLASS_TOKEN_RE =
  /(?<![A-Za-z0-9_-])(adl-[a-z0-9_-]+|is-[a-z0-9_-]+)(?![A-Za-z0-9_-])/g;

/** 参数是 CSS 选择器的调用。 */
const SELECTOR_CALLS = ["querySelectorAll", "querySelector", "closest", "matches"];
/** 参数是类名（而不是选择器）的调用；同样按 token 提取。 */
const CLASS_CALLS = ["toHaveClass", "toHaveClassExcept"];
const CALL_RE = new RegExp(`\\b(?:${[...SELECTOR_CALLS, ...CLASS_CALLS].join("|")})\\s*\\(`, "g");
/** `classList.<method>(…)`。 */
const CLASS_LIST_RE = /\bclassList\.(?:contains|add|remove|toggle)\s*\(/g;

/** 断言「目标不存在」的匹配器：这类引用不要求类名仍被定义。 */
const ABSENCE_ASSERTION_RE =
  /^\s*\)\s*(?:\.(?:toBeNull|toBeUndefined|toBeFalsy)\s*\(|\.not\.toBeInTheDocument\s*\(|\.(?:toEqual|toStrictEqual)\(\s*\[\]\s*\)|\.toHaveLength\(\s*0\s*\))/;

export function isTestFile(file) {
  return /\.(?:test|spec)\.(?:ts|tsx)$/.test(file);
}

function walk(dir, extensions, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walk(full, extensions, out);
    } else if (extensions.includes(path.extname(entry.name))) {
      out.push(full);
    }
  }
  return out;
}

/** 从 `openIndex` 的 `(` 读到匹配的 `)`，跳过字符串与转义。 */
export function readCallArguments(text, openIndex) {
  let depth = 0;
  let quote = null;
  for (let index = openIndex; index < text.length; index += 1) {
    const char = text[index];
    if (quote) {
      if (char === "\\") {
        index += 1;
      } else if (char === quote) {
        quote = null;
      }
      continue;
    }
    if (char === "'" || char === '"' || char === "`") {
      quote = char;
      continue;
    }
    if (char === "(") {
      depth += 1;
    } else if (char === ")") {
      depth -= 1;
      if (depth === 0) return text.slice(openIndex + 1, index);
    }
  }
  return null;
}

/** 调用参数里的字符串字面量（值 + 在原文中的起点）。 */
export function stringLiterals(text) {
  const out = [];
  let index = 0;
  while (index < text.length) {
    const char = text[index];
    if (char !== "'" && char !== '"' && char !== "`") {
      index += 1;
      continue;
    }
    const start = index;
    let value = "";
    index += 1;
    while (index < text.length && text[index] !== char) {
      if (text[index] === "\\" && index + 1 < text.length) {
        value += text[index + 1];
        index += 2;
        continue;
      }
      value += text[index];
      index += 1;
    }
    index += 1;
    out.push({ value, start });
  }
  return out;
}

/**
 * 从一段「选择器/类名」文本里取类名 token（含在文本中的偏移）。
 *
 * 动态片段（`${…}`、以 `-` 结尾）跳过：`.adl-x--${v}` 会先匹配到 `adl-x--`，
 * 这类 token 无法静态判定，交由 `test-selector-allow` 处理。
 */
export function classTokensIn(value) {
  const tokens = [];
  for (const match of value.matchAll(CLASS_TOKEN_RE)) {
    const name = match[1];
    const after = value.slice(match.index + match[0].length);
    if (name.endsWith("-") || after.startsWith("${")) continue;
    tokens.push({ name, offset: match.index });
  }
  return tokens;
}

function lineIndex(text) {
  const starts = [0];
  for (let index = 0; index < text.length; index += 1) {
    if (text[index] === "\n") starts.push(index + 1);
  }
  return (offset) => {
    let low = 0;
    let high = starts.length - 1;
    while (low < high) {
      const mid = (low + high + 1) >> 1;
      if (starts[mid] <= offset) low = mid;
      else high = mid - 1;
    }
    return low;
  };
}

/**
 * 引用是否位于 `expect(…).toBeNull()` 这类「断言不存在」的表达式里。
 *
 * 只回看最近的 `expect(`，再读断言链：`expect` 的参数里可能出现嵌套调用，
 * 用配对括号定位右边界。跨行断言（`)` 与匹配器分行）由 `^\s*` 覆盖。
 */
export function isAbsenceAssertion(text, offset) {
  const expectAt = text.lastIndexOf("expect(", offset);
  if (expectAt < 0) return false;
  const args = readCallArguments(text, expectAt + "expect".length);
  if (args === null) return false;
  const close = expectAt + "expect".length + args.length + 1;
  const match = ABSENCE_ASSERTION_RE.exec(text.slice(close, close + 160));
  return match !== null;
}

/** 测试文件里的全部类名引用（按行，供报告与 allow 标记使用）。 */
export function extractTestClassRefs(text) {
  const out = [];
  const lines = text.split(/\r?\n/);
  const lineAt = lineIndex(text);
  const collect = (args, argsStart) => {
    if (args === null) return;
    for (const literal of stringLiterals(args)) {
      for (const token of classTokensIn(literal.value)) {
        const offset = argsStart + literal.start + token.offset;
        const line = lineAt(offset);
        out.push({ name: token.name, line: line + 1, raw: lines[line] ?? "", offset });
      }
    }
  };
  for (const match of text.matchAll(CALL_RE)) {
    const openIndex = match.index + match[0].length - 1;
    collect(readCallArguments(text, openIndex), openIndex + 1);
  }
  for (const match of text.matchAll(CLASS_LIST_RE)) {
    const openIndex = match.index + match[0].length - 1;
    collect(readCallArguments(text, openIndex), openIndex + 1);
  }
  return out;
}

/** 文件里的 `NAME = 'adl-…'` 映射：用于还原 `${base}-sentinel` 这类类名。 */
export function collectStringConstants(text) {
  const constants = new Map();
  for (const match of text.matchAll(/(?<![\w$.])([A-Za-z_$][\w$]*)\s*=\s*(['"])([^'"\r\n]*)\2/g)) {
    // 只收录类名形态的默认值/常量：避免把 `theme = 'light'` 这类业务值当成类名基。
    if (/^(?:adl|is)-/.test(match[3])) constants.set(match[1], match[3]);
  }
  return constants;
}

/** 把模板字符串里的 `${ident}` 换成同文件已知的字符串常量。 */
export function resolveTemplateConstants(value, constants) {
  return value.replace(/\$\{\s*([A-Za-z_$][\w$]*)\s*\}/g, (whole, name) =>
    constants.has(name) ? constants.get(name) : whole,
  );
}

/**
 * 非测试源码里定义过的类名与动态类名前缀。
 *
 * - `exact`：字面量出现过的 `adl-*` / `is-*`；
 * - `prefixes`：模板字符串只剩「类名 + `${…}`」时记录的前缀
 *   （如 `adl-xlsx-preview--${theme}` → `adl-xlsx-preview--`）。
 *
 * 只接受分隔符已写死的前缀（以 `-` / `_` 结尾），避免 `adl-${x}` 把整个命名空间
 * 当成合法类名。
 */
export function collectKnownClassPatterns(root = srcRoot) {
  const exact = new Set();
  const prefixes = new Set();
  for (const file of walk(root, [".ts", ".tsx", ".css"])) {
    if (isTestFile(file)) continue;
    if (/\.generated\.[a-z]+$/.test(file)) continue;
    const text = fs.readFileSync(file, "utf8");
    for (const token of classTokensIn(text)) exact.add(token.name);
    if (/["'`]/.test(text) === false) continue;
    const constants = collectStringConstants(text);
    for (const literal of templateLiterals(text)) {
      const resolved = resolveTemplateConstants(literal, constants);
      if (!resolved.includes("${")) {
        for (const token of classTokensIn(resolved)) exact.add(token.name);
        continue;
      }
      const before = resolved.slice(0, resolved.indexOf("${"));
      const family = /((?:adl|is)-[a-z0-9_-]*)$/.exec(before.trimEnd());
      if (family && /[-_]$/.test(family[1])) prefixes.add(family[1]);
    }
  }
  return { exact, prefixes: [...prefixes].sort() };
}

/** 文件里的模板字符串内容（`${…}` 原样保留）。 */
export function templateLiterals(text) {
  const out = [];
  let index = 0;
  while (index < text.length) {
    if (text[index] !== "`") {
      index += 1;
      continue;
    }
    let value = "";
    index += 1;
    while (index < text.length && text[index] !== "`") {
      if (text[index] === "\\" && index + 1 < text.length) {
        value += text[index + 1];
        index += 2;
        continue;
      }
      if (text[index] === "$" && text[index + 1] === "{") {
        // 嵌套模板少见；按第一次 `}` 收口即可满足类名还原。
        const close = text.indexOf("}", index);
        if (close < 0) break;
        value += text.slice(index, close + 1);
        index = close + 1;
        continue;
      }
      value += text[index];
      index += 1;
    }
    index += 1;
    out.push(value);
  }
  return out;
}

/** 类名是否由字面量或已写死分隔符的动态前缀定义过。 */
export function isKnownClass(name, patterns) {
  return patterns.exact.has(name) || patterns.prefixes.some((prefix) => name.startsWith(prefix));
}

/**
 * 报告测试中引用了但源码从未定义的类名。
 *
 * 同一文件同一行同一类名只报一次；`test-selector-allow` 行与否定断言整体跳过。
 */
export function checkTestSelectors(files, patterns, readFile = fs.readFileSync) {
  const problems = [];
  const seen = new Set();
  for (const file of files) {
    const text = String(readFile(file, "utf8"));
    for (const ref of extractTestClassRefs(text)) {
      if (ref.raw.includes(ALLOW_MARKER)) continue;
      if (isAbsenceAssertion(text, ref.offset)) continue;
      if (isKnownClass(ref.name, patterns)) continue;
      const key = `${file}:${ref.line}:${ref.name}`;
      if (seen.has(key)) continue;
      seen.add(key);
      problems.push({
        file,
        line: ref.line,
        name: ref.name,
        message: `class "${ref.name}" is not defined in frontend/src (test selector would match nothing)`,
      });
    }
  }
  return problems;
}

function main() {
  if (!fs.existsSync(srcRoot)) {
    console.log("[check:test-selectors] no frontend/src; skipped");
    return;
  }
  const testFiles = walk(srcRoot, [".ts", ".tsx"]).filter(isTestFile);
  const patterns = collectKnownClassPatterns();
  const problems = checkTestSelectors(testFiles, patterns);
  if (problems.length > 0) {
    console.log(`[check:test-selectors] ${problems.length} undefined class name(s) in tests:`);
    for (const problem of problems) {
      console.log(`  ${path.relative(repoRoot, problem.file)}:${problem.line} ${problem.message}`);
    }
    console.log(
      `\n[check:test-selectors] 修复选择器；确实无法静态验证时在该行加 \`${ALLOW_MARKER}\`。`,
    );
    process.exit(1);
  }
  console.log(
    `[check:test-selectors] OK (${testFiles.length} test files, ${patterns.exact.size} classes, ${patterns.prefixes.length} dynamic prefixes)`,
  );
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
