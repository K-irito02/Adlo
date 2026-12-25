/**
 * 注释断言启发式（`review-snapshot` 与 `check:comment-claims` 共用）。
 *
 * 背景（2026-11-21 retro）：P4 R1 连续多轮的后半场都在核「注释说 X、代码是 Y」。
 * `review-snapshot` 原本把这条压到审查前（claims + ack），但它是「确认制」：
 * 作者只需要勾选，不会在写代码时被提醒。这里把同一套启发式抽出来，让日常门禁
 * 在**新增注释**出现绝对/计数断言时先失败，把整类发现挡在审查之前。
 *
 * 只覆盖代码注释（`.md` 由 P5 文档审查负责）；行级 `claim-allow` 可显式放行。
 */

/**
 * 注释里的「绝对断言」：默认门控，确认后由 claims-ack / claim-allow 放行。
 *
 * 三组来源：
 * 1. **逻辑绝对词**（`CLAIM_PATTERN` 首组）——词本身就宣告「无需再验」。
 * 2. **范围断言**：声称某物在整个界面 / 整个应用里只存在一份。
 *    2026-12-07 实测：「运行状态整页只有一处」为假——导航列行末另有状态点。
 * 3. **结构等同与数量上限**：声称与另一处取值相同，或给出可数的上限。
 *    同日实测三处：「语义与改造前一致」（同段自述改了两处）、
 *    「列表 Logo 与书签 favicon 尺寸相同」（14px vs 16px）、
 *    「.hint 提示不超过两行」（该规则没有任何行数约束）。
 *
 * 这两类都是「注释说 X、代码是 Y」的高发形态，且原模式全部漏检：那一轮
 * 15 条以上 finding 里只有 1 条被本门禁抓到。宁可多拦（`claim-allow: <证据>`
 * 一行放行，顺便留下证据），不要漏。
 *
 * `同构` 刻意不收：它描述「结构形状相同」的架构对称，不是可证伪的取值断言。
 * 「最多等待 N ms」这类超时预算也不收：上限作用在时间度量上，不在行数 / 数量上。
 *
 * 2026-12-13 补：`统一` / `不得` / `不会` / `同量级` / `必须` 也收（词表条目，claim-allow）。
 * 那一轮 R1 的 9 个 rev 里约一半只改注释措辞，触发词全是这五个（旧模式一个都没拦）。
 * 这些是「要求 + 全称」的自然语言形态；命中后改写为「当前实现…/本用例覆盖…」或加
 * `claim-allow: <证据>` 即可。
 *
 * 2026-12-26 细化：普通连接词在测试要求和带 hedge 的说明里不是可证伪断言：
 * - 测试文件（`*.test.*` / `__tests__/`）里的 `SOFT_CLAIM_PATTERN` 软词是需求表述，
 *   交给强断言词、数字断言与测试本身；强断言词与数字断言仍生效。
 * - 带 hedge 前缀（可能/通常/一般/往往/多数…）的软词不按绝对断言处理。
 * - `UNIFIED_CLAIM_PATTERN` 只在接动作/结果补语时算全称断言，避免「统一格式」
 *   「统一命名」这类普通描述误报。
 */
export const CLAIM_PATTERN =
  /必然|总是|永远|从不|唯一|(?<![单不])一定|不可达|不会走到|同量级|一律|always|never|unreachable|只此一|仅此一|只有这一|完全一致|逐值一致|逐句一致|逐条一致|同尺寸|同宽|同高|恒为|恒等于|最多\s*(?:\d+|[一二三四五六七八九十两]+)\s*(?:行|处|个|条)|至多\s*(?:\d+|[一二三四五六七八九十两]+)\s*(?:行|处|个|条)/i;

const SOFT_CLAIM_PATTERN = /不会|不得|必须|都会|所有[^，。；]*都|全部[^，。；]*都/;
const UNIFIED_CLAIM_PATTERN = /统一(?=\s*(?:为|成|走|用|由|经|通过|使用|调用|在|带|加|接入))/;
const TEST_PATH_PATTERN =
  /(?:(?:^|\/)__tests__\/|\.(?:test|spec)\.(?:ts|tsx|mts|cts|js|jsx|mjs|cjs)$)/i;
const HEDGE_PREFIX =
  /(?:可能|通常|一般|往往|有时|多数|大多|大概|基本|应该|容易|或许|也许)[^，。；]{0,12}$/;

/** 「数字断言」：注释/文案里的计数容易随代码漂移，与绝对断言同等门控。 */
export const NUMERIC_CLAIM_PATTERN =
  /\b\d+\s*(?:files?|tests?|passed)\b|\d+\s*个(?:用例|测试|文件|入口|步骤)|上限\s*\d+/i;

/** 行级放行标记：`// claim-allow: <证据或理由>`。 */
export const CLAIM_ALLOW_MARKER = "claim-allow";

const COMMENT_LINE_PATTERN = /^\s*(\/\/|\/\*|\*|<!--|#(?![![]))/;

export function isCommentLine(text) {
  return COMMENT_LINE_PATTERN.test(text);
}

function opensUnterminatedBlock(text) {
  return /^\s*\/\*/.test(text) && !text.slice(text.indexOf("/*") + 2).includes("*/");
}

function hasBlockCommentEnd(text) {
  return text.includes("*/");
}

/**
 * 计算整份文件中**行首起始**的注释行（1-based）。
 *
 * 覆盖 `//`、`/*` 起始及其续行、`*` 续行、`<!--`、`#`（TOML）。
 * 已知盲区：行尾才出现的 `/*`、行首不是 `/*` 的 JSX 注释、HTML 多行注释续行；
 * 这些形态仍由评审兜底，不在这里伪称全覆盖。
 *
 * 为什么需要：`isCommentLine` 只看单行行首。CSS/JS 的块注释续行通常以空格开头、
 * 不带 `*`（如 `   示例断言……`），单行判断看不到它仍在 `/* ... *\/` 内，于是绝对
 * 断言漏检（2026-12-09 R2 实测）。这里用块注释状态覆盖续行。
 */
export function commentLineNumbers(content) {
  const commentLines = new Set();
  let inBlock = false;
  content.split(/\r?\n/).forEach((text, index) => {
    const line = index + 1;
    if (inBlock) {
      commentLines.add(line);
      if (hasBlockCommentEnd(text)) {
        inBlock = false;
      }
      return;
    }
    if (!isCommentLine(text)) {
      return;
    }
    commentLines.add(line);
    if (opensUnterminatedBlock(text)) {
      inBlock = true;
    }
  });
  return commentLines;
}

/** `absolute` | `numeric` | `null`；`claim-allow` 行返回 null。 */
export function claimKind(text, options = {}) {
  return detectClaim(text, options)?.kind ?? null;
}

function isTestPath(file) {
  return TEST_PATH_PATTERN.test(String(file ?? "").replace(/\\/g, "/"));
}

function softClaimMatch(text, { file = "" } = {}) {
  const inTestFile = isTestPath(file);
  for (const pattern of [SOFT_CLAIM_PATTERN, UNIFIED_CLAIM_PATTERN]) {
    const scanner = new RegExp(
      pattern.source,
      pattern.flags.includes("g") ? pattern.flags : `${pattern.flags}g`,
    );
    for (const match of text.matchAll(scanner)) {
      const word = match[0];
      const prefix = text.slice(0, match.index ?? 0);
      if (HEDGE_PREFIX.test(prefix)) {
        continue;
      }
      // Test comments state requirements (e.g. reset button stays enabled); normative soft
      // words belong to test assertions, not absolute claims about production behavior.
      // Strong claim words and numeric assertions still apply to test files.
      if (inTestFile) {
        continue;
      }
      return word;
    }
  }
  return null;
}

function detectClaim(text, options = {}) {
  if (text.includes(CLAIM_ALLOW_MARKER)) {
    return null;
  }
  const absolute = CLAIM_PATTERN.exec(text);
  if (absolute) {
    return { kind: "absolute", match: absolute[0] };
  }
  const soft = softClaimMatch(text, options);
  if (soft) {
    return { kind: "absolute", match: soft };
  }
  const numeric = NUMERIC_CLAIM_PATTERN.exec(text);
  if (numeric) {
    return { kind: "numeric", match: numeric[0] };
  }
  return null;
}

/**
 * 命中的具体词（`null` 表示放行或未命中）。
 *
 * 报告只说「这行注释有问题」时，作者得回整行里找是哪个词触发的——2026-12-05
 * 实测被阻三次（分别命中绝对断言词表的三个不同条目），每次都要肉眼比对词表。
 * 这里把触发片段一并给出，报错直接可操作。
 */
export function claimMatch(text, options = {}) {
  return detectClaim(text, options)?.match ?? null;
}

/**
 * 解析 `git diff -U0` 的新增行，只挑注释里的断言。
 *
 * 入参是**单个文件**的 diff 文本；返回 `{ file, line, text, kind }`。
 * 行号从 hunk 头的 `+<start>` 起算，与最终文件一致。
 *
 * `fileContent` 可选：给出最终文件内容时用整份文件解析块注释，能覆盖
 * 「`/*` 本身是上下文、只有续行新增」的情况；未给出时退化为按新增行维护
 * 块注释状态（覆盖整段新注释）。
 */
export function parseDiffClaims(diffText, file, fileContent = null) {
  const hits = [];
  const knownCommentLines = fileContent === null ? null : commentLineNumbers(fileContent);
  let newLine = 0;
  let inBlock = false;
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
      const text = raw.slice(1);
      let commentLine;
      if (knownCommentLines) {
        commentLine = knownCommentLines.has(newLine);
      } else {
        commentLine = isCommentLine(text) || inBlock;
        if (commentLine) {
          if (opensUnterminatedBlock(text)) {
            inBlock = true;
          } else if (inBlock && hasBlockCommentEnd(text)) {
            inBlock = false;
          }
        }
      }
      const kind = commentLine ? claimKind(text, { file }) : null;
      if (kind) {
        hits.push({ file, line: newLine, text: text.trim(), kind });
      }
      newLine += 1;
    } else if (!raw.startsWith("-")) {
      newLine += 1;
    }
  }
  return hits;
}

/** 扫描整份新文件（未跟踪文件在 diff 里看不到）。 */
export function scanFileClaims(content, file) {
  const hits = [];
  const commentLines = commentLineNumbers(content);
  content.split(/\r?\n/).forEach((text, index) => {
    const kind = commentLines.has(index + 1) ? claimKind(text, { file }) : null;
    if (kind) {
      hits.push({ file, line: index + 1, text: text.trim(), kind });
    }
  });
  return hits;
}

/**
 * 把一份完整 `git diff` 拆成「单个文件」的块。
 *
 * 入参是 `git diff -U0` 的整体输出；返回 `{ file, text }[]`，`file` 取自
 * `+++ b/<path>`（已按 `core.quotepath=false` 取原始路径）。一次 git 调用即可
 * 覆盖全部文件，避免逐个文件 spawn（改动 200+ 文件时差异明显）。
 */
export function splitDiffByFile(diffText) {
  const chunks = [];
  let current = null;
  for (const line of diffText.split(/\r?\n/)) {
    if (line.startsWith("diff --git ")) {
      if (current) {
        chunks.push(current);
      }
      current = { file: null, text: `${line}\n` };
      continue;
    }
    if (!current) {
      continue;
    }
    current.text += `${line}\n`;
    if (!current.file && line.startsWith("+++ b/")) {
      // 含空格的路径由 git 追加 tab 分隔；去掉时间戳/尾注。
      current.file = line.slice("+++ b/".length).split("\t")[0];
    }
  }
  if (current) {
    chunks.push(current);
  }
  return chunks.filter((chunk) => typeof chunk.file === "string");
}

/** 统一输出格式：`file:line [kind: 触发词] text`（无触发词时只写 kind）。 */
export function formatClaim(hit) {
  const word = claimMatch(hit.text, { file: hit.file });
  const tag = word ? `${hit.kind}: ${word}` : hit.kind;
  return `${hit.file}:${hit.line} [${tag}] ${hit.text}`;
}
