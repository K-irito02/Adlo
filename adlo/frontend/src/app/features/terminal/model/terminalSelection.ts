import type { TerminalScreen } from './terminalScreen';

interface TerminalSelectionPoint {
  col: number;
  row: number;
}

export interface TerminalSelection {
  start: TerminalSelectionPoint;
  end: TerminalSelectionPoint;
}

interface NormalizedSelection {
  start: TerminalSelectionPoint;
  end: TerminalSelectionPoint;
}

export function normalizeSelection(selection: TerminalSelection): NormalizedSelection {
  const { start, end } = selection;
  if (start.row < end.row || (start.row === end.row && start.col <= end.col)) {
    return { start: { ...start }, end: { ...end } };
  }
  return { start: { ...end }, end: { ...start } };
}

export function clampSelectionPoint(
  point: TerminalSelectionPoint,
  cols: number,
  rows: number,
): TerminalSelectionPoint {
  return {
    col: Math.max(0, Math.min(Math.max(0, cols - 1), point.col)),
    row: Math.max(0, Math.min(Math.max(0, rows - 1), point.row)),
  };
}

/** 当前行被本地选区覆盖的列区间（闭区间）；未覆盖返回 null。 */
export function selectionRowRange(
  selection: TerminalSelection | null,
  row: number,
  cols: number,
): { start: number; end: number } | null {
  if (!selection || cols <= 0) {
    return null;
  }
  const { start, end } = normalizeSelection(selection);
  if (row < start.row || row > end.row) {
    return null;
  }
  if (start.row === end.row) {
    if (start.col > end.col) {
      return null;
    }
    const from = Math.max(0, Math.min(cols - 1, start.col));
    const to = Math.max(0, Math.min(cols - 1, end.col));
    return from <= to ? { start: from, end: to } : null;
  }
  if (row === start.row) {
    return { start: Math.max(0, Math.min(cols - 1, start.col)), end: cols - 1 };
  }
  if (row === end.row) {
    return { start: 0, end: Math.max(0, Math.min(cols - 1, end.col)) };
  }
  return { start: 0, end: cols - 1 };
}

export function wordSelectionAt(
  screen: TerminalScreen,
  row: number,
  col: number,
): TerminalSelection {
  const cells = screen.rowsData[row]?.cells ?? [];
  const clamped = Math.max(0, Math.min(screen.cols - 1, col));
  const isWordChar = (text: string): boolean => /[\p{L}\p{N}_]/u.test(text);
  const at = cells[clamped]?.text ?? '';
  let start = clamped;
  let end = clamped;
  if (isWordChar(at)) {
    while (start > 0 && isWordChar(cells[start - 1]?.text ?? '')) {
      start -= 1;
    }
    while (end < screen.cols - 1 && isWordChar(cells[end + 1]?.text ?? '')) {
      end += 1;
    }
  } else if (at.trim() === '') {
    return { start: { row, col: clamped }, end: { row, col: clamped } };
  }
  return { start: { row, col: start }, end: { row, col: end } };
}

export function lineSelectionAt(
  screen: TerminalScreen,
  row: number,
  endCol: number,
): TerminalSelection {
  return {
    start: { row, col: 0 },
    end: { row, col: Math.max(0, Math.min(screen.cols - 1, endCol)) },
  };
}

export function selectionText(screen: TerminalScreen, selection: TerminalSelection): string {
  const { start, end } = normalizeSelection(selection);
  const lines: string[] = [];
  for (let row = start.row; row <= end.row; row += 1) {
    const data = screen.rowsData[row];
    if (!data) {
      lines.push('');
      continue;
    }
    const range = selectionRowRange(selection, row, screen.cols);
    if (!range) {
      lines.push('');
      continue;
    }
    let line = '';
    for (let col = range.start; col <= range.end; col += 1) {
      const text = data.cells[col]?.text ?? '';
      line += text;
    }
    lines.push(line.trimEnd());
  }
  return lines.join('\n');
}

const URL_PATTERN = /https?:\/\/[^\s"'<>]+/g;

interface LinkHit {
  url: string;
  colStart: number;
  colEnd: number;
}

/** Find URL hits on a visible row by cell column (approximate cell-to-text mapping). */
export function linkAtCell(screen: TerminalScreen, row: number, col: number): LinkHit | null {
  const data = screen.rowsData[row];
  if (!data) {
    return null;
  }
  let text = '';
  const colToIndex: number[] = [];
  for (let c = 0; c < screen.cols; c += 1) {
    const cellText = data.cells[c]?.text ?? '';
    colToIndex[c] = text.length;
    text += cellText;
  }
  URL_PATTERN.lastIndex = 0;
  let match: RegExpExecArray | null = URL_PATTERN.exec(text);
  while (match !== null) {
    const startIndex = match.index;
    const endIndex = startIndex + match[0].length - 1;
    const colStart = colToIndex.findIndex((index) => index >= startIndex);
    const colEnd = colToIndex.findIndex((index) => index > endIndex) - 1;
    const effectiveStart = colStart === -1 ? -1 : colStart;
    const effectiveEnd = colEnd === -1 ? screen.cols - 1 : colEnd;
    if (effectiveStart !== -1 && col >= effectiveStart && col <= effectiveEnd) {
      return { url: match[0], colStart: effectiveStart, colEnd: effectiveEnd };
    }
    match = URL_PATTERN.exec(text);
  }
  return null;
}

export function cellFromClientPoint(
  clientX: number,
  clientY: number,
  rect: { left: number; top: number; width: number; height: number },
  cellWidth: number,
  cellHeight: number,
): TerminalSelectionPoint {
  const localX = Math.max(0, clientX - rect.left);
  const localY = Math.max(0, clientY - rect.top);
  return {
    col: Math.max(0, Math.floor(localX / Math.max(1, cellWidth))),
    row: Math.max(0, Math.floor(localY / Math.max(1, cellHeight))),
  };
}
