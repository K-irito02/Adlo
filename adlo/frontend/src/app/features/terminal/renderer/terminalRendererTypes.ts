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

const COLOR_EMOJI_RANGES =
  /[\u{00A9}\u{00AE}\u{203C}\u{2049}\u{2122}\u{2139}\u{2190}-\u{21FF}\u{2300}-\u{23FF}\u{25FB}-\u{25FE}\u{2600}-\u{27BF}\u{2B00}-\u{2BFF}\u{3030}\u{303D}\u{3297}\u{3299}\u{1F000}-\u{1FAFF}]/u;

/** Whether text may rasterize as a color emoji glyph (needs color sampling/rgb drawing). */
export function hasColorEmojiCandidate(text: string): boolean {
  return text.includes('\uFE0F') || COLOR_EMOJI_RANGES.test(text);
}

interface TerminalTextRun {
  x: number;
  columns: number;
  text: string;
  style: ResolvedCellStyle;
  emojiCandidate: boolean;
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
 * - 可能渲染为彩色 emoji 的 cell 不与相邻 cell 合并（单独成 run），供 WebGL2 按彩色纹理批次绘制。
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
    const emojiCandidate = hasColorEmojiCandidate(cell.text);
    if (isGeometricGlyphText(cell.text)) {
      // 块元素/受支持框线按单元格几何绘制（见 terminalGlyphGeometry），不与相邻文本合并且不走字形图集；
      // 其余框线字符返回 null 并回退普通字形 run。
      current = null;
      runs.push({ x, columns: 1, text: cell.text, style, emojiCandidate: false });
      continue;
    }
    if (
      current &&
      mergeForLigatures &&
      current.columns < columnLimit &&
      !current.emojiCandidate &&
      !emojiCandidate &&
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
        emojiCandidate,
      };
      runs.push(current);
    }
  }
  return runs;
}

interface PreeditColumnShift {
  /** 预编辑覆盖层在原始行占用的起始列。 */
  col: number;
  /** 原始列 → 移位后目标列；`-1` 表示该列被固定几何字形阻挡/行尾溢出而丢弃，或本身是固定几何字形。 */
  targets: Int32Array;
}

/**
 * 计算 IME 预编辑行内文本/字形层的列映射：几何字形（Block Elements / 支持框线）
 * 留在原列；普通文本单元格从 `preedit.col` 起右移 `preedit.columns` 列，行尾溢出与
 * 撞到目标列原始几何字形时丢弃。文本层与选区/搜索叠加层共用该映射。
 */
function resolvePreeditColumnShift(
  row: TerminalRow,
  preedit?: TerminalPreedit | null,
): PreeditColumnShift | null {
  if (!preedit || preedit.row !== row.y || preedit.columns <= 0) {
    return null;
  }
  const cells = row.cells;
  const cols = cells.length;
  if (cols <= 0) {
    return null;
  }
  const col = Math.max(0, Math.min(cols, Math.trunc(preedit.col)));
  const columns = Math.max(0, Math.min(cols - col, Math.trunc(preedit.columns)));
  if (columns === 0) {
    return null;
  }
  const targets = new Int32Array(cols);
  targets.fill(-1);
  for (let x = 0; x < col; x += 1) {
    if (!isGeometricGlyphText(cells[x].text)) {
      targets[x] = x;
    }
  }
  for (let x = col; x < cols; x += 1) {
    if (isGeometricGlyphText(cells[x].text)) {
      continue;
    }
    const target = x + columns;
    if (target >= cols) {
      break;
    }
    if (isGeometricGlyphText(cells[target].text)) {
      continue;
    }
    targets[x] = target;
  }
  return { col, targets };
}

/**
 * 渲染层 IME 预编辑文本变换（只作用于文本/字形层）：
 * - 在 `preedit.col` 起插入 `preedit.columns` 个空白文本格，把其后的普通文本单元格整体右移；
 * - 行尾溢出与目标列为几何字形（Block Elements / 支持框线的边框/控件）的文本被裁掉；
 * - 背景与几何字形留在原位，避免 TUI 输入框右边界/背景被推出行尾形成额外元素；
 * - 选区/搜索叠加层使用同一列映射随文本移动（见 `shiftRangesForPreedit`）。
 * 背景绘制直接读原始 `row.cells`，不要用本函数的返回值。
 */
export function resolveRenderRowCells(
  row: TerminalRow,
  colors: TerminalColors,
  preedit?: TerminalPreedit | null,
): readonly TerminalCell[] {
  const shift = resolvePreeditColumnShift(row, preedit);
  if (!shift) {
    return row.cells;
  }
  const cells = row.cells;
  const blank = (): TerminalCell => ({
    text: '',
    flags: 0,
    fg: colors.foreground,
    bg: colors.background,
    underlineColor: undefined,
    selected: false,
  });
  // 几何字形（边框/块元素控件）固定在原列；其余从 col 起先置空，再按映射写入。
  const shifted: TerminalCell[] = [];
  for (let x = 0; x < cells.length; x += 1) {
    if (x < shift.col || isGeometricGlyphText(cells[x].text)) {
      shifted.push(cells[x]);
    } else {
      shifted.push(blank());
    }
  }
  for (let x = shift.col; x < cells.length; x += 1) {
    const target = shift.targets[x];
    if (target >= 0) {
      shifted[target] = cells[x];
    }
  }
  return shifted;
}

/**
 * 将原始行选区/搜索列范围映射到预编辑后的目标列范围；无预编辑时返回原范围。
 * 含固定几何字形或文本被丢弃时可能拆成多段，返回按列升序的连续段数组。
 */
export function shiftRangesForPreedit(
  row: TerminalRow,
  range: { start: number; end: number } | null | undefined,
  preedit?: TerminalPreedit | null,
): { start: number; end: number }[] {
  if (!range) {
    return [];
  }
  const shift = resolvePreeditColumnShift(row, preedit);
  if (!shift) {
    return [range];
  }
  const cols = row.cells.length;
  const start = Math.max(0, Math.min(cols - 1, Math.trunc(range.start)));
  const end = Math.max(0, Math.min(cols - 1, Math.trunc(range.end)));
  if (start > end) {
    return [];
  }
  const ranges: { start: number; end: number }[] = [];
  let current: { start: number; end: number } | null = null;
  for (let x = start; x <= end; x += 1) {
    const target = shift.targets[x];
    if (target < 0) {
      current = null;
      continue;
    }
    if (current && target === current.end + 1) {
      current.end = target;
    } else {
      current = { start: target, end: target };
      ranges.push(current);
    }
  }
  return ranges;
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
