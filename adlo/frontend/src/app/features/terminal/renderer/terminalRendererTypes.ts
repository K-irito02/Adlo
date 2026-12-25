import type {
  TerminalCell,
  TerminalColors,
  TerminalCursor,
  TerminalRgb,
  TerminalRow,
} from '@shared/ipc/terminal-protocol';
import type { TerminalScreen } from '../model/terminalScreen';
import type { ResolvedCellStyle, TerminalMetrics, TerminalRenderTheme } from './terminalFont';
import { resolveCellStyle, sameRgb } from './terminalFont';
import { isGeometricGlyphText } from './terminalGlyphGeometry';
import type { TerminalSelection } from '../model/terminalSelection';
import type { TerminalImageResource } from '../model/terminalImageCache';

export interface TerminalSearchHighlight {
  matches: TerminalSelection[];
  current: TerminalSelection | null;
}

export interface TerminalPreedit {
  /** 预编辑所在的视口行。 */
  row: number;
  /** 预编辑起始列（光标列）。 */
  col: number;
  /** 预编辑覆盖层占用的总列数（文本列数 + 末尾光标 1 列）。 */
  columns: number;
}

export interface TerminalRenderer {
  readonly kind: 'webgl2' | 'canvas2d';
  resize(width: number, height: number, dpr: number): void;
  render(
    screen: TerminalScreen,
    metrics: TerminalMetrics,
    theme: TerminalRenderTheme,
    selection?: TerminalSelection | null,
    search?: TerminalSearchHighlight | null,
    images?: ReadonlyMap<number, TerminalImageResource>,
    cursorOverride?: TerminalCursor,
    preedit?: TerminalPreedit | null,
  ): void;
  dispose(): void;
}

interface TerminalTextRun {
  x: number;
  columns: number;
  text: string;
  style: ResolvedCellStyle;
}

interface TerminalBackgroundRun {
  x: number;
  columns: number;
  bg: TerminalRgb;
  bgCss: string;
}

function sameOptionalRgb(a?: TerminalRgb, b?: TerminalRgb): boolean {
  if (a === undefined || b === undefined) {
    return a === b;
  }
  return sameRgb(a, b);
}

/**
 * 按行聚合可绘制文本片段：
 * - 相邻且视觉样式相同的 cell 合并为 run；启用连字时整段交给浏览器 shaping，
 *   关闭时每个非空 cell 单独绘制，避免连字替换。
 * - 空文本 cell（宽字符尾格/空白）保留占位但不进入文本 run，避免破坏列对齐。
 * - `maxColumns` 限制单 run 列数，避免 WebGL2 图集 tile 超宽被丢弃。
 */
export function buildTextRuns(
  cells: readonly TerminalCell[],
  metrics: TerminalMetrics,
  mergeForLigatures = metrics.ligatures,
  maxColumns = Number.POSITIVE_INFINITY,
): TerminalTextRun[] {
  const runs: TerminalTextRun[] = [];
  const columnLimit = Math.max(1, maxColumns);
  let current: TerminalTextRun | null = null;
  for (let x = 0; x < cells.length; x += 1) {
    const cell = cells[x];
    if (cell.text === '') {
      // 空白格 / 宽字符尾格不进入文本 run，避免把尾部空白算进字宽造成纹理拉伸。
      current = null;
      continue;
    }
    const style = resolveCellStyle(cell);
    if (isGeometricGlyphText(cell.text)) {
      // 块元素/受支持框线按单元格几何绘制（见 terminalGlyphGeometry），不与相邻文本合并且不走字形图集；
      // 其余框线字符返回 null 并回退普通字形 run。
      current = null;
      runs.push({ x, columns: 1, text: cell.text, style });
      continue;
    }
    if (
      current &&
      mergeForLigatures &&
      current.columns < columnLimit &&
      sameRgb(current.style.fg, style.fg) &&
      sameRgb(current.style.bg, style.bg) &&
      current.style.bold === style.bold &&
      current.style.italic === style.italic &&
      current.style.faint === style.faint &&
      current.style.underline === style.underline &&
      sameOptionalRgb(current.style.underlineColor, style.underlineColor) &&
      current.style.strikethrough === style.strikethrough &&
      current.style.overline === style.overline &&
      current.style.invisible === style.invisible
    ) {
      current.text += cell.text;
      current.columns += 1;
    } else {
      current = {
        x,
        columns: 1,
        text: cell.text,
        style,
      };
      runs.push(current);
    }
  }
  return runs;
}

export function resolveRenderRowCells(
  row: TerminalRow,
  colors: TerminalColors,
  preedit?: TerminalPreedit | null,
): readonly TerminalCell[] {
  if (!preedit || preedit.row !== row.y || preedit.columns <= 0) {
    return row.cells;
  }
  const cells = row.cells;
  const col = Math.max(0, Math.min(cells.length, Math.trunc(preedit.col)));
  const columns = Math.max(0, Math.min(cells.length - col, Math.trunc(preedit.columns)));
  if (columns === 0) {
    return cells;
  }
  const blank = (): TerminalCell => ({
    text: '',
    flags: 0,
    fg: colors.foreground,
    bg: colors.background,
    underlineColor: undefined,
    selected: false,
  });
  const shifted: TerminalCell[] = cells.slice(0, col);
  for (let index = 0; index < columns; index += 1) {
    shifted.push(blank());
  }
  for (let index = col; index < cells.length - columns; index += 1) {
    shifted.push(cells[index]);
  }
  return shifted;
}

export function shiftRangeForPreedit(
  range: { start: number; end: number } | null | undefined,
  y: number,
  cols: number,
  preedit?: TerminalPreedit | null,
): { start: number; end: number } | null {
  if (!range) {
    return null;
  }
  if (!preedit || preedit.row !== y || preedit.columns <= 0 || cols <= 0) {
    return range;
  }
  const col = Math.max(0, Math.min(cols, Math.trunc(preedit.col)));
  const columns = Math.max(0, Math.min(cols - col, Math.trunc(preedit.columns)));
  if (columns === 0) {
    return range;
  }
  const shift = (value: number): number => (value >= col ? value + columns : value);
  const start = Math.max(0, shift(range.start));
  const end = Math.min(cols - 1, shift(range.end));
  if (start > cols - 1 || start > end) {
    return null;
  }
  return { start, end };
}

export function buildBackgroundRuns(cells: readonly TerminalCell[]): TerminalBackgroundRun[] {
  const runs: TerminalBackgroundRun[] = [];
  let current: TerminalBackgroundRun | null = null;
  for (let x = 0; x < cells.length; x += 1) {
    // 反显格背景是交换后的 fg，背景段与默认背景判断都读取解析后的 bg。
    const bg = resolveCellStyle(cells[x]).bg;
    const bgCss = `rgb(${bg.r}, ${bg.g}, ${bg.b})`;
    if (current && current.bgCss === bgCss) {
      current.columns += 1;
    } else {
      current = { x, columns: 1, bg, bgCss };
      runs.push(current);
    }
  }
  return runs;
}
