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
  /** 网格单元格宽度（CSS px）：已吸附到整数物理像素，保证网格/背景/光标对齐设备像素。 */
  cellWidth: number;
  cellHeight: number;
  baseline: number;
  fontFamily: string;
  fontSize: number;
  dpr: number;
  ligatures: boolean;
  /** 字形水平缩放：把字体自然 advance 拉伸到整数物理像素网格宽度（避免分数像素发虚与块字符缝隙）。 */
  glyphScaleX: number;
}

export interface TerminalRenderTheme {
  background: string;
  foreground: string;
  cursor: string;
  selection: string;
}

const DEFAULT_TERMINAL_FONT_FAMILY =
  '"JetBrains Mono", "Fira Code", "Cascadia Code", Consolas, monospace';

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
  let naturalCellWidth = config.fontSize * 0.6;
  let cellHeight = Math.max(config.fontSize, Math.round(config.fontSize * 1.25));
  let baseline = Math.round(config.fontSize * 1.05);
  if (ctx) {
    try {
      ctx.font = `${config.fontSize}px ${config.fontFamily}`;
      const sample = ctx.measureText('M');
      const measured = sample.width;
      if (Number.isFinite(measured) && measured > 0) {
        naturalCellWidth = measured;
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
  // 网格按整数物理像素对齐（对标 Windows Terminal / Ghostty）：
  // 自然 advance 例如 15px Cascadia Code = 8.7890625px；若直接用浮点列宽，
  // 块字符/相邻字形落在分数设备像素上，会出现 1px 暗缝与抗锯齿发虚。
  const deviceCellWidth = Math.max(1, Math.round(naturalCellWidth * effectiveDpr));
  const cellWidth = deviceCellWidth / effectiveDpr;
  const glyphScaleX =
    naturalCellWidth > 0 ? deviceCellWidth / (naturalCellWidth * effectiveDpr) : 1;
  cellHeight = Math.max(1, Math.ceil(cellHeight * effectiveDpr)) / effectiveDpr;
  baseline = Math.min(
    cellHeight,
    Math.max(1 / effectiveDpr, Math.round(baseline * effectiveDpr) / effectiveDpr),
  );
  return {
    cellWidth,
    cellHeight,
    baseline,
    fontFamily: config.fontFamily,
    fontSize: config.fontSize,
    dpr: effectiveDpr,
    ligatures: config.ligatures,
    glyphScaleX: normalizeGlyphScaleX(glyphScaleX),
  };
}

export function rgbCss(color: TerminalRgb): string {
  return `rgb(${color.r}, ${color.g}, ${color.b})`;
}

export function sameRgb(a: TerminalRgb, b: TerminalRgb): boolean {
  return a.r === b.r && a.g === b.g && a.b === b.b;
}

/** 归一化字形水平缩放：缺失或非法值回退 1。 */
export function normalizeGlyphScaleX(value: number | undefined): number {
  return typeof value === 'number' && Number.isFinite(value) && value > 0 ? value : 1;
}

export interface ResolvedCellStyle {
  fg: TerminalRgb;
  bg: TerminalRgb;
  bold: boolean;
  italic: boolean;
  faint: boolean;
  invisible: boolean;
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
    selection: read('--editor-selection', DEFAULT_TERMINAL_THEME.selection),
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
    return DEFAULT_TERMINAL_FONT_FAMILY;
  }
  return (
    getComputedStyle(document.documentElement).getPropertyValue('--font-mono').trim() ||
    DEFAULT_TERMINAL_FONT_FAMILY
  );
}
