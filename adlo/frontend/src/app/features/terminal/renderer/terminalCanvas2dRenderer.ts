import type { TerminalCursor, TerminalRgb } from '@shared/ipc/terminal-protocol';
import type { TerminalScreen } from '../model/terminalScreen';
import type { TerminalMetrics, TerminalRenderTheme } from './terminalFont';
import { cellFontString, normalizeGlyphScaleX, resolveCellStyle, rgbCss } from './terminalFont';
import type { TerminalSelection } from '../model/terminalSelection';
import { selectionRowRange } from '../model/terminalSelection';
import type { TerminalImageResource } from '../model/terminalImageCache';
import {
  computeImagePlacementRect,
  placementsForLayer,
  IMAGE_LAYER_BELOW_BACKGROUND,
  IMAGE_LAYER_BELOW_TEXT,
  IMAGE_LAYER_ABOVE_TEXT,
} from './terminalImageGeometry';
import {
  buildBackgroundRuns,
  buildTextRuns,
  resolveRenderRowCells,
  shiftRangesForPreedit,
  type TerminalPreedit,
  type TerminalRenderer,
  type TerminalSearchHighlight,
} from './terminalRendererTypes';
import { geometricGlyphRects, isGeometricGlyphText } from './terminalGlyphGeometry';
import { resolveCursorGeometry } from './terminalCursorGeometry';

export class TerminalCanvas2dRenderer implements TerminalRenderer {
  readonly kind = 'canvas2d' as const;
  readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;
  private readonly imageCanvases = new Map<
    number,
    { generation: number; canvas: HTMLCanvasElement }
  >();
  private width = 0;
  private height = 0;
  private dpr = 1;

  constructor(host: HTMLElement) {
    const canvas = document.createElement('canvas');
    canvas.className = 'adl-terminal-surface';
    canvas.setAttribute('data-renderer', 'canvas2d');
    canvas.style.position = 'absolute';
    canvas.style.inset = '0';
    canvas.style.width = '100%';
    canvas.style.height = '100%';
    canvas.style.display = 'block';
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      throw new Error('Canvas2D context unavailable');
    }
    this.canvas = canvas;
    this.ctx = ctx;
    host.appendChild(canvas);
  }

  resize(width: number, height: number, dpr: number): void {
    const safeWidth = Math.max(1, width);
    const safeHeight = Math.max(1, height);
    const safeDpr = Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
    const backingWidth = Math.max(1, Math.round(safeWidth * safeDpr));
    const backingHeight = Math.max(1, Math.round(safeHeight * safeDpr));
    const cssWidth = backingWidth / safeDpr;
    const cssHeight = backingHeight / safeDpr;
    if (this.width === cssWidth && this.height === cssHeight && this.dpr === safeDpr) {
      return;
    }
    this.width = cssWidth;
    this.height = cssHeight;
    this.dpr = safeDpr;
    this.canvas.width = backingWidth;
    this.canvas.height = backingHeight;
    this.canvas.style.width = `${cssWidth}px`;
    this.canvas.style.height = `${cssHeight}px`;
  }

  render(
    screen: TerminalScreen,
    metrics: TerminalMetrics,
    theme: TerminalRenderTheme,
    selection?: TerminalSelection | null,
    search?: TerminalSearchHighlight | null,
    images?: ReadonlyMap<number, TerminalImageResource>,
    cursorOverride?: TerminalCursor,
    preedit?: TerminalPreedit | null,
  ): void {
    const { ctx } = this;
    this.syncImageCanvases(images);
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
    ctx.clearRect(0, 0, this.width, this.height);
    ctx.fillStyle = theme.background;
    ctx.fillRect(0, 0, this.width, this.height);
    ctx.textBaseline = 'alphabetic';

    const { cellWidth, cellHeight, baseline } = metrics;
    const glyphScaleX = normalizeGlyphScaleX(metrics.glyphScaleX);

    // Below-background images draw beneath cell background colors.
    this.drawImageLayer(ctx, screen, metrics, images, IMAGE_LAYER_BELOW_BACKGROUND);

    // Cell backgrounds and selection/search overlays.
    for (let y = 0; y < screen.rows; y += 1) {
      const row = screen.rowsData[y];
      if (!row) {
        continue;
      }
      const cells = resolveRenderRowCells(row, screen.colors, preedit);
      const top = y * cellHeight;
      // 背景行直接从原始 cells 构建：预编辑右移只作用于文本，不移动 TUI 背景/边框。
      for (const bgRun of buildBackgroundRuns(row.cells)) {
        if (bgRun.bgCss === rgbCss(screen.colors.background)) {
          continue;
        }
        ctx.fillStyle = bgRun.bgCss;
        ctx.fillRect(bgRun.x * cellWidth, top, bgRun.columns * cellWidth, cellHeight);
      }
      for (const localRange of shiftRangesForPreedit(
        row,
        selectionRowRange(selection ?? null, y, screen.cols),
        preedit,
      )) {
        ctx.fillStyle = theme.selection;
        ctx.fillRect(
          localRange.start * cellWidth,
          top,
          (localRange.end - localRange.start + 1) * cellWidth,
          cellHeight,
        );
      }
      if (search) {
        ctx.fillStyle = 'rgba(255, 213, 79, 0.32)';
        for (const match of search.matches) {
          for (const range of shiftRangesForPreedit(
            row,
            selectionRowRange(match, y, screen.cols),
            preedit,
          )) {
            ctx.fillRect(
              range.start * cellWidth,
              top,
              (range.end - range.start + 1) * cellWidth,
              cellHeight,
            );
          }
        }
        if (search.current) {
          ctx.fillStyle = 'rgba(255, 152, 0, 0.55)';
          for (const range of shiftRangesForPreedit(
            row,
            selectionRowRange(search.current, y, screen.cols),
            preedit,
          )) {
            ctx.fillRect(
              range.start * cellWidth,
              top,
              (range.end - range.start + 1) * cellWidth,
              cellHeight,
            );
          }
        }
      }
      ctx.fillStyle = theme.selection;
      for (const range of shiftRangesForPreedit(row, row.selection, preedit)) {
        ctx.fillRect(
          range.start * cellWidth,
          top,
          (range.end - range.start + 1) * cellWidth,
          cellHeight,
        );
      }
      for (let x = 0; x < cells.length; x += 1) {
        const cell = cells[x];
        if (cell.selected && !isGeometricGlyphText(cell.text)) {
          ctx.fillStyle = theme.selection;
          ctx.fillRect(x * cellWidth, top, cellWidth, cellHeight);
        }
      }
    }

    this.drawImageLayer(ctx, screen, metrics, images, IMAGE_LAYER_BELOW_TEXT);

    // Text and decorations.
    for (let y = 0; y < screen.rows; y += 1) {
      const row = screen.rowsData[y];
      if (!row) {
        continue;
      }
      const cells = resolveRenderRowCells(row, screen.colors, preedit);
      const top = y * cellHeight;
      const runs = buildTextRuns(cells, metrics);
      for (const run of runs) {
        const style = run.style;
        if (style.invisible) {
          continue;
        }
        const startDeviceX = Math.round(run.x * cellWidth * this.dpr);
        const topDeviceY = Math.round(top * this.dpr);
        const baselineDeviceY = Math.round((top + baseline) * this.dpr);
        const deviceWidth = Math.round(cellWidth * this.dpr);
        const deviceHeight = Math.round(cellHeight * this.dpr);
        const blockRects = geometricGlyphRects(
          run.text,
          startDeviceX,
          topDeviceY,
          deviceWidth,
          deviceHeight,
        );
        let textWidth = run.columns * cellWidth;
        if (blockRects) {
          ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
          ctx.fillStyle = rgbCss(style.fg);
          const baseAlpha = style.faint ? 0.55 : 1;
          for (const blockRect of blockRects) {
            ctx.globalAlpha = baseAlpha * blockRect.alpha;
            ctx.fillRect(
              blockRect.x / this.dpr,
              blockRect.y / this.dpr,
              blockRect.w / this.dpr,
              blockRect.h / this.dpr,
            );
          }
          ctx.globalAlpha = 1;
        } else {
          // 字形按 cell grid 水平缩放并落到整数物理像素起点，对齐 run 内/run 间字形位置；
          // 选区样式切分 run 的坐标一致性由 terminalRenderer.test 用例覆盖。
          ctx.setTransform(this.dpr * glyphScaleX, 0, 0, this.dpr, 0, 0);
          ctx.font = cellFontString(metrics, style);
          ctx.globalAlpha = style.faint ? 0.55 : 1;
          ctx.fillStyle = rgbCss(style.fg);
          ctx.fillText(
            run.text,
            startDeviceX / (this.dpr * glyphScaleX),
            baselineDeviceY / this.dpr,
          );
          textWidth = Math.max(
            run.columns * cellWidth,
            ctx.measureText(run.text).width * glyphScaleX,
          );
          ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
        }
        const startX = startDeviceX / this.dpr;
        if (style.underline) {
          ctx.fillStyle = rgbCss(style.underlineColor ?? style.fg);
          ctx.fillRect(startX, top + baseline + 1, textWidth, Math.max(1, metrics.fontSize / 12));
        }
        if (style.strikethrough) {
          ctx.fillStyle = rgbCss(style.fg);
          ctx.fillRect(startX, top + baseline - Math.max(2, metrics.fontSize * 0.3), textWidth, 1);
        }
        if (style.overline) {
          ctx.fillStyle = rgbCss(style.fg);
          ctx.fillRect(startX, top + 1, textWidth, 1);
        }
        ctx.globalAlpha = 1;
      }
    }

    this.drawImageLayer(ctx, screen, metrics, images, IMAGE_LAYER_ABOVE_TEXT);
    this.drawCursor(screen, metrics, theme, cursorOverride ?? screen.cursor);
  }

  private syncImageCanvases(images?: ReadonlyMap<number, TerminalImageResource>): void {
    for (const [imageId, entry] of this.imageCanvases) {
      const resource = images?.get(imageId);
      if (!resource || resource.generation !== entry.generation) {
        this.imageCanvases.delete(imageId);
      }
    }
  }

  private imageCanvasFor(resource: TerminalImageResource): HTMLCanvasElement | null {
    const existing = this.imageCanvases.get(resource.imageId);
    if (existing && existing.generation === resource.generation) {
      return existing.canvas;
    }
    const canvas = document.createElement('canvas');
    canvas.width = resource.width;
    canvas.height = resource.height;
    const bitmapCtx = canvas.getContext('2d');
    if (!bitmapCtx) {
      return null;
    }
    const imageData = bitmapCtx.createImageData(resource.width, resource.height);
    imageData.data.set(resource.rgba);
    bitmapCtx.putImageData(imageData, 0, 0);
    this.imageCanvases.set(resource.imageId, { generation: resource.generation, canvas });
    return canvas;
  }

  private drawImageLayer(
    ctx: CanvasRenderingContext2D,
    screen: TerminalScreen,
    metrics: TerminalMetrics,
    images: ReadonlyMap<number, TerminalImageResource> | undefined,
    layer: number,
  ): void {
    if (!images || images.size === 0 || screen.images.length === 0) {
      return;
    }
    for (const placement of placementsForLayer(screen.images, layer)) {
      const resource = images.get(placement.imageId);
      if (!resource || resource.generation !== placement.imageGeneration) {
        continue;
      }
      const canvas = this.imageCanvasFor(resource);
      if (!canvas) {
        continue;
      }
      const sourceX = Math.max(0, Math.min(resource.width - 1, placement.sourceX));
      const sourceY = Math.max(0, Math.min(resource.height - 1, placement.sourceY));
      const sourceW = Math.max(
        1,
        Math.min(resource.width - sourceX, placement.sourceWidth || resource.width),
      );
      const sourceH = Math.max(
        1,
        Math.min(resource.height - sourceY, placement.sourceHeight || resource.height),
      );
      const dest = computeImagePlacementRect(placement, metrics);
      if (dest.width <= 0 || dest.height <= 0) {
        continue;
      }
      ctx.drawImage(
        canvas,
        sourceX,
        sourceY,
        sourceW,
        sourceH,
        dest.x,
        dest.y,
        dest.width,
        dest.height,
      );
    }
  }

  private drawCursor(
    screen: TerminalScreen,
    metrics: TerminalMetrics,
    theme: TerminalRenderTheme,
    cursor: TerminalCursor,
  ): void {
    if (!cursor.visible) {
      return;
    }
    const geometry = resolveCursorGeometry(screen, metrics, cursor);
    if (!geometry) {
      return;
    }
    const { x, y } = geometry;
    if (x < 0 || y < 0 || x >= this.width || y >= this.height) {
      return;
    }
    const ctx = this.ctx;
    const cursorColor: TerminalRgb = screen.colors.cursorHasValue
      ? screen.colors.cursor
      : parseCssColor(theme.cursor);
    const width = geometry.width;
    const height = geometry.height;
    // 对齐整数物理像素，避免光标边缘出现半透明抗锯齿。
    const deviceX = Math.round(x * this.dpr) / this.dpr;
    const deviceY = Math.round(y * this.dpr) / this.dpr;
    const deviceWidth = Math.max(1, Math.round(width * this.dpr)) / this.dpr;
    const deviceHeight = Math.max(1, Math.round(height * this.dpr)) / this.dpr;
    ctx.fillStyle = rgbCss(cursorColor);
    if (cursor.style === 'bar') {
      ctx.fillRect(deviceX, deviceY, Math.max(1 / this.dpr, this.dpr), deviceHeight);
    } else if (cursor.style === 'underline') {
      const thickness = Math.max(1 / this.dpr, this.dpr);
      ctx.fillRect(deviceX, deviceY + deviceHeight - thickness, deviceWidth, thickness);
    } else if (cursor.style === 'block-hollow') {
      const lw = Math.max(1 / this.dpr, this.dpr);
      ctx.fillRect(deviceX, deviceY, deviceWidth, lw);
      ctx.fillRect(deviceX, deviceY + deviceHeight - lw, deviceWidth, lw);
      ctx.fillRect(deviceX, deviceY, lw, deviceHeight);
      ctx.fillRect(deviceX + deviceWidth - lw, deviceY, lw, deviceHeight);
    } else {
      ctx.fillRect(deviceX, deviceY, deviceWidth, deviceHeight);
      this.drawInvertedCursorGlyph(metrics, geometry, deviceX, deviceY);
    }
  }

  /**
   * 实心 block 光标覆盖文字后，用该格解析背景色重绘字形（反色效果）。
   * 宽字符按覆盖的首格字形重绘，字形本身占两格宽，正好落在 2 格光标块内。
   */
  private drawInvertedCursorGlyph(
    metrics: TerminalMetrics,
    geometry: ReturnType<typeof resolveCursorGeometry>,
    deviceX: number,
    deviceY: number,
  ): void {
    if (!geometry?.headCell) {
      return;
    }
    const cell = geometry.headCell;
    if (cell.text === '') {
      return;
    }
    const style = resolveCellStyle(cell);
    if (style.invisible) {
      return;
    }
    const ctx = this.ctx;
    const glyphScaleX = normalizeGlyphScaleX(metrics.glyphScaleX);
    const startDeviceX = Math.round(deviceX * this.dpr);
    const baselineDeviceY = Math.round((deviceY + metrics.baseline) * this.dpr);
    ctx.setTransform(this.dpr * glyphScaleX, 0, 0, this.dpr, 0, 0);
    ctx.font = cellFontString(metrics, style);
    ctx.fillStyle = rgbCss(style.bg);
    ctx.globalAlpha = style.faint ? 0.55 : 1;
    ctx.fillText(cell.text, startDeviceX / (this.dpr * glyphScaleX), baselineDeviceY / this.dpr);
    ctx.globalAlpha = 1;
    ctx.setTransform(this.dpr, 0, 0, this.dpr, 0, 0);
  }

  dispose(): void {
    this.imageCanvases.clear();
    this.canvas.remove();
  }
}

export function parseCssColor(value: string): TerminalRgb {
  const match = parseCssColorWithAlpha(value);
  return match?.rgb ?? { r: 212, g: 212, b: 212 };
}

interface ParsedCssColor {
  rgb: TerminalRgb;
  alpha: number;
}

/** 解析 hex / rgb() / rgba() 主题变量；供两条渲染路径共享同一选区透明度。 */
export function parseCssColorWithAlpha(value: string): ParsedCssColor | null {
  const text = value.trim();
  if (/^#[0-9a-f]{6}$/i.test(text)) {
    return {
      rgb: {
        r: Number.parseInt(text.slice(1, 3), 16),
        g: Number.parseInt(text.slice(3, 5), 16),
        b: Number.parseInt(text.slice(5, 7), 16),
      },
      alpha: 1,
    };
  }
  if (/^#[0-9a-f]{3}$/i.test(text)) {
    return {
      rgb: {
        r: Number.parseInt(text[1] + text[1], 16),
        g: Number.parseInt(text[2] + text[2], 16),
        b: Number.parseInt(text[3] + text[3], 16),
      },
      alpha: 1,
    };
  }
  const fn = /^rgba?\(([^)]+)\)$/i.exec(text);
  if (fn) {
    const parts = fn[1].split(',').map((part) => Number.parseFloat(part.trim()));
    if (parts.length >= 3 && parts.slice(0, 3).every((v) => Number.isFinite(v))) {
      return {
        rgb: {
          r: Math.max(0, Math.min(255, Math.round(parts[0]))),
          g: Math.max(0, Math.min(255, Math.round(parts[1]))),
          b: Math.max(0, Math.min(255, Math.round(parts[2]))),
        },
        alpha:
          parts.length >= 4 && Number.isFinite(parts[3]) ? Math.max(0, Math.min(1, parts[3])) : 1,
      };
    }
  }
  return null;
}
