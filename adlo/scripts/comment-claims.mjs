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
 */
export const CLAIM_PATTERN =
  /必然|总是|永远|从不|唯一|一定|不可达|不会走到|所有[^，。；]*都|全部[^，。；]*都|都会|一律|always|never|unreachable|只此一|仅此一|只有这一|完全一致|逐值一致|逐句一致|逐条一致|同尺寸|同宽|同高|恒为|恒等于|最多\s*(?:\d+|[一二三四五六七八九十两]+)\s*(?:行|处|个|条)|至多\s*(?:\d+|[一二三四五六七八九十两]+)\s*(?:行|处|个|条)/i;

/** 「数字断言」：注释/文案里的计数容易随代码漂移，与绝对断言同等门控。 */
export const NUMERIC_CLAIM_PATTERN =
  /\b\d+\s*(?:files?|tests?|passed)\b|\d+\s*个(?:用例|测试|文件|入口|步骤)|上限\s*\d+/i;

/** 行级放行标记：`// claim-allow: <证据或理由>`。 */
export const CLAIM_ALLOW_MARKER = "claim-allow";

const COMMENT_LINE_PATTERN = /^\s*(\/\/|\/\*|\*|<!--|#(?![![]))/;

export function isCommentLine(text) {
  return COMMENT_LINE_PATTERN.test(text);
}

/** `absolute` | `numeric` | `null`；`claim-allow` 行返回 null。 */
export function claimKind(text) {
  if (text.includes(CLAIM_ALLOW_MARKER)) {
    return null;
  }
  if (CLAIM_PATTERN.test(text)) {
    return "absolute";
  }
  if (NUMERIC_CLAIM_PATTERN.test(text)) {
    return "numeric";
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
export function claimMatch(text) {
  if (text.includes(CLAIM_ALLOW_MARKER)) {
    return null;
  }
  const absolute = CLAIM_PATTERN.exec(text);
  if (absolute) {
    return absolute[0];
  }
  const numeric = NUMERIC_CLAIM_PATTERN.exec(text);
  return numeric ? numeric[0] : null;
}

/**
 * 解析 `git diff -U0` 的新增行，只挑注释里的断言。
 *
 * 入参是**单个文件**的 diff 文本；返回 `{ file, line, text, kind }`。
 * 行号从 hunk 头的 `+<start>` 起算，与最终文件一致。
 */
export function parseDiffClaims(diffText, file) {
  const hits = [];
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
      const text = raw.slice(1);
      const kind = isCommentLine(text) ? claimKind(text) : null;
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
  content.split(/\r?\n/).forEach((text, index) => {
    const kind = isCommentLine(text) ? claimKind(text) : null;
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
  const word = claimMatch(hit.text);
  const tag = word ? `${hit.kind}: ${word}` : hit.kind;
  return `${hit.file}:${hit.line} [${tag}] ${hit.text}`;
}
