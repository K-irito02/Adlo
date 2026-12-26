/**
 * Stale-identifier guard: identifiers removed by a refactor must not creep back
 * into current sources. `tsc` cannot see string keys, mock method names or
 * type-erased casts, so a half-finished rename can compile and still be wrong.
 *
 * Scope: code trees (`adlo/frontend/src`, `adlo/frontend/dev`, `adlo/scripts`,
 * `adlo/frontend/scripts`, `adlo/src-tauri/src`) plus root manifests/configs that
 * carry comments (`adlo/src-tauri/Cargo.toml`, `adlo/Cargo.toml`, Vite/ESLint/
 * package configs). Docs are deliberately excluded — ADRs and plans quote old
 * names on purpose.
 *
 * Opt-out: put `stale-term-allow` on the same line (e.g. a migration note).
 *
 * Usage: `node scripts/check-stale-terms.mjs [--grep <regex>]` (grep = semantic-flip sweep for old phrasing)
 */
import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

const SCAN_DIRS = [
  "adlo/frontend/src",
  "adlo/frontend/dev",
  "adlo/frontend/scripts",
  "adlo/scripts",
  "adlo/src-tauri/src",
];
export const SCAN_FILES = [
  "adlo/src-tauri/Cargo.toml",
  "adlo/Cargo.toml",
  "adlo/frontend/vite.config.ts",
  "adlo/frontend/eslint.config.js",
  "adlo/frontend/package.json",
  "adlo/package.json",
];
const EXCLUDED_DIRS = new Set([".git", ".codegraph", "node_modules", "target", "dist"]);
const SELF_FILES = new Set([
  "adlo/scripts/check-stale-terms.mjs",
  "adlo/scripts/check-stale-terms.test.mjs",
]);
const TEXT_FILE = /\.(ts|tsx|js|jsx|mjs|cjs|rs|json|toml|css|html|ya?ml)$/i;

/** 已删除的标识符 → 替代写法（提示用）。 */
export const STALE_TERMS = [
  { term: "BookmarkTabItem", hint: "use BookmarkEntry" },
  { term: "TabFolderState", hint: "use BookmarkFolder (field: entries)" },
  { term: "TabFolderStateUpdate", hint: "use BookmarkFolderUpdate" },
  { term: "WorkspaceBookmarkEntry", hint: "use BookmarkEntry" },
  { term: "browserTabFolders", hint: "use browserBookmarkFolders" },
  { term: "browserBookmarkTabIdUrlMap", hint: "removed; entries carry url/iconUri themselves" },
  { term: "adl:browser.tabFolders", hint: "use adl:browser.bookmarkFolders" },
  { term: "adl:browser.tabIdUrlMap", hint: "removed" },
  { term: "clipboard_save_to_file", hint: "use app_save_file (fileSave domain)" },
  { term: "createBrowserFoldersSlice", hint: "use createBrowserBookmarkFoldersSlice" },
  { term: "FileOpenMethod", hint: "removed; file links always open in the right file panel" },
  { term: "fileOpenMethod", hint: "removed; file links always open in the right file panel" },
  { term: "file_open_method", hint: "removed; file links always open in the right file panel" },
  { term: "openMethod:fileOpenMethod", hint: "removed row; use openMethod:linkOpenMethod" },
  { term: "File open method", hint: "removed setting; say open in the right file panel" },
  { term: "文件打开方式", hint: "removed setting; say 在右侧文件面板打开" },
  { term: "LinkOpenMethod::External", hint: "removed; LinkOpenMethod accepts middle|panel only" },
  {
    term: "divider-strip",
    hint: "removed bridge strip; use the 3px seam hairline and right-panel resize handle",
  },
  {
    term: "divider strip",
    hint: "removed bridge strip; use the 3px seam hairline and right-panel resize handle",
  },
  {
    term: "divider_strip",
    hint: "removed bridge strip commands/permissions; use the 3px seam hairline",
  },
  {
    term: "DividerStrip",
    hint: "removed bridge strip components/hooks (useDividerStrip, DividerStripLayout)",
  },
  {
    term: "dividerStrip",
    hint: "removed bridge strip helpers/state; use the 3px seam hairline",
  },
  { term: "shouldShowStrip", hint: "removed with divider-strip; no child strip to show" },
  {
    term: "siblingWebviewNonce",
    hint: "removed bridge strip ordering state; sibling webview creation no longer remounts a strip",
  },
  {
    term: "bumpSiblingWebviewNonce",
    hint: "removed bridge strip ordering action",
  },
  {
    term: "sanitize_strip_bounds",
    hint: "removed with divider_strip; Bounds has no strip-specific validator",
  },
  {
    term: "__DIVIDER_STRIP__",
    hint: "removed bridge strip init-script config global",
  },
  {
    term: "分隔条 builder",
    hint: "removed bridge strip webview builder",
  },
  {
    term: "terminalHostVisibility",
    hint: "removed; use TerminalXtermPool.setHostVisible/getHostVisible and PooledXterm.hostVisible",
  },
  {
    term: "getTerminalHostVisibility",
    hint: "removed; use TerminalXtermPool.getHostVisible",
  },
  {
    term: "setTerminalHostVisibility",
    hint: "removed; use TerminalXtermPool.setHostVisible",
  },
  {
    term: "残留不可见键",
    hint: "removed wording; describe the current host visibility behavior",
  },
  {
    term: "残留键",
    hint: "removed wording; describe the current state explicitly",
  },
  {
    term: "本地测试构建按需",
    hint: "removed wording; local test builds default-on (ADR 0060)",
  },
  {
    term: "本地测试按需自动遥测",
    hint: "removed wording; local test builds default-on (ADR 0060)",
  },
  {
    term: "本地测试构建默认关闭",
    hint: "removed wording; local test builds default-on (ADR 0060)",
  },
  {
    term: "本地测试构建 / dev 也默认不启动",
    hint: "removed wording; local test builds default-on (ADR 0060)",
  },
  {
    term: "local test builds allow opt-in",
    hint: "removed wording; local test builds default-on (ADR 0060)",
  },
  {
    term: "local test builds still require runtime opt-in",
    hint: "removed wording; local test builds default-on (ADR 0060)",
  },
  {
    term: "local test builds default off",
    hint: "removed wording; local test builds default-on (ADR 0060)",
  },
  {
    term: "terminalReorderPanes",
    hint: "removed; custom layout swaps pane positions instead of reordering",
  },
  {
    term: "reorderPaneIds",
    hint: "removed; custom layout swaps pane positions instead of reordering",
  },
  {
    term: "handleReorderPanes",
    hint: "removed; custom layout swaps pane positions instead of reordering",
  },
  {
    term: "layout.rects",
    hint: "removed; derive geometry from layout tree/freeRects via layoutRects",
  },
  {
    term: "--adl-term-",
    hint: "removed preview CSS variables; apply tree preview inline geometry directly",
  },
  {
    term: "旧式自动网格",
    hint: "removed wording; defaultPaneLayout is the current automatic grid",
  },
  {
    term: "按此顺序行主序",
    hint: "removed wording; restore auto layout equalizes the preserved split tree",
  },
  {
    term: "LAST_EMIT",
    hint: "removed; browser event dedup lives per tab in browser_event_state::EventLedger",
  },
  {
    term: "LAST_HISTORY_URL",
    hint: "removed; history dedup lives per tab in browser_event_state::EventLedger",
  },
  {
    term: "should_emit_and_update",
    hint: "removed; use browser_event_state ledger dedup",
  },
  { term: "cleanup_history_dedup", hint: "removed; use forget_tab" },
  {
    term: "browser_events.rs",
    hint: "removed; use browser_event_state.rs / browser_navigation.rs",
  },
  {
    term: "content_scripts_for_all",
    hint: "removed; /plugin/content-scripts takes explicit ids",
  },
  {
    term: "load_gitignore_chain",
    hint: "removed; use IgnoreStack / GitignorePathResolver",
  },
  {
    term: "collect_text_files",
    hint: "removed; use SearchRun single-pass walker",
  },
  { term: "search_text_in_files", hint: "removed; use HitAccumulator" },
  {
    term: "get_first_commit_year",
    hint: "removed; use adl_workspace::first_commit_year (root commit year) and preview handleFirstCommitYear",
  },
  {
    term: "download_artifact_bytes",
    hint: "removed; stream to sink via download_to_sink + StagingSession",
  },
  {
    term: "MAX_TREE_NODES",
    hint: "removed; file tree loads per directory via list_tree_children with no global node budget",
  },
  {
    term: "list_tree_with_budget",
    hint: "removed; no node-count budget in file tree scans",
  },
  {
    term: "list_tree_inner",
    hint: "use list_tree_children (per-directory) or list_tree_complete (complete compatibility tree)",
  },
  {
    term: "collectGitignorePathsFromTree",
    hint: "removed; backend file-name search applies .gitignore filtering while traversing",
  },
  {
    term: "resolveCalibrationOptions",
    hint: "removed with the frontend tree-cache calibration gate",
  },
  {
    term: "applyTreeLoadedPrune",
    hint: "removed; prune the loaded-directory map instead of the full tree",
  },
  {
    term: "sortGitignoreRuleSets",
    hint: "removed dead helper; keep .gitignore rule ordering in the shared ignore helpers",
  },
  {
    term: "revealWorkspaceDirectory",
    hint: "removed; path-chain reveal uses ensureWorkspacePathLoaded / openMarkdownFileLink",
  },
  {
    term: "校准门",
    hint: "removed with the tree-cache calibration gate; describe per-directory loading/refresh instead",
  },
];

export function scanText(text, file = "<memory>") {
  const violations = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (line.includes("stale-term-allow")) {
      return;
    }
    for (const rule of STALE_TERMS) {
      if (line.includes(rule.term)) {
        violations.push({
          file,
          line: index + 1,
          term: rule.term,
          hint: rule.hint,
          text: line.trim().slice(0, 160),
        });
      }
    }
  });
  return violations;
}

/** 临时语义翻转扫描：按调用方给的旧行为短语全仓 grep（同样尊重 stale-term-allow）。 */
export function scanPattern(text, file, pattern) {
  const violations = [];
  const regex = pattern instanceof RegExp ? pattern : new RegExp(pattern);
  const flags = regex.flags.includes("g") ? regex.flags : `${regex.flags}g`;
  const globalRegex = new RegExp(regex.source, flags);
  text.split(/\r?\n/).forEach((line, index) => {
    if (line.includes("stale-term-allow")) {
      return;
    }
    globalRegex.lastIndex = 0;
    if (globalRegex.test(line)) {
      violations.push({
        file,
        line: index + 1,
        term: regex.source,
        hint: "matches --grep old-behavior phrase",
        text: line.trim().slice(0, 160),
      });
    }
  });
  return violations;
}

export function parseCliArgs(argv) {
  let grep = null;
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--grep") {
      const value = argv[index + 1];
      if (value === undefined || value.startsWith("--")) {
        throw new Error("--grep requires a regex pattern");
      }
      try {
        new RegExp(value);
      } catch (error) {
        throw new Error(`invalid --grep regex: ${error.message}`);
      }
      grep = value;
      index += 1;
      continue;
    }
    throw new Error(`unknown argument: ${arg}`);
  }
  return { grep };
}

function walk(root, dirAbsolute, out) {
  if (!fs.existsSync(dirAbsolute)) {
    return;
  }
  for (const entry of fs.readdirSync(dirAbsolute, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      if (EXCLUDED_DIRS.has(entry.name)) {
        continue;
      }
      walk(root, path.join(dirAbsolute, entry.name), out);
      continue;
    }
    if (!entry.isFile() || !TEXT_FILE.test(entry.name)) {
      continue;
    }
    const absolute = path.join(dirAbsolute, entry.name);
    const relative = path.relative(root, absolute).replace(/\\/g, "/");
    if (SELF_FILES.has(relative)) {
      continue;
    }
    out.push({ absolute, relative });
  }
}

/** Collect every scanned file (exported for tests / diagnostics). */
export function collectScanFiles(root = ROOT) {
  const out = [];
  for (const dir of SCAN_DIRS) {
    walk(root, path.join(root, dir), out);
  }
  for (const file of SCAN_FILES) {
    const absolute = path.join(root, file);
    if (!fs.existsSync(absolute) || !TEXT_FILE.test(file) || SELF_FILES.has(file)) {
      continue;
    }
    out.push({ absolute, relative: file });
  }
  return out;
}

function main() {
  let options;
  try {
    options = parseCliArgs(process.argv.slice(2));
  } catch (error) {
    console.error(`[check-stale-terms] ${error.message}`);
    process.exit(2);
  }
  const files = collectScanFiles();

  const violations = [];
  for (const { absolute, relative } of files) {
    let text;
    try {
      text = fs.readFileSync(absolute, "utf8");
    } catch {
      continue;
    }
    if (options.grep !== null) {
      violations.push(...scanPattern(text, relative, options.grep));
    } else {
      violations.push(...scanText(text, relative));
    }
  }

  if (violations.length > 0) {
    const scope = options.grep !== null ? `--grep "${options.grep}"` : "removed identifier(s)";
    console.error(`[check-stale-terms] found ${violations.length} ${scope}:`);
    for (const violation of violations) {
      console.error(
        `  ${violation.file}:${violation.line}  [${violation.term}] ${violation.hint}\n    ${violation.text}`,
      );
    }
    console.error(
      options.grep !== null
        ? "[check-stale-terms] old-behavior phrase still present; update the stale comments before entering P3/P4 (or add `stale-term-allow` for an intentional mention)."
        : "[check-stale-terms] These names were removed by a refactor; use the replacement (or add `stale-term-allow` for an intentional mention).",
    );
    process.exit(1);
  }

  console.log(
    options.grep !== null
      ? `[check-stale-terms] OK (--grep "${options.grep}" zero matches; ${files.length} files scanned)`
      : `[check-stale-terms] OK (${files.length} files scanned)`,
  );
}

const isMain =
  Boolean(process.argv[1]) &&
  path.resolve(process.argv[1]).toLowerCase() === fileURLToPath(import.meta.url).toLowerCase();

if (isMain) {
  main();
}
