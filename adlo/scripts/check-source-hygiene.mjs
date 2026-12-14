/**
 * 源码卫生检查（只查机械性、静默失效的编辑事故）。
 *
 * 背景：2026-10-25 有 3 处注释被脚本批量替换写成字面量 `\n`（PowerShell 单引号串），hygiene-allow
 * 静态门禁全绿，只有人工审查发现。这里把该失败模式变成确定性检查。
 *
 * 2026-11-01 扩展：批量编辑还会留下 U+FFFD / BOM / 常见 mojibake；未发布阶段也可能
 * 误加「兼容历史」代码。三类都走同一套「只查变更文件」的 tripwire。 // compat-allow: doc
 */
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { isThirdPartySkillPath } from "./third-party-skills.mjs";
import { isVendoredCratePath } from "./vendored-crates.mjs";

const SOURCE_EXTENSIONS = new Set([".rs", ".ts", ".tsx", ".mjs", ".css"]);
const CHECK_EXTENSIONS = new Set([...SOURCE_EXTENSIONS, ".json", ".md"]);
const COMMENT_PREFIX = /^\s*(\/\/|\/\*|\*)/;
const ALLOW_MARKER = "hygiene-allow";
const COMPAT_ALLOW_MARKER = "compat-allow";
// 兼容历史|历史格式|旧格式|数据格式兼容|旧版本迁移|legacy (data )?(format|compat)  // compat-allow: pattern list
const COMPAT_PATTERN =
  /兼容历史|历史(?:数据)?格式|旧(?:数据)?格式|数据格式兼容|旧版本迁移|legacy (?:data )?(?:format|compat)/i; // compat-allow: detector pattern
const MOJIBAKE_MARKERS = ["\u951f\u65a4\u62f7", "\u70eb\u70eb\u70eb", "\u5c6f\u5c6f\u5c6f"];
/** 临时诊断日志前缀：留下即生产日志噪声，必须清理。 */
const DEBUG_TAG_PATTERN = /\[(?:DBG-|ADL-DEBUG\])/;

/**
 * 测试临时目录必须进程唯一（uuid 或 `process::id()`）：固定名目录在并发跑同一
 * crate 的测试时会互删（本仓实测：watcher 测试盯着被删目录挂起 249s）。
 * 仅对新增行做 warning，不阻断（存量用例逐步清理）。
 */
const FIXED_TEMP_DIR_PATTERN = /temp_dir\(\)\s*\.join\(\s*"/;

/** 从 `git diff -U0` 输出解析「新增行」及其在**新文件**里的行号。纯函数，供单测。 */
export function parseAddedLines(diffText) {
  const lines = [];
  let newLine = 0;
  for (const raw of diffText.split(/\r?\n/)) {
    const hunk = /^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(raw);
    if (hunk) {
      newLine = Number(hunk[1]);
      continue;
    }
    if (raw.startsWith("+++") || raw.startsWith("---") || raw.startsWith("\\")) {
      continue;
    }
    if (raw.startsWith("+")) {
      lines.push({ line: newLine, text: raw.slice(1) });
      newLine += 1;
    } else if (raw.startsWith(" ")) {
      newLine += 1;
    }
  }
  return lines;
}

/** 固定名临时目录（新增行）。纯函数，供单测。 */
export function findFixedTempDirLines(lines) {
  return lines.filter((line) => FIXED_TEMP_DIR_PATTERN.test(line.text));
}

/**
 * 从 `git diff -U0` 的**删除行**里收集被删掉的声明名（函数 / 常量 / 类型 / 方法）。
 *
 * 用途：删除或改名后，注释/测试里经常还留着旧名字（`flushPendingWrites`、
 * `SHELL_COMMIT_INTERVAL_MS` 这类），普通门禁看不见，只能等审查逐轮发现。
 * 纯函数，供单测。
 */
export function parseRemovedSymbols(diffText) {
  const names = new Set();
  for (const raw of diffText.split(/\r?\n/)) {
    if (!raw.startsWith("-") || raw.startsWith("---")) {
      continue;
    }
    const line = raw.slice(1);
    for (const pattern of [
      /\b(?:fn|function|const|let|var|class|interface|type|enum|struct|trait|def)\s+([A-Za-z_$][\w$]*)/g,
      /^\s*(?:pub\s+)?(?:async\s+)?([A-Za-z_$][\w$]*)\s*\([^)]*\)\s*(?::[^{]+)?\{\s*$/g,
    ]) {
      for (const match of line.matchAll(pattern)) {
        names.add(match[1]);
      }
    }
  }
  return names;
}

const COMMENT_LINE_PATTERN = /^\s*(?:\/\/|\/\*|\*|#)/;

/**
 * 新增行里仍用反引号引用「已从仓库消失的符号」的注释（含 `hygiene-allow` 豁免）。
 * 纯函数，供单测。
 */
export function findStaleSymbolRefs(addedLines, goneSymbols) {
  const hits = [];
  for (const line of addedLines) {
    if (!COMMENT_LINE_PATTERN.test(line.text) || line.text.includes(ALLOW_MARKER)) {
      continue;
    }
    for (const name of goneSymbols) {
      if (line.text.includes(`\`${name}\``)) {
        hits.push({ line: line.line, name, text: line.text.trim() });
      }
    }
  }
  return hits;
}

/** 返回注释行里含字面量 `\n` 的行（1-based 行号）。纯函数，供单测。hygiene-allow */
export function findLiteralEscapedNewlines(text) {
  const hits = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (!COMMENT_PREFIX.test(line) || line.includes(ALLOW_MARKER)) {
      return;
    }
    // 去掉行内代码（反引号包裹）再判定：注释里引用语法示例（如 `.a,\n.b`）是合法的。
    const withoutInlineCode = line.replace(/`[^`]*`/g, "");
    if (!withoutInlineCode.includes("\\n")) {
      return;
    }
    hits.push({ line: index + 1, text: line.trim() });
  });
  return hits;
}

/** U+FFFD 替换字符通常意味着一次失败的编码转换/批量写入。 */
export function findReplacementChars(text) {
  const hits = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (!line.includes("\uFFFD")) {
      return;
    }
    if (line.includes(ALLOW_MARKER)) {
      return;
    }
    hits.push({ line: index + 1, text: line.trim() });
  });
  return hits;
}

/** 文件头 UTF-8 BOM；仓库统一无 BOM，防止 shell 写入带回 BOM。 */
export function hasBom(text) {
  return text.charCodeAt(0) === 0xfeff;
}

/** 临时诊断日志前缀 `[DBG-*]` / `[ADL-DEBUG]`。 hygiene-allow */
export function findDebugTags(text) {
  const hits = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (line.includes(ALLOW_MARKER) || !DEBUG_TAG_PATTERN.test(line)) {
      return;
    }
    hits.push({ line: index + 1, text: line.trim() });
  });
  return hits;
}

/**
 * 调试用 CDP 端口不得写进 Tauri 源码/配置：它会把 WebView 页面暴露给本机其它
 * 进程。桌面验证请用一次性环境变量 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`
 * （见 `.agents/rules/desktop-ui-verification.md`），不要提交到仓库。
 */
export function findDebugPortLeaks(relative, text) {
  if (
    !relative.startsWith("adlo/src-tauri/src/") &&
    relative !== "adlo/src-tauri/tauri.conf.json"
  ) {
    return [];
  }
  const hits = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (line.includes(ALLOW_MARKER)) {
      return;
    }
    if (line.includes("--remote-debugging-port")) {
      hits.push({ line: index + 1, text: line.trim() });
    }
  });
  return hits;
}

/** 常见中文 mojibake 序列（GBK/UTF-8 错配或未初始化内存）。 */
export function findMojibake(text) {
  const hits = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (line.includes(ALLOW_MARKER)) {
      return;
    }
    if (MOJIBAKE_MARKERS.some((marker) => line.includes(marker))) {
      hits.push({ line: index + 1, text: line.trim() });
    }
  });
  return hits;
}

/**
 * 未发布阶段禁止的数据格式兼容/旧版本代码。只做文本 tripwire： // compat-allow: doc
 * 外部协议（OS `NO_PROXY`、npm 逗号格式等）用 `compat-allow: <理由>` 显式豁免。
 */
export function findLegacyCompatibility(text) {
  const hits = [];
  text.split(/\r?\n/).forEach((line, index) => {
    if (line.includes(COMPAT_ALLOW_MARKER)) {
      return;
    }
    if (COMPAT_PATTERN.test(line)) {
      hits.push({ line: index + 1, text: line.trim() });
    }
  });
  return hits;
}

/** 兼容检查只覆盖产品源码与当前设计/架构文档；规则文本与历史计划不追溯。 */
export function isCompatibilityScope(relative) {
  return (
    relative.startsWith("adlo/") ||
    relative === "GLOSSARY.md" ||
    relative.startsWith("docs/design-system/") ||
    relative.startsWith("docs/architecture/")
  );
}

/**
 * 干净的 git 调用：显式 `-C repoRoot`，并剔除 hook 注入的 GIT_* 覆盖。
 * pre-push 钩子会把 `GIT_DIR` 设为相对路径；子目录（frontend）调用 git 时它解析失败，
 * 导致 base 退化成 HEAD、diff 为空（曾有审查因此漏扫）。
 */
function createGit(repoRoot) {
  const env = { ...process.env };
  for (const key of ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"]) {
    delete env[key];
  }
  return (args) => spawnSync("git", ["-C", repoRoot, ...args], { encoding: "utf8", env });
}

function readStdout(result) {
  return result.status === 0 ? (result.stdout ?? "") : "";
}

/**
 * 符号是否仍在**代码**里使用（含未跟踪文件）。
 *
 * 不能只看 `git grep` 是否命中：被删符号常被我们刚写的注释提到，命中会让检查自证
 * 通过。这里逐个匹配行过滤掉注释与文档，只有源码行算「仍存在」。git 出错时按
 * 「仍存在」处理，避免误报阻断提交。
 */
function symbolStillExists(git, name, cache) {
  if (cache.has(name)) {
    return cache.get(name);
  }
  const result = git(["grep", "-n", "-F", "-w", "--untracked", "--", name]);
  const exists = (result.stdout ?? "").split(/\r?\n/).some((entry) => {
    const matched = /^([^:]+):\d+:(.*)$/.exec(entry);
    if (!matched) {
      return false;
    }
    const [, file, content] = matched;
    if (!/\.(?:rs|ts|tsx|js|jsx|mjs|cjs|css|py|go|java|c|cc|cpp|h|hpp)$/i.test(file)) {
      return false;
    }
    return !COMMENT_LINE_PATTERN.test(content);
  });
  cache.set(name, exists);
  return exists;
}

function changedFiles(git, overrideBase) {
  let base = overrideBase;
  if (!base) {
    const upstream = readStdout(git(["rev-parse", "--abbrev-ref", "@{u}"])).trim();
    if (upstream) {
      base = upstream;
    } else {
      const originMain = readStdout(
        git(["rev-parse", "--verify", "--quiet", "origin/main"]),
      ).trim();
      base = originMain ? "origin/main" : "HEAD";
    }
  }
  const tracked = readStdout(git(["diff", "--name-only", "--diff-filter=ACMR", base]));
  const untracked = readStdout(git(["ls-files", "--others", "--exclude-standard", "--full-name"]));
  const untrackedFiles = untracked
    .split(/\r?\n/)
    .map((file) => file.trim())
    .filter(Boolean);
  const files = [...new Set([...tracked.split(/\r?\n/), ...untrackedFiles])]
    .map((file) => file.trim())
    .filter((file) => CHECK_EXTENSIONS.has(path.extname(file)));
  return { base, files, untracked: untrackedFiles };
}

/** 从 cwd 向上找 `.git`（工作树里是文件、普通仓库是目录），不依赖可能被 hook 改写的 GIT_DIR。 */
function findRepoRoot(start) {
  let dir = path.resolve(start);
  for (;;) {
    if (existsSync(path.join(dir, ".git"))) {
      return dir;
    }
    const parent = path.dirname(dir);
    if (parent === dir) {
      return null;
    }
    dir = parent;
  }
}

function main() {
  const repoRoot = findRepoRoot(process.cwd());
  if (!repoRoot) {
    console.error("[hygiene] not inside a git repo");
    process.exit(1);
  }

  const git = createGit(repoRoot);
  const baseIndex = process.argv.indexOf("--base");
  const overrideBase = baseIndex === -1 ? undefined : process.argv[baseIndex + 1];
  if (baseIndex !== -1 && (!overrideBase || overrideBase.startsWith("--"))) {
    console.error("[hygiene] --base needs a ref (e.g. --base HEAD)");
    process.exit(2);
  }
  const { base, files, untracked } = changedFiles(git, overrideBase);
  const untrackedSet = new Set(untracked);
  if (process.env.ADL_HYGIENE_DEBUG === "1") {
    console.error(`[hygiene:debug] repoRoot=${repoRoot} base=${base} files=${files.length}`);
  }

  const offenders = [];
  const warnings = [];
  /** 同一符号在多个文件里只查一次 `git grep`。 */
  const symbolCache = new Map();
  for (const relative of files) {
    const absolute = path.join(repoRoot, relative);
    let text;
    try {
      text = readFileSync(absolute, "utf8");
    } catch {
      continue;
    }
    const extension = path.extname(relative);
    // 第三方技能正文是上游内容；只保留编码类检查，产品代码的静默编辑
    // 与兼容措辞门禁不适用于它们（边界见 third-party-skills.mjs）。
    const thirdPartySkill = isThirdPartySkillPath(relative);
    // vendored crate 的上游源码要能和发布包逐字比对，同理不套用「我们怎么写代码」
    // 的门禁（边界见 vendored-crates.mjs）；编码类检查仍然适用——那是我们搬运时
    // 可能引入的损坏，与上游原文无关。
    const vendoredSource = isVendoredCratePath(relative);

    // 新增行（新文件行号）按需计算：`legacy-compat` / `temp-dir` 只针对本次改动，
    // 避免「碰一下老文件」就被历史遗留措辞连坐（本仓实测：改 pending 逻辑时被
    // 文件里既有的「旧格式 .doc」注释拦下，被迫加无关的 compat-allow）。
    let addedMemo;
    let diffMemo;
    const diffText = () => {
      if (diffMemo !== undefined) {
        return diffMemo;
      }
      diffMemo = untrackedSet.has(relative)
        ? ""
        : readStdout(git(["diff", "-U0", "--no-color", base, "--", relative]));
      return diffMemo;
    };
    const addedLines = () => {
      if (addedMemo !== undefined) {
        return addedMemo;
      }
      if (untrackedSet.has(relative)) {
        addedMemo = text
          .split(/\r?\n/)
          .map((lineText, index) => ({ line: index + 1, text: lineText }));
        return addedMemo;
      }
      addedMemo = parseAddedLines(diffText());
      return addedMemo;
    };

    if (!thirdPartySkill && !vendoredSource && SOURCE_EXTENSIONS.has(extension)) {
      // 字面量 `\n` 与诊断日志是「零基线」不变量：整文件仍全查（历史残留也应修）。
      for (const hit of findLiteralEscapedNewlines(text)) {
        offenders.push(`[literal \\n] ${relative}:${hit.line}  ${hit.text.slice(0, 160)}`);
      }
      for (const hit of findDebugTags(text)) {
        offenders.push(`[debug-tag] ${relative}:${hit.line}  ${hit.text.slice(0, 160)}`);
      }
      // 删除/改名后，注释仍以反引号引用已从仓库消失的符号（审查才知道，见 retro 2026-12-12）。
      const removed = [...parseRemovedSymbols(diffText())];
      // 只验证「新增注释里真的以反引号提到」的符号，避免为整条分支每个被删符号各起一次 `git grep`。
      const referenced = removed
        .filter((name) =>
          addedLines().some(
            (line) => COMMENT_LINE_PATTERN.test(line.text) && line.text.includes(`\`${name}\``),
          ),
        )
        .slice(0, 20);
      const gone = referenced.filter((name) => !symbolStillExists(git, name, symbolCache));
      for (const hit of findStaleSymbolRefs(addedLines(), gone)) {
        offenders.push(
          `[stale-symbol] ${relative}:${hit.line}  \`${hit.name}\` no longer exists; update the reference or add "hygiene-allow"`,
        );
      }
    }
    for (const hit of findReplacementChars(text)) {
      offenders.push(`[U+FFFD] ${relative}:${hit.line}  ${hit.text.slice(0, 160)}`);
    }
    for (const hit of findMojibake(text)) {
      offenders.push(`[mojibake] ${relative}:${hit.line}  ${hit.text.slice(0, 160)}`);
    }
    if (hasBom(text)) {
      offenders.push(`[BOM] ${relative}:1  UTF-8 BOM (write UTF-8 without BOM)`);
    }
    for (const hit of findDebugPortLeaks(relative, text)) {
      offenders.push(`[debug-port] ${relative}:${hit.line}  ${hit.text.slice(0, 160)}`);
    }
    if (!thirdPartySkill && !vendoredSource && isCompatibilityScope(relative)) {
      const hits = findLegacyCompatibility(
        addedLines()
          .map((line) => line.text)
          .join("\n"),
      );
      for (const hit of hits) {
        const source = addedLines()[hit.line - 1];
        offenders.push(
          `[legacy-compat] ${relative}:${source?.line ?? hit.line}  ${hit.text.slice(0, 160)}`,
        );
      }
    }
    if (
      relative.startsWith("adlo/crates/") &&
      relative.endsWith(".rs") &&
      (relative.includes("/tests/") || text.includes("#[cfg(test)]"))
    ) {
      for (const hit of findFixedTempDirLines(addedLines())) {
        warnings.push(
          `[temp-dir] ${relative}:${hit.line}  测试临时目录必须进程唯一（uuid 或 process::id()）`,
        );
      }
    }
  }

  if (offenders.length > 0) {
    console.error("[hygiene] changed files contain silent-edit hazards:");
    for (const entry of offenders) {
      console.error(`  ${entry}`);
    }
    console.error(
      '[hygiene] use edit/write (not shell -replace/Set-Content/sed). Add "hygiene-allow" for an intentional literal/encoding sample, or "compat-allow: <reason>" only for a real external format. The unreleased product must not carry data-format compatibility code.',
    );
    process.exit(1);
  }

  if (warnings.length > 0) {
    console.warn("[hygiene] advisory warnings (not failing):");
    for (const entry of warnings) {
      console.warn(`  ${entry}`);
    }
  }

  console.log("[hygiene] ok");
}

const isMain =
  Boolean(process.argv[1]) &&
  pathToFileURL(path.resolve(process.argv[1])).href.toLowerCase() === import.meta.url.toLowerCase();

if (isMain) {
  main();
}
