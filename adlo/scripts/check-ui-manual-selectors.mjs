/**
 * UI 手册与设计文档的符号漂移检查：手册/规范里写的 class、aria-label、图标组件、
 * `renderIcon` 注册名、`--icon-*` 尺寸 token 必须仍存在于代码。
 *
 * 背景：`docs/operations/ui-manual/**` 是自动化用例的选择器来源，`docs/design-system/**`
 * 是组件规范；两者长期无人校验，出现过 `.adl-titlebar__drag`（实际已改名）、
 * 已删除的主题/语言按钮、`IconAlertTriangle`（已换圆形）、`--icon-2xl`（token 已删）
 * 等失效引用。
 *
 * 口径：
 * - class：`.adl-*` 必须出现在 `frontend/src/**` 的 TS/TSX/CSS 中；
 * - aria-label：`aria-label="X"` 必须在 zh-CN / en-US 字典的字符串值中找到 X；
 *   `aria-label*="X"` 按子串匹配。
 * - 图标组件：`IconXxx` 必须是 `app/icons` / design-system 的导出符号（目录/链接行跳过）；
 * - 注册名：`renderIcon("x")` 必须是 `ICON_PATHS` 的键；
 * - 尺寸 token：反引号里的 `--icon-*` 必须在 `styles/tokens.css` 中声明。
 * - 单行含 `ui-manual-allow` 的引用跳过（用于明确的历史/规划页）。
 *
 * 用法：`node scripts/check-ui-manual-selectors.mjs`（已挂入 check:repo / check:changed）。
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
export const repoRoot = path.resolve(here, "../..");
export const docsRoot = path.join(repoRoot, "docs/operations/ui-manual");
export const designDocsRoot = path.join(repoRoot, "docs/design-system");
export const srcRoot = path.join(repoRoot, "adlo/frontend/src");
const i18nRoot = path.join(srcRoot, "app/i18n");
const baselinePath = path.join(here, "ui-manual-selectors.baseline.json");

export const ALLOW_MARKER = "ui-manual-allow";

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

/** `.adl-*` token 及其行号。 */
export function extractClassTokens(text) {
  const out = [];
  const lines = text.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    for (const match of line.matchAll(/\.(adl-[a-z0-9_-]+)/g)) {
      out.push({ name: match[1], line: index + 1, raw: line });
    }
  }
  return out;
}

/** `aria-label="X"` / `aria-label*="X"` 及其行号。 */
export function extractAriaSelectors(text) {
  const out = [];
  const lines = text.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    for (const match of line.matchAll(/aria-label(=|\*=)"([^"]+)"/g)) {
      out.push({ label: match[2], exact: match[1] === "=", line: index + 1, raw: line });
    }
  }
  return out;
}

/** 源码中出现的全部 adl-* class（含 TSX className 与 CSS 选择器）。 */
export function collectKnownClasses() {
  const known = new Set();
  for (const file of walk(srcRoot, [".ts", ".tsx", ".css"])) {
    if (/__tests__|\.test\./.test(file)) continue;
    const text = fs.readFileSync(file, "utf8");
    for (const match of text.matchAll(/adl-[a-z0-9_-]+/g)) {
      known.add(match[0]);
    }
  }
  return known;
}

/** 字典里的全部字符串值（用于 aria-label 文本校验）。 */
export function collectKnownStrings() {
  const values = [];
  for (const file of walk(i18nRoot, [".ts"])) {
    if (/__tests__|\.test\./.test(file)) continue;
    const text = fs.readFileSync(file, "utf8");
    for (const match of text.matchAll(/'([^'\\\n]+)'|"([^"\\\n]+)"/g)) {
      values.push(match[1] ?? match[2]);
    }
  }
  return values;
}

/** `app/icons` 与设计系统注册表导出的图标符号（组件与 `IconName` 等类型）。 */
export function collectKnownIconComponents() {
  const names = new Set();
  const roots = [path.join(srcRoot, "app/icons"), path.join(srcRoot, "design-system/icons.ts")];
  for (const root of roots) {
    const files = fs.statSync(root).isDirectory() ? walk(root, [".ts", ".tsx"]) : [root];
    for (const file of files) {
      const text = fs.readFileSync(file, "utf8");
      for (const match of text.matchAll(
        /export (?:const|function|type|interface) (Icon[A-Z][A-Za-z0-9]*)/g,
      )) {
        names.add(match[1]);
      }
    }
  }
  return names;
}

/** 设计系统注册表 `ICON_PATHS` 的键（`renderIcon("…")` 用的名称）。 */
export function collectKnownRegistryIcons() {
  const iconsPath = path.join(srcRoot, "design-system/icons.ts");
  const text = fs.readFileSync(iconsPath, "utf8");
  const start = text.indexOf("const ICON_PATHS");
  const block = start >= 0 ? text.slice(start) : text;
  const names = new Set();
  for (const match of block.matchAll(/^\s{2}'?([a-z0-9-]+)'?:\s/gm)) {
    names.add(match[1]);
  }
  return names;
}

/** `tokens.css` 里声明的 `--icon-*` 尺寸 token。 */
export function collectKnownIconSizeTokens() {
  const tokensPath = path.join(srcRoot, "styles/tokens.css");
  if (!fs.existsSync(tokensPath)) return new Set();
  const text = fs.readFileSync(tokensPath, "utf8");
  return new Set([...text.matchAll(/(--icon-[a-z0-9-]+)\s*:/g)].map((match) => match[1]));
}

/** 文档里的图标组件引用；目录/链接行（`](./…`) 里的名称是分类标签，不是组件。 */
export function extractIconRefs(text) {
  const out = [];
  const lines = text.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    if (line.includes("](./")) continue;
    for (const match of line.matchAll(/\b(Icon[A-Z][A-Za-z0-9]*)\b/g)) {
      out.push({ name: match[1], line: index + 1, raw: line });
    }
  }
  return out;
}

/** 文档里的 `renderIcon("name")` 引用。 */
export function extractRegistryRefs(text) {
  const out = [];
  const lines = text.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    for (const match of lines[index].matchAll(/renderIcon\(\s*"([a-z0-9-]+)"/g)) {
      out.push({ name: match[1], line: index + 1, raw: lines[index] });
    }
  }
  return out;
}

/** 文档反引号里的 `--icon-*` 尺寸 token。 */
export function extractIconSizeRefs(text) {
  const out = [];
  const lines = text.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    for (const match of lines[index].matchAll(/`(--icon-[a-z0-9-]+)`/g)) {
      out.push({ name: match[1], line: index + 1, raw: lines[index] });
    }
  }
  return out;
}

/**
 * 文档里的代码符号漂移：图标组件名、`renderIcon` 注册名、图标尺寸 token。
 *
 * 只做高置信度匹配：图标组件是 PascalCase 标识符、注册名出现在 `renderIcon("…")`、
 * token 限定在 `--icon-*` 且必须带反引号。任意 `--foo` 反引号会把命令参数
 * （`--ne` / `--center`）与运行时注入的自定义属性误判进来，因此不纳入。
 */
export function checkDocSymbols(files, known) {
  const problems = [];
  for (const file of files) {
    const text = fs.readFileSync(file, "utf8");
    for (const ref of extractIconRefs(text)) {
      if (ref.raw.includes(ALLOW_MARKER)) continue;
      if (!known.icons.has(ref.name)) {
        problems.push({
          file,
          line: ref.line,
          message: `icon component "${ref.name}" is not exported by app/icons`,
        });
      }
    }
    for (const ref of extractRegistryRefs(text)) {
      if (ref.raw.includes(ALLOW_MARKER)) continue;
      if (!known.registry.has(ref.name)) {
        problems.push({
          file,
          line: ref.line,
          message: `renderIcon("${ref.name}") is not a design-system ICON_PATHS entry`,
        });
      }
    }
    for (const ref of extractIconSizeRefs(text)) {
      if (ref.raw.includes(ALLOW_MARKER)) continue;
      if (!known.iconSizes.has(ref.name)) {
        problems.push({
          file,
          line: ref.line,
          message: `icon size token "${ref.name}" is not declared in styles/tokens.css`,
        });
      }
    }
  }
  return problems;
}

export function checkManual(files, knownClasses, knownStrings) {
  const problems = [];
  for (const file of files) {
    const text = fs.readFileSync(file, "utf8");
    for (const token of extractClassTokens(text)) {
      if (token.raw.includes(ALLOW_MARKER)) continue;
      if (!knownClasses.has(token.name)) {
        problems.push({
          file,
          line: token.line,
          message: `class ".${token.name}" does not exist in frontend/src`,
        });
      }
    }
    for (const aria of extractAriaSelectors(text)) {
      if (aria.raw.includes(ALLOW_MARKER)) continue;
      const found = aria.exact
        ? knownStrings.includes(aria.label)
        : knownStrings.some((value) => value.includes(aria.label));
      if (!found) {
        problems.push({
          file,
          line: aria.line,
          message: `aria-label "${aria.label}" does not exist in zh-CN / en-US dictionaries`,
        });
      }
    }
  }
  return problems;
}

/** 基线键不含行号：文档增删行不会让整份基线失效。 */
export function problemKey(problem) {
  const absolute = path.isAbsolute(problem.file) ? problem.file : path.join(repoRoot, problem.file);
  const relative = path.relative(repoRoot, absolute).split(path.sep).join("/");
  return `${relative} :: ${problem.message}`;
}

export function splitByBaseline(problems, baselineEntries) {
  const known = new Set(baselineEntries);
  return {
    fresh: problems.filter((problem) => !known.has(problemKey(problem))),
    baselined: problems.filter((problem) => known.has(problemKey(problem))),
  };
}

function loadBaseline() {
  if (!fs.existsSync(baselinePath)) return [];
  try {
    const data = JSON.parse(fs.readFileSync(baselinePath, "utf8"));
    return Array.isArray(data.entries) ? data.entries : [];
  } catch {
    return [];
  }
}

function main() {
  if (!fs.existsSync(docsRoot)) {
    console.log("[check:ui-manual] no docs/operations/ui-manual; skipped");
    return;
  }
  const manualFiles = walk(docsRoot, [".md"]);
  const symbolFiles = [...manualFiles, ...walk(designDocsRoot, [".md"])];
  const problems = [
    ...checkManual(manualFiles, collectKnownClasses(), collectKnownStrings()),
    ...checkDocSymbols(symbolFiles, {
      icons: collectKnownIconComponents(),
      registry: collectKnownRegistryIcons(),
      iconSizes: collectKnownIconSizeTokens(),
    }),
  ];

  if (process.argv.includes("--update-baseline")) {
    const entries = [...new Set(problems.map(problemKey))].sort();
    fs.writeFileSync(
      baselinePath,
      `${JSON.stringify(
        {
          note: "漂移基线：应保持 0 条；新增漂移请直接修复，不要加入基线。",
          entries,
        },
        null,
        2,
      )}\n`,
      "utf8",
    );
    console.log(
      `[check:ui-manual] baseline updated (${entries.length} entries) -> ${path.relative(repoRoot, baselinePath)}`,
    );
    return;
  }

  const strict = process.argv.includes("--strict");
  const baseline = loadBaseline();
  const { fresh, baselined } = strict
    ? { fresh: problems, baselined: [] }
    : splitByBaseline(problems, baseline);

  if (fresh.length > 0) {
    console.log(`[check:ui-manual] ${fresh.length} new stale selector(s):`);
    for (const problem of fresh) {
      console.log(`  ${path.relative(repoRoot, problem.file)}:${problem.line} ${problem.message}`);
    }
    console.log(
      `\n[check:ui-manual] ${baselined.length} known historical drift(s) are baselined; fix them or rerun --update-baseline.`,
    );
    process.exit(1);
  }
  console.log(
    `[check:ui-manual] OK (${manualFiles.length} manual + ${symbolFiles.length - manualFiles.length} design-system files, ${baselined.length} baselined)`,
  );
}

const isMain =
  process.argv[1] && path.resolve(process.argv[1]) === path.resolve(fileURLToPath(import.meta.url));
if (isMain) {
  main();
}
