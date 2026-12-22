import type { TerminalCell, TerminalCursor } from '@shared/ipc/terminal-protocol';
import type { TerminalScreen } from '../model/terminalScreen';
import type { ResolvedCellStyle, TerminalMetrics, TerminalRenderTheme } from './terminalFont';
import { resolveCellStyle, sameRgb } from './terminalFont';
import type { TerminalSelection } from '../model/terminalSelection';
import type { TerminalImageResource } from '../model/terminalImageCache';

export interface TerminalSearchHighlight {
  matches: TerminalSelection[];
  current: TerminalSelection | null;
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
  ): void;
  dispose(): void;
}

interface TerminalTextRun {
  x: number;
  columns: number;
  text: string;
  cell: TerminalCell;
  style: ResolvedCellStyle;
}

interface TerminalBackgroundRun {
  x: number;
  columns: number;
  bg: string;
}

/**
 * 按行聚合可绘制文本片段：
 * - 相邻且视觉样式相同的 cell 合并为 run；启用连字时整段交给浏览器 shaping，
 *   关闭时每个非空 cell 单独绘制，避免连字替换。
 * - 空文本 cell（宽字符尾格/空白）保留占位但不进入文本 run，避免破坏列对齐。
 */
export function buildTextRuns(
  cells: readonly TerminalCell[],
  metrics: TerminalMetrics,
  mergeForLigatures = metrics.ligatures,
): TerminalTextRun[] {
  const runs: TerminalTextRun[] = [];
  let current: TerminalTextRun | null = null;
  for (let x = 0; x < cells.length; x += 1) {
    const cell = cells[x];
    if (cell.text === '') {
      // 空白格 / 宽字符尾格不进入文本 run，避免把尾部空白算进字宽造成纹理拉伸。
      current = null;
      continue;
    }
    const style = resolveCellStyle(cell);
    const canMerge =
      mergeForLigatures &&
      current !== null &&
      sameRgb(current.style.fg, style.fg) &&
      sameRgb(current.style.bg, style.bg) &&
      current.style.bold === style.bold &&
      current.style.italic === style.italic &&
      current.style.underline === style.underline &&
      current.style.strikethrough === style.strikethrough &&
      current.style.invisible === style.invisible &&
      current.x + current.columns === x;
    if (canMerge && current) {
      current.text += cell.text;
      current.columns += 1;
    } else {
      current = {
        x,
        columns: 1,
        text: cell.text,
        cell,
        style,
      };
      runs.push(current);
    }
  }
  return runs;
}

export function buildBackgroundRuns(cells: readonly TerminalCell[]): TerminalBackgroundRun[] {
  const runs: TerminalBackgroundRun[] = [];
  let current: TerminalBackgroundRun | null = null;
  for (let x = 0; x < cells.length; x += 1) {
    const col = `rgb(${cells[x].bg.r}, ${cells[x].bg.g}, ${cells[x].bg.b})`;
    if (current && current.bg === col && current.x + current.columns === x) {
      current.columns += 1;
    } else {
      current = { x, columns: 1, bg: col };
      runs.push(current);
    }
  }
  return runs;
}
