/**
 * Heavy diff line numbers — a bounded, reliability-first line matcher.
 *
 * The heavy preview deliberately avoids a full diff (MergeView / syntax parsing).
 * This module only needs enough alignment to tint changed line numbers:
 * - local insert / delete / modify blocks resync through a 3-line context;
 * - anything that cannot be aligned inside the search window counts as
 *   unresolved, and a file with too many unresolved lines yields `null`
 *   (the UI then shows plain, uncolored line numbers).
 */

/** 对齐后的一段未变更行：两侧行号一一对应。 */
export interface UnchangedLineRun {
  baseFrom: number;
  baseTo: number;
  currentFrom: number;
  currentTo: number;
}

export interface HeavyLineChanges {
  removed: ReadonlySet<number>;
  added: ReadonlySet<number>;
  /** 对齐得到的未变更行段，供两栏折叠同步。 */
  unchangedRuns: readonly UnchangedLineRun[];
  baseLineCount: number;
  currentLineCount: number;
}

export interface CollapsedLineRange {
  /** 1-based, inclusive. */
  fromLine: number;
  toLine: number;
}

/** 同一段未变更行在两侧的折叠区间；某侧不足阈值时为 null（该侧保持可见）。 */
export interface CollapsedLineRangePair {
  base: CollapsedLineRange | null;
  current: CollapsedLineRange | null;
}

const SEARCH_WINDOW = 256;
const CONTEXT_LINES = 3;
const TIME_BUDGET_MS = 40;
const MAX_LINES = 50_000;
const MAX_UNRESOLVED_RATIO = 0.1;

function splitLines(content: string): string[] {
  if (content.length === 0) {
    return [];
  }
  return content.split(/\r\n|\r|\n/);
}

function contextMatches(
  baseLines: readonly string[],
  baseIndex: number,
  currentLines: readonly string[],
  currentIndex: number,
): boolean {
  const length = Math.min(
    CONTEXT_LINES,
    baseLines.length - baseIndex,
    currentLines.length - currentIndex,
  );
  if (length <= 0) {
    return false;
  }
  for (let offset = 0; offset < length; offset += 1) {
    if (baseLines[baseIndex + offset] !== currentLines[currentIndex + offset]) {
      return false;
    }
  }
  return true;
}

export function computeHeavyLineChanges(
  baseContent: string,
  currentContent: string,
): HeavyLineChanges | null {
  const baseLines = splitLines(baseContent);
  const currentLines = splitLines(currentContent);

  if (baseLines.length === 0 && currentLines.length === 0) {
    return {
      removed: new Set(),
      added: new Set(),
      unchangedRuns: [],
      baseLineCount: 0,
      currentLineCount: 0,
    };
  }
  if (Math.max(baseLines.length, currentLines.length) > MAX_LINES) {
    return null;
  }
  if (baseLines.length === 0) {
    return {
      removed: new Set(),
      added: new Set(currentLines.map((_, index) => index + 1)),
      unchangedRuns: [],
      baseLineCount: 0,
      currentLineCount: currentLines.length,
    };
  }
  if (currentLines.length === 0) {
    return {
      removed: new Set(baseLines.map((_, index) => index + 1)),
      added: new Set(),
      unchangedRuns: [],
      baseLineCount: baseLines.length,
      currentLineCount: 0,
    };
  }

  const removed = new Set<number>();
  const added = new Set<number>();
  const maxLines = Math.max(baseLines.length, currentLines.length);
  const maxUnresolved = Math.max(2, Math.ceil(maxLines * MAX_UNRESOLVED_RATIO));
  const deadline = performance.now() + TIME_BUDGET_MS;
  let unresolved = 0;
  let steps = 0;

  const outOfBudget = () => {
    steps += 1;
    return (steps & 15) === 0 && performance.now() > deadline;
  };

  let baseIndex = 0;
  let currentIndex = 0;
  const unchangedRuns: UnchangedLineRun[] = [];
  let runBaseFrom = -1;
  let runCurrentFrom = -1;
  // 只有两侧行号都同进同退时才算未变更；一旦出现增删改就收口当前段。
  const closeRun = () => {
    if (runBaseFrom < 0) {
      return;
    }
    unchangedRuns.push({
      baseFrom: runBaseFrom + 1,
      baseTo: baseIndex,
      currentFrom: runCurrentFrom + 1,
      currentTo: currentIndex,
    });
    runBaseFrom = -1;
    runCurrentFrom = -1;
  };
  while (baseIndex < baseLines.length || currentIndex < currentLines.length) {
    if (outOfBudget()) {
      return null;
    }
    if (baseIndex >= baseLines.length) {
      closeRun();
      added.add(currentIndex + 1);
      currentIndex += 1;
      continue;
    }
    if (currentIndex >= currentLines.length) {
      closeRun();
      removed.add(baseIndex + 1);
      baseIndex += 1;
      continue;
    }
    if (baseLines[baseIndex] === currentLines[currentIndex]) {
      if (runBaseFrom < 0) {
        runBaseFrom = baseIndex;
        runCurrentFrom = currentIndex;
      }
      baseIndex += 1;
      currentIndex += 1;
      continue;
    }

    let baseSkip = -1;
    for (let skip = 1; skip <= SEARCH_WINDOW && baseIndex + skip < baseLines.length; skip += 1) {
      if (outOfBudget()) {
        return null;
      }
      if (contextMatches(baseLines, baseIndex + skip, currentLines, currentIndex)) {
        baseSkip = skip;
        break;
      }
    }
    let currentSkip = -1;
    for (
      let skip = 1;
      skip <= SEARCH_WINDOW && currentIndex + skip < currentLines.length;
      skip += 1
    ) {
      if (outOfBudget()) {
        return null;
      }
      if (contextMatches(baseLines, baseIndex, currentLines, currentIndex + skip)) {
        currentSkip = skip;
        break;
      }
    }

    closeRun();
    if (baseSkip > 0 && (currentSkip < 0 || baseSkip <= currentSkip)) {
      for (let skip = 0; skip < baseSkip; skip += 1) {
        removed.add(baseIndex + skip + 1);
      }
      baseIndex += baseSkip;
    } else if (currentSkip > 0) {
      for (let skip = 0; skip < currentSkip; skip += 1) {
        added.add(currentIndex + skip + 1);
      }
      currentIndex += currentSkip;
    } else {
      removed.add(baseIndex + 1);
      added.add(currentIndex + 1);
      baseIndex += 1;
      currentIndex += 1;
      unresolved += 1;
      if (unresolved > maxUnresolved) {
        return null;
      }
    }
  }

  closeRun();
  return {
    removed,
    added,
    unchangedRuns,
    baseLineCount: baseLines.length,
    currentLineCount: currentLines.length,
  };
}

/**
 * 把对齐得到的未变更行段折算成两侧可折叠区间，`contextLines` 行留给变更处，
 * 短于 `minHiddenLines` 的段落保持可见。
 */
export function computeCollapsedUnchangedRangePairs(
  changes: HeavyLineChanges,
  contextLines = 3,
  minHiddenLines = 8,
): CollapsedLineRangePair[] {
  const pairs: CollapsedLineRangePair[] = [];
  for (const run of changes.unchangedRuns) {
    const base = trimRun(
      run.baseFrom,
      run.baseTo,
      contextLines,
      run.baseFrom > 1,
      run.baseTo < changes.baseLineCount,
    );
    const current = trimRun(
      run.currentFrom,
      run.currentTo,
      contextLines,
      run.currentFrom > 1,
      run.currentTo < changes.currentLineCount,
    );
    const baseHidden = hiddenLength(base);
    const currentHidden = hiddenLength(current);
    // 任一侧够长就折叠这一段：另一侧保持可见，不做无意义的隐藏。
    if (Math.max(baseHidden, currentHidden) < minHiddenLines) {
      continue;
    }
    pairs.push({
      base: baseHidden >= minHiddenLines ? base : null,
      current: currentHidden >= minHiddenLines ? current : null,
    });
  }
  return pairs;
}

function hiddenLength(range: CollapsedLineRange | null): number {
  return range ? range.toLine - range.fromLine + 1 : 0;
}

/** 收窄到变更处之外；贴文件首/尾的一侧没有相邻变更，无需留上下文。 */
function trimRun(
  from: number,
  to: number,
  contextLines: number,
  trimStart: boolean,
  trimEnd: boolean,
): CollapsedLineRange | null {
  const start = trimStart ? from + contextLines : from;
  const end = trimEnd ? to - contextLines : to;
  if (end < start) {
    return null;
  }
  return { fromLine: start, toLine: end };
}
