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

export interface HeavyLineChanges {
  removed: ReadonlySet<number>;
  added: ReadonlySet<number>;
}

export interface CollapsedLineRange {
  /** 1-based, inclusive. */
  fromLine: number;
  toLine: number;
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
    return { removed: new Set(), added: new Set() };
  }
  if (Math.max(baseLines.length, currentLines.length) > MAX_LINES) {
    return null;
  }
  if (baseLines.length === 0) {
    return {
      removed: new Set(),
      added: new Set(currentLines.map((_, index) => index + 1)),
    };
  }
  if (currentLines.length === 0) {
    return {
      removed: new Set(baseLines.map((_, index) => index + 1)),
      added: new Set(),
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
  while (baseIndex < baseLines.length || currentIndex < currentLines.length) {
    if (outOfBudget()) {
      return null;
    }
    if (baseIndex >= baseLines.length) {
      added.add(currentIndex + 1);
      currentIndex += 1;
      continue;
    }
    if (currentIndex >= currentLines.length) {
      removed.add(baseIndex + 1);
      baseIndex += 1;
      continue;
    }
    if (baseLines[baseIndex] === currentLines[currentIndex]) {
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

  return { removed, added };
}

/**
 * Inverts changed lines into collapsible unchanged blocks, keeping context
 * around every change. Short gaps stay visible so the diff remains readable.
 */
export function computeCollapsedUnchangedRanges(
  changed: ReadonlySet<number>,
  totalLines: number,
  contextLines = 3,
  minHiddenLines = 8,
): CollapsedLineRange[] {
  if (totalLines <= 0 || changed.size === 0) {
    return [];
  }
  const keep = new Uint8Array(totalLines + 2);
  for (const lineNumber of changed) {
    if (!Number.isInteger(lineNumber) || lineNumber < 1 || lineNumber > totalLines) {
      continue;
    }
    const from = Math.max(1, lineNumber - contextLines);
    const to = Math.min(totalLines, lineNumber + contextLines);
    for (let line = from; line <= to; line += 1) {
      keep[line] = 1;
    }
  }

  const ranges: CollapsedLineRange[] = [];
  let start = 0;
  for (let line = 1; line <= totalLines + 1; line += 1) {
    const hidden = line <= totalLines && keep[line] === 0;
    if (hidden && start === 0) {
      start = line;
    } else if (!hidden && start !== 0) {
      const end = line - 1;
      if (end - start + 1 >= minHiddenLines) {
        ranges.push({ fromLine: start, toLine: end });
      }
      start = 0;
    }
  }
  return ranges;
}
