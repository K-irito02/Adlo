/**
 * 无作用域共享选择器被「面板作用域规则」覆盖的检测。
 *
 * 背景（2026-12-05 R2 rev7 实测回归）：把 `.adl-tool-navigator__context--search`
 * 从各面板的 scoped 规则（`.adl-plugin-search .x`，特异性 0-2-0）下沉为共享的
 * 无作用域规则（`.x`，0-1-0）之后，`terminal-panel.css` 里一条早先为别的目的写的
 * 同名无作用域规则（`padding-top: 0`）按 import 顺序压过了共享声明——插件与浏览器
 * 搜索区的上内边距从 8px 变成 0。纯 CSS 文本断言看不见（两份文件风马牛不相及），
 * `check:css-globals` 也看不见（它只查「同一类在两个文件重复定义」，这里两边
 * 声明的是不同属性）。
 *
 * 本检查列出「同一个无作用域类在**同一层叠层**出现多次」的位置，供人判断是
 * 互补声明还是意外覆盖。默认只报告不改，`--strict` 才失败。
 *
 * 用法：
 *   node scripts/check-css-cascade.mjs           # 报告
 *   node scripts/check-css-cascade.mjs --strict  # 有同名多处即失败
 *   node scripts/check-css-cascade.mjs --selector .adl-tool-navigator__context--search
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const STYLES_DIR = path.join(ROOT, "frontend/src/styles");

/** 顶层（无祖先作用域）单类规则：行首 `.cls {` 或 `.cls:hover {`。 */
const BARE_CLASS = /^\.([a-z][a-z0-9_-]*)(?::[a-z-]+)*\s*\{/;

/**
 * 已知成对声明：同一无作用域类被拆到两个文件属历史设计，不算覆盖。
 * 与 `check:css-globals.mjs` 的 BASELINE 同源（那批类本就是历史拆分），
 * 这里额外登记「互补属性」的成对声明，避免一次报 30+ 条淹没有效信号。
 */
const KNOWN_PAIRS = new Set([
  "adl-icon",
  "adl-btn",
  "adl-cm-editor",
  "adl-cm-fold-marker--closed",
  "adl-cm-fold-marker--open",
  "adl-cm-scroller--no-hscroll",
  "adl-multitree-entry",
  "adl-multitree-scroll",
  "adl-multitree-scrollbar",
  "adl-tool-hint",
  "adl-tool-primary",
  "adl-tool-primary--scrollable",
  "adl-tool-list",
  "adl-tool-list__item",
  "adl-tool-list__item--terminal-tab",
  "adl-tool-list__item-btn",
  "adl-tool-navigator",
  "adl-tool-navigator__context",
  "adl-tool-navigator__context--tabs",
  "adl-tool-panel",
  "adl-tool-panel--browser",
  "adl-tool-panel--terminal",
  "adl-tool-panel--changes",
  "adl-tool-surface--files",
  "adl-tool-search",
  "adl-tool-context__iconbtn",
  "adl-shell__body",
  "adl-prompt-modal",
  "adl-prompt-modal__actions",
  "adl-split-pill",
  "adl-tree-node",
  "adl-tree-node__icon-before",
  "adl-outline-tree__item",
  "adl-outline-tree__row",
  "adl-multitree-entry__name",
  "adl-multitree-entry__namezone",
  "adl-multitree-entry__tree",
  "adl-multitree-entry__menu",
  "adl-update-card",
  "adl-update-card__line",
  "adl-unsupported-preview",
  "adl-filetree__meta",
  "adl-filetree__toggle",
  "adl-multitree-entry__actions",
  "adl-multitree-entry__count",
  "adl-multitree-entry__empty",
  "adl-multitree-entry__error",
  "adl-multitree-entry__expand",
  "adl-multitree-entry__expand-btn",
  "adl-multitree-entry__header",
  "adl-multitree-entry__menu--sub",
  "adl-multitree-entry__menu-item",
  "adl-multitree-entry__menu-item--with-sub",
  "adl-multitree-entry__menu-item-check",
  "adl-multitree-entry__menu-item-label",
  "adl-multitree-entry__menu-sep",
  "adl-multitree-scrollbar__thumb",
  "adl-file-context__dropdown",
  "tooltip",
]);

function readCss(dir) {
  const out = [];
  for (const dirent of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, dirent.name);
    if (dirent.isDirectory()) {
      out.push(...readCss(full));
    } else if (dirent.isFile() && dirent.name.endsWith(".css")) {
      out.push({
        file: path.relative(ROOT, full).replaceAll("\\", "/"),
        content: fs.readFileSync(full, "utf8"),
      });
    }
  }
  return out;
}

/** 收集 `{ cls → [{file, props}] }`，只认无作用域的顶层规则。 */
export function collectBareClassDeclarations(entries) {
  const byClass = new Map();
  for (const { file, content } of entries) {
    // 剥注释：注释里的示例选择器不应参与。
    const stripped = content.replace(/\/\*[\s\S]*?\*\//g, "");
    for (const line of stripped.split(/\r?\n/)) {
      const match = BARE_CLASS.exec(line);
      if (!match) {
        continue;
      }
      const cls = match[1];
      if (!byClass.has(cls)) {
        byClass.set(cls, []);
      }
      byClass.get(cls).push({ file, line: line.trim() });
    }
  }
  return byClass;
}

/** 同一无作用域类出现在多个文件（= 可能互相覆盖）的清单。 */
export function findCascadeRisks(entries, { selector } = {}) {
  const byClass = collectBareClassDeclarations(entries);
  const risks = [];
  for (const [cls, decls] of byClass) {
    const files = [...new Set(decls.map((d) => d.file))];
    if (files.length < 2 || KNOWN_PAIRS.has(cls)) {
      continue;
    }
    if (selector && `.${cls}` !== selector) {
      continue;
    }
    risks.push({ cls, files: files.sort(), declarations: decls });
  }
  return risks.sort((a, b) => a.cls.localeCompare(b.cls));
}

function main() {
  const argv = process.argv.slice(2);
  const strict = argv.includes("--strict");
  const selectorIndex = argv.indexOf("--selector");
  const selector = selectorIndex >= 0 ? argv[selectorIndex + 1] : undefined;

  const risks = findCascadeRisks(readCss(STYLES_DIR), { selector });
  if (risks.length === 0) {
    console.log("[css-cascade] OK (no bare-class declarations spanning files)");
    return;
  }
  const report = strict ? console.error : console.log;
  report(
    `[css-cascade] ${risks.length} 个无作用域类在多个样式表各声明一次（后加载者会覆盖前者的同名属性）：`,
  );
  for (const risk of risks) {
    report(`  .${risk.cls} -> ${risk.files.join(", ")}`);
  }
  if (strict) {
    process.exit(1);
  }
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main();
}
