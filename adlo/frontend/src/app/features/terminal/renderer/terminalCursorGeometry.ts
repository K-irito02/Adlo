import type { TerminalCell, TerminalCursor } from '@shared/ipc/terminal-protocol';
import type { TerminalScreen } from '../model/terminalScreen';
import { textColumns } from '../model/terminalGlyphWidth';
import type { TerminalMetrics } from './terminalFont';

interface CursorSpan {
  /** 光标覆盖的起始列（宽字符尾格会归一化到首格）。 */
  col: number;
  /** 覆盖列数：普通字符 1，宽字符 2。 */
  columns: number;
  /** 起始格对应的单元格（宽字符为含字形的首格）。 */
  headCell: TerminalCell | undefined;
}

interface CursorGeometry extends CursorSpan {
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * 解析终端光标覆盖的单元格跨度：
 * - Ghostty 光标落在宽字符尾格时 `wideTail=true`，向前归一化到首格并覆盖 2 格；
 * - 光标落在宽字符首格时，下一格为空（宽字符尾格）且本格列宽为 2，同样覆盖 2 格。
 */
export function resolveCursorSpan(
  cells: readonly TerminalCell[],
  cursor: TerminalCursor,
): CursorSpan {
  const x = Math.max(0, cursor.viewportX);
  if (cursor.wideTail && x > 0) {
    const col = x - 1;
    const maxColumns = Math.max(1, Math.min(2, Math.max(0, cells.length - col)));
    return {
      col,
      columns: cells.length > 0 ? maxColumns : 2,
      headCell: cells[col],
    };
  }
  const headCell = cells[x];
  const nextCell = cells[x + 1];
  const wide =
    headCell !== undefined &&
    headCell.text !== '' &&
    nextCell !== undefined &&
    nextCell.text === '' &&
    textColumns(headCell.text) > 1;
  return {
    col: x,
    columns: wide ? 2 : 1,
    headCell,
  };
}

export function resolveCursorGeometry(
  screen: TerminalScreen,
  metrics: TerminalMetrics,
  cursor: TerminalCursor,
): CursorGeometry | null {
  if (!cursor.viewportHasValue) {
    return null;
  }
  const row = screen.rowsData[cursor.viewportY];
  const span = resolveCursorSpan(row?.cells ?? [], cursor);
  return {
    ...span,
    x: span.col * metrics.cellWidth,
    y: cursor.viewportY * metrics.cellHeight,
    width: span.columns * metrics.cellWidth,
    height: metrics.cellHeight,
  };
}
