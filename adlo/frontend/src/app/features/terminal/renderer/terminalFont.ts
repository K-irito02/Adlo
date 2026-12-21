import type { TerminalCell, TerminalRgb } from '@shared/ipc/terminal-protocol';
import {
  CELL_FLAG_BOLD,
  CELL_FLAG_FAINT,
  CELL_FLAG_INVISIBLE,
  CELL_FLAG_INVERSE,
  CELL_FLAG_ITALIC,
  CELL_FLAG_STRIKETHROUGH,
  CELL_FLAG_OVERLINE,
  CELL_UNDERLINE_MASK,
  CELL_UNDERLINE_SHIFT,
} from '@shared/ipc/terminal-protocol';

export interface TerminalFontConfig {
  fontFamily: string;
  fontSize: number;
  ligatures: boolean;
}

export interface TerminalMetrics {
  cellWidth: number;
  cellHeight: number;
  baseline: number;
  fontFamily: string;
  fontSize: number;
  dpr: number;
  ligatures: boolean;
}

export interface TerminalRenderTheme {
  background: string;
  foreground: string;
  cursor: string;
  selection: string;
}

const DEFAULT_TERMINAL_FONT: TerminalFontConfig = {
  fontFamily: '"JetBrains Mono", "Fira Code", "Cascadia Code", Consolas, monospace',
  fontSize: 13,
  ligatures: true,
};

const DEFAULT_TERMINAL_THEME: TerminalRenderTheme = {
  background: '#0c0c0c',
  foreground: '#d4d4d4',
  cursor: '#d4d4d4',
  selection: '#264f78',
};

let measureCanvas: HTMLCanvasElement | null = null;

function getMeasureContext(): CanvasRenderingContext2D | null {
  if (typeof document === 'undefined') {
    return null;
  }
  if (!measureCanvas) {
    measureCanvas = document.createElement('canvas');
  }
  try {
    return measureCanvas.getContext('2d');
  } catch {
    return null;
  }
}

/** 按当前字体度量单元格；无 canvas 2D 时回退稳定估算值（测试环境同样可用）。 */
export function measureTerminalMetrics(config: TerminalFontConfig, dpr = 1): TerminalMetrics {
  const effectiveDpr = Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
  const ctx = getMeasureContext();
  let cellWidth = config.fontSize * 0.6;
  let cellHeight = Math.max(config.fontSize, Math.round(config.fontSize * 1.25));
  let baseline = Math.round(config.fontSize * 1.05);
  if (ctx) {
    try {
      ctx.font = `${config.fontSize}px ${config.fontFamily}`;
      const sample = ctx.measureText('M');
      const measured = sample.width;
      if (Number.isFinite(measured) && measured > 0) {
        cellWidth = measured;
      }
      const metrics = sample as TextMetrics & {
        fontBoundingBoxAscent?: number;
        fontBoundingBoxDescent?: number;
      };
      if (
        typeof metrics.fontBoundingBoxAscent === 'number' &&
        typeof metrics.fontBoundingBoxDescent === 'number' &&
        metrics.fontBoundingBoxAscent + metrics.fontBoundingBoxDescent > 0
      ) {
        cellHeight = Math.ceil(metrics.fontBoundingBoxAscent + metrics.fontBoundingBoxDescent);
        baseline = Math.ceil(metrics.fontBoundingBoxAscent);
      }
    } catch {
      // 测试/受限环境退回到估算度量
    }
  }
  // 网格单元宽度使用字体实测 advance（CSS px 浮点），不向上取整到整像素：
  // 例如 advance 7.62px 若取整成 8px，文本 run 仍按 7.62px 步进、光标/选区按 8px
  // 列步进，长行会逐渐错位、提示符末尾与光标之间出现额外空隙。
  cellWidth = Math.max(1, cellWidth);
  cellHeight = Math.max(1, Math.ceil(cellHeight));
  baseline = Math.min(cellHeight, Math.max(1, baseline));
  return {
    cellWidth,
    cellHeight,
    baseline,
    fontFamily: config.fontFamily,
    fontSize: config.fontSize,
    dpr: effectiveDpr,
    ligatures: config.ligatures,
  };
}

export function rgbCss(color: TerminalRgb): string {
  return `rgb(${color.r}, ${color.g}, ${color.b})`;
}

export function sameRgb(a: TerminalRgb, b: TerminalRgb): boolean {
  return a.r === b.r && a.g === b.g && a.b === b.b;
}

export interface ResolvedCellStyle {
  fg: TerminalRgb;
  bg: TerminalRgb;
  bold: boolean;
  italic: boolean;
  faint: boolean;
  invisible: boolean;
  inverse: boolean;
  strikethrough: boolean;
  overline: boolean;
  underline: boolean;
  underlineColor?: TerminalRgb;
}

export function resolveCellStyle(cell: TerminalCell): ResolvedCellStyle {
  const inverse = (cell.flags & CELL_FLAG_INVERSE) !== 0;
  const underline = ((cell.flags >> CELL_UNDERLINE_SHIFT) & CELL_UNDERLINE_MASK) !== 0;
  return {
    fg: inverse ? cell.bg : cell.fg,
    bg: inverse ? cell.fg : cell.bg,
    bold: (cell.flags & CELL_FLAG_BOLD) !== 0,
    italic: (cell.flags & CELL_FLAG_ITALIC) !== 0,
    faint: (cell.flags & CELL_FLAG_FAINT) !== 0,
    invisible: (cell.flags & CELL_FLAG_INVISIBLE) !== 0,
    inverse,
    strikethrough: (cell.flags & CELL_FLAG_STRIKETHROUGH) !== 0,
    overline: (cell.flags & CELL_FLAG_OVERLINE) !== 0,
    underline,
    underlineColor: cell.underlineColor,
  };
}

export function cellFontString(
  metrics: TerminalMetrics,
  style: Pick<ResolvedCellStyle, 'bold' | 'italic'>,
  scale = 1,
): string {
  return `${style.italic ? 'italic ' : ''}${style.bold ? '700 ' : '400 '}${metrics.fontSize * scale}px ${metrics.fontFamily}`;
}

/** 读取设计系统 CSS 变量生成终端主题；缺失时回退默认值。 */
export function readTerminalRenderTheme(): TerminalRenderTheme {
  if (typeof document === 'undefined') {
    return { ...DEFAULT_TERMINAL_THEME };
  }
  const style = getComputedStyle(document.documentElement);
  const read = (name: string, fallback: string): string =>
    style.getPropertyValue(name).trim() || fallback;
  return {
    background: read('--bg-terminal', DEFAULT_TERMINAL_THEME.background),
    foreground: read('--text-primary', DEFAULT_TERMINAL_THEME.foreground),
    cursor: read('--text-primary', DEFAULT_TERMINAL_THEME.cursor),
    selection: read('--selection', DEFAULT_TERMINAL_THEME.selection),
  };
}

/** 依赖字体度量把宿主尺寸换算成终端网格（cols/rows）。 */
export function proposeTerminalGrid(
  width: number,
  height: number,
  config: TerminalFontConfig,
  dpr = 1,
): { cols: number; rows: number } {
  const metrics = measureTerminalMetrics(config, dpr);
  return {
    cols: Math.max(1, Math.floor(width / metrics.cellWidth)),
    rows: Math.max(1, Math.floor(height / metrics.cellHeight)),
  };
}

export function readTerminalFontFamilyFromCss(): string {
  if (typeof document === 'undefined') {
    return DEFAULT_TERMINAL_FONT.fontFamily;
  }
  return (
    getComputedStyle(document.documentElement).getPropertyValue('--font-mono').trim() ||
    DEFAULT_TERMINAL_FONT.fontFamily
  );
}
