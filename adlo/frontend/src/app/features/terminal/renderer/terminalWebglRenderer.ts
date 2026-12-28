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
  hasColorEmojiCandidate,
  resolveRenderRowCells,
  shiftRangesForPreedit,
  type TerminalPreedit,
  type TerminalRenderer,
  type TerminalSearchHighlight,
} from './terminalRendererTypes';
import { geometricGlyphRects, isGeometricGlyphText } from './terminalGlyphGeometry';
import { resolveCursorGeometry } from './terminalCursorGeometry';
import { parseCssColor, parseCssColorWithAlpha } from './terminalCanvas2dRenderer';

const ATLAS_SIZE = 2048;
const TEXTURE_PADDING = 1;

/** 按图集宽度安全上限限制同款式 run 的列数，超长行拆成多个 tile 分块绘制。 */
function maxAtlasRunColumns(metrics: TerminalMetrics): number {
  const deviceCellWidth = Math.max(1, metrics.cellWidth * metrics.dpr);
  return Math.max(1, Math.floor(((ATLAS_SIZE - TEXTURE_PADDING * 2) * 0.9) / deviceCellWidth));
}

interface AtlasTile {
  sx: number;
  sy: number;
  sw: number;
  sh: number;
  cssWidth: number;
  /** Color emoji bitmap tile: draw with rgb texture mode, not alpha-only fg tint. */
  color: boolean;
}

interface PendingAtlasUpload {
  sx: number;
  sy: number;
  canvas: HTMLCanvasElement;
}

interface RunAtlas {
  tiles: Map<string, AtlasTile>;
  cursorX: number;
  cursorY: number;
  rowHeight: number;
  /** 本帧新栅格化的 tile 画布，仅通过 texSubImage2D 局部上传后即释放。 */
  pendingUploads: PendingAtlasUpload[];
  /** 图集溢出重置计数：预打包期间检测到重置即从头重排，避免半帧引用失效坐标。 */
  resetGeneration: number;
}

function createRunAtlas(): RunAtlas {
  return {
    tiles: new Map(),
    cursorX: 0,
    cursorY: 0,
    rowHeight: 0,
    pendingUploads: [],
    resetGeneration: 0,
  };
}

function resetAtlas(atlas: RunAtlas): void {
  atlas.tiles.clear();
  atlas.pendingUploads.length = 0;
  atlas.cursorX = 0;
  atlas.cursorY = 0;
  atlas.rowHeight = 0;
  atlas.resetGeneration += 1;
}

function rasterizeRun(
  atlas: RunAtlas,
  key: string,
  text: string,
  fontSpec: string,
  metrics: TerminalMetrics,
): AtlasTile | null {
  const cached = atlas.tiles.get(key);
  if (cached) {
    return cached;
  }
  const scale = metrics.dpr;
  const glyphScaleX = normalizeGlyphScaleX(metrics.glyphScaleX);
  const canvas = document.createElement('canvas');
  canvas.width = 1;
  canvas.height = 1;
  const measureCtx = canvas.getContext('2d');
  if (!measureCtx) {
    return null;
  }
  measureCtx.font = fontSpec;
  measureCtx.fillStyle = '#fff';
  const measured = measureCtx.measureText(text);
  // fontSpec 已按 dpr 放大；字形按 glyphScaleX 水平缩放到整数物理像素网格。
  const measuredDevice = Math.ceil(measured.width * glyphScaleX);
  const tileWidth = measuredDevice + TEXTURE_PADDING * 2;
  const tileHeight = Math.ceil(metrics.cellHeight * scale) + TEXTURE_PADDING * 2;
  if (tileWidth >= ATLAS_SIZE || tileHeight >= ATLAS_SIZE) {
    return null;
  }
  if (atlas.cursorX + tileWidth > ATLAS_SIZE) {
    atlas.cursorX = 0;
    atlas.cursorY += atlas.rowHeight;
    atlas.rowHeight = 0;
  }
  if (atlas.cursorY + tileHeight > ATLAS_SIZE) {
    resetAtlas(atlas);
  }
  const sx = atlas.cursorX;
  const sy = atlas.cursorY;
  atlas.cursorX += tileWidth;
  atlas.rowHeight = Math.max(atlas.rowHeight, tileHeight);

  canvas.width = tileWidth;
  canvas.height = tileHeight;
  const ctx = canvas.getContext('2d');
  if (!ctx) {
    return null;
  }
  ctx.textBaseline = 'alphabetic';
  // 水平缩放使自然 advance 映射到整数物理像素网格；字形笔尖落在整数设备像素。
  ctx.setTransform(glyphScaleX, 0, 0, 1, 0, 0);
  ctx.font = fontSpec;
  ctx.fillStyle = '#fff';
  // 基线与 tile 起点对齐设备像素（fillText 的 y 取整），避免分数像素重采样发虚。
  ctx.fillText(
    text,
    TEXTURE_PADDING / glyphScaleX,
    TEXTURE_PADDING + Math.round(metrics.baseline * scale),
  );

  let color = false;
  if (hasColorEmojiCandidate(text)) {
    try {
      const pixels = ctx.getImageData(0, 0, tileWidth, tileHeight).data;
      for (let i = 0; i < pixels.length; i += 4) {
        if (pixels[i + 3] > 0) {
          const r = pixels[i];
          const g = pixels[i + 1];
          const b = pixels[i + 2];
          // 单色文本字形用白色填充，已绘制像素 RGB 为近白；任一通道低于阈值或通道差明显，
          // 说明字形自带颜色（含 RGB 相等的黑/灰 emoji），需要走彩色纹理批次。
          if (
            Math.min(r, g, b) < 245 ||
            Math.abs(r - g) > 10 ||
            Math.abs(g - b) > 10 ||
            Math.abs(r - b) > 10
          ) {
            color = true;
            break;
          }
        }
      }
    } catch {
      color = false;
    }
  }
  const tile: AtlasTile = {
    sx,
    sy,
    sw: tileWidth,
    sh: tileHeight,
    cssWidth: (measured.width * glyphScaleX) / scale,
    color,
  };
  atlas.tiles.set(key, tile);
  atlas.pendingUploads.push({ sx, sy, canvas });
  return tile;
}

/**
 * 渲染前先检查可见视口文本 run 与实心 block 光标反色字形所需的 tile，缺失则补齐。
 * 图集溢出重置会清空旧 tile，因此重置后从首行重新预打包一次，直到本轮所需 tile 落在
 * 同一代图集；当所需 tile 能在单张图集内排下时，主循环建 quad 只引用预打包的 tile，
 * 避免建好 quad 后再次重置。若单帧 tile 总量超出单张图集容量，4 次重启后仍会回退主循环栅格化。
 */
function prepareFrameTiles(
  atlas: RunAtlas,
  screen: TerminalScreen,
  metrics: TerminalMetrics,
  cursor: TerminalCursor,
  preedit?: TerminalPreedit | null,
): void {
  for (let attempt = 0; attempt < 4; attempt += 1) {
    const generation = atlas.resetGeneration;
    let restarted = false;
    const maxColumns = maxAtlasRunColumns(metrics);
    for (let y = 0; y < screen.rows && !restarted; y += 1) {
      const row = screen.rowsData[y];
      if (!row) {
        continue;
      }
      const cells = resolveRenderRowCells(row, screen.colors, preedit);
      for (const run of buildTextRuns(cells, metrics, metrics.ligatures, maxColumns)) {
        if (run.style.invisible || isGeometricGlyphText(run.text)) {
          continue;
        }
        const fontSpec = cellFontString(metrics, run.style, metrics.dpr);
        const key = `${fontSpec}\u0000${run.text}`;
        rasterizeRun(atlas, key, run.text, fontSpec, metrics);
        if (atlas.resetGeneration !== generation) {
          restarted = true;
          break;
        }
      }
    }
    if (!restarted && cursor.visible && cursor.style === 'block') {
      const geometry = resolveCursorGeometry(screen, metrics, cursor);
      const cell = geometry?.headCell;
      if (cell && cell.text !== '') {
        const style = resolveCellStyle(cell);
        if (!style.invisible) {
          const fontSpec = cellFontString(metrics, style, metrics.dpr);
          const key = `${fontSpec}\u0000${cell.text}`;
          rasterizeRun(atlas, key, cell.text, fontSpec, metrics);
          if (atlas.resetGeneration !== generation) {
            restarted = true;
          }
        }
      }
    }
    if (!restarted) {
      return;
    }
  }
}

const VERTEX_SHADER = `#version 300 es
in vec2 aPos;
in vec2 aUv;
in vec4 aColor;
uniform vec2 uResolution;
out vec2 vUv;
out vec4 vColor;
void main() {
  vec2 clip = (aPos / uResolution) * 2.0 - 1.0;
  gl_Position = vec4(clip.x, -clip.y, 0.0, 1.0);
  vUv = aUv;
  vColor = aColor;
}
`;

const FRAGMENT_SHADER = `#version 300 es
precision mediump float;
in vec2 vUv;
in vec4 vColor;
uniform sampler2D uAtlas;
uniform int uMode;
out vec4 outColor;
void main() {
  if (uMode == 1) {
    float alpha = texture(uAtlas, vUv).a;
    outColor = vec4(vColor.rgb, vColor.a * alpha);
  } else if (uMode == 2) {
    outColor = texture(uAtlas, vUv) * vColor;
  } else {
    outColor = vColor;
  }
}
`;

const FLOATS_PER_VERTEX = 8;

type VertexSink = number[];

function pushQuad(
  sink: VertexSink,
  x: number,
  y: number,
  w: number,
  h: number,
  uv: [number, number, number, number],
  color: [number, number, number, number],
): void {
  const [u0, v0, u1, v1] = uv;
  const [r, g, b, a] = color;
  const x0 = x;
  const y0 = y;
  const x1 = x + w;
  const y1 = y + h;
  sink.push(
    x0,
    y0,
    u0,
    v0,
    r,
    g,
    b,
    a,
    x1,
    y0,
    u1,
    v0,
    r,
    g,
    b,
    a,
    x0,
    y1,
    u0,
    v1,
    r,
    g,
    b,
    a,
    x0,
    y1,
    u0,
    v1,
    r,
    g,
    b,
    a,
    x1,
    y0,
    u1,
    v0,
    r,
    g,
    b,
    a,
    x1,
    y1,
    u1,
    v1,
    r,
    g,
    b,
    a,
  );
}

function rgba(color: TerminalRgb, alpha = 1): [number, number, number, number] {
  return [color.r / 255, color.g / 255, color.b / 255, alpha];
}

function compileShader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader {
  const shader = gl.createShader(type);
  if (!shader) {
    throw new Error('failed to create shader');
  }
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(shader) ?? 'unknown shader error';
    gl.deleteShader(shader);
    throw new Error(`shader compile failed: ${log}`);
  }
  return shader;
}

function createProgram(gl: WebGL2RenderingContext): WebGLProgram {
  const vs = compileShader(gl, gl.VERTEX_SHADER, VERTEX_SHADER);
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAGMENT_SHADER);
  const program = gl.createProgram();
  if (!program) {
    gl.deleteShader(vs);
    gl.deleteShader(fs);
    throw new Error('failed to create program');
  }
  gl.attachShader(program, vs);
  gl.attachShader(program, fs);
  gl.linkProgram(program);
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    const log = gl.getProgramInfoLog(program) ?? 'unknown link error';
    gl.deleteProgram(program);
    throw new Error(`program link failed: ${log}`);
  }
  return program;
}

export class TerminalWebglRenderer implements TerminalRenderer {
  readonly kind = 'webgl2' as const;
  readonly canvas: HTMLCanvasElement;
  private readonly gl: WebGL2RenderingContext;
  private readonly program: WebGLProgram;
  private readonly vao: WebGLVertexArrayObject;
  private readonly vbo: WebGLBuffer;
  private readonly atlasTexture: WebGLTexture;
  private readonly uResolution: WebGLUniformLocation | null;
  private readonly uAtlas: WebGLUniformLocation | null;
  private readonly uMode: WebGLUniformLocation | null;
  private readonly atlas: RunAtlas;
  private readonly imageTextures = new Map<number, { generation: number; texture: WebGLTexture }>();
  private width = 0;
  private height = 0;
  private dpr = 1;
  private readonly disposeListeners: () => void;

  constructor(host: HTMLElement, onContextLost?: () => void) {
    const canvas = document.createElement('canvas');
    canvas.className = 'adl-terminal-surface';
    canvas.setAttribute('data-renderer', 'webgl2');
    canvas.style.position = 'absolute';
    canvas.style.inset = '0';
    canvas.style.width = '100%';
    canvas.style.height = '100%';
    canvas.style.display = 'block';
    const gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      preserveDrawingBuffer: false,
    });
    if (!gl) {
      throw new Error('WebGL2 context unavailable');
    }
    this.canvas = canvas;
    this.gl = gl;
    this.program = createProgram(gl);
    const vao = gl.createVertexArray();
    const vbo = gl.createBuffer();
    const atlasTexture = gl.createTexture();
    if (!vao || !vbo || !atlasTexture) {
      throw new Error('failed to allocate WebGL resources');
    }
    this.vao = vao;
    this.vbo = vbo;
    this.atlasTexture = atlasTexture;
    this.uResolution = gl.getUniformLocation(this.program, 'uResolution');
    this.uAtlas = gl.getUniformLocation(this.program, 'uAtlas');
    this.uMode = gl.getUniformLocation(this.program, 'uMode');
    this.atlas = createRunAtlas();

    const stride = FLOATS_PER_VERTEX * 4;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    const aPos = gl.getAttribLocation(this.program, 'aPos');
    const aUv = gl.getAttribLocation(this.program, 'aUv');
    const aColor = gl.getAttribLocation(this.program, 'aColor');
    gl.enableVertexAttribArray(aPos);
    gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, stride, 0);
    gl.enableVertexAttribArray(aUv);
    gl.vertexAttribPointer(aUv, 2, gl.FLOAT, false, stride, 2 * 4);
    gl.enableVertexAttribArray(aColor);
    gl.vertexAttribPointer(aColor, 4, gl.FLOAT, false, stride, 4 * 4);
    gl.bindVertexArray(null);

    gl.bindTexture(gl.TEXTURE_2D, atlasTexture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      gl.RGBA,
      ATLAS_SIZE,
      ATLAS_SIZE,
      0,
      gl.RGBA,
      gl.UNSIGNED_BYTE,
      null,
    );
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

    const handleContextLost = (event: Event): void => {
      event.preventDefault();
      onContextLost?.();
    };
    canvas.addEventListener('webglcontextlost', handleContextLost, false);
    this.disposeListeners = () => {
      canvas.removeEventListener('webglcontextlost', handleContextLost, false);
    };
    host.appendChild(canvas);
  }

  resize(width: number, height: number, dpr: number): void {
    const safeWidth = Math.max(1, width);
    const safeHeight = Math.max(1, height);
    const safeDpr = Number.isFinite(dpr) && dpr > 0 ? dpr : 1;
    const backingWidth = Math.max(1, Math.round(safeWidth * safeDpr));
    const backingHeight = Math.max(1, Math.round(safeHeight * safeDpr));
    // 画布 CSS 尺寸与 backing 像素严格保持 1:1 设备像素比例：若 CSS 100% 盒
    // （可能含小数像素）与整数 backing 不匹配，浏览器会对整张 canvas 做双线性
    // 重采样，导致整屏文字发虚。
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
    this.gl.viewport(0, 0, backingWidth, backingHeight);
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
    const gl = this.gl;
    if (gl.isContextLost()) {
      return;
    }
    const activeImages = this.syncImageTextures(gl, screen, images);
    const cursor = cursorOverride ?? screen.cursor;
    prepareFrameTiles(this.atlas, screen, metrics, cursor, preedit);
    const background = parseCssColor(theme.background);
    gl.clearColor(background.r / 255, background.g / 255, background.b / 255, 1);
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(this.program);
    gl.bindVertexArray(this.vao);
    gl.uniform2f(this.uResolution, Math.max(1, this.width), Math.max(1, this.height));
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
    gl.uniform1i(this.uAtlas, 0);

    const solidBefore: VertexSink = [];
    const textured: VertexSink = [];
    const coloredTextured: VertexSink = [];
    const solidDecor: VertexSink = [];
    const solidCursor: VertexSink = [];
    const cursorGlyphTextured: VertexSink = [];
    const cursorColorGlyph: VertexSink = [];
    const { cellWidth, cellHeight, baseline } = metrics;
    const parsedSelection = parseCssColorWithAlpha(theme.selection);
    const selectionColor = parsedSelection?.rgb ?? { r: 38, g: 79, b: 120 };
    const selectionAlpha = parsedSelection?.alpha ?? 1;
    const defaultBg = rgbCss(screen.colors.background);

    for (let y = 0; y < screen.rows; y += 1) {
      const row = screen.rowsData[y];
      if (!row) {
        continue;
      }
      const cells = resolveRenderRowCells(row, screen.colors, preedit);
      const top = y * cellHeight;
      // 背景 run 使用原始 cells：预编辑右移不移动 TUI 背景/边框。
      for (const bgRun of buildBackgroundRuns(row.cells)) {
        if (bgRun.bgCss === defaultBg) {
          continue;
        }
        pushQuad(
          solidBefore,
          bgRun.x * cellWidth,
          top,
          bgRun.columns * cellWidth,
          cellHeight,
          [0, 0, 0, 0],
          rgba(bgRun.bg),
        );
      }
      for (const localRange of shiftRangesForPreedit(
        row,
        selectionRowRange(selection ?? null, y, screen.cols),
        preedit,
      )) {
        pushQuad(
          solidBefore,
          localRange.start * cellWidth,
          top,
          (localRange.end - localRange.start + 1) * cellWidth,
          cellHeight,
          [0, 0, 0, 0],
          rgba(selectionColor, selectionAlpha),
        );
      }
      if (search) {
        for (const match of search.matches) {
          for (const range of shiftRangesForPreedit(
            row,
            selectionRowRange(match, y, screen.cols),
            preedit,
          )) {
            pushQuad(
              solidBefore,
              range.start * cellWidth,
              top,
              (range.end - range.start + 1) * cellWidth,
              cellHeight,
              [0, 0, 0, 0],
              rgba({ r: 255, g: 213, b: 79 }, 0.32),
            );
          }
        }
        if (search.current) {
          for (const range of shiftRangesForPreedit(
            row,
            selectionRowRange(search.current, y, screen.cols),
            preedit,
          )) {
            pushQuad(
              solidBefore,
              range.start * cellWidth,
              top,
              (range.end - range.start + 1) * cellWidth,
              cellHeight,
              [0, 0, 0, 0],
              rgba({ r: 255, g: 152, b: 0 }, 0.55),
            );
          }
        }
      }
      for (const range of shiftRangesForPreedit(row, row.selection, preedit)) {
        pushQuad(
          solidBefore,
          range.start * cellWidth,
          top,
          (range.end - range.start + 1) * cellWidth,
          cellHeight,
          [0, 0, 0, 0],
          rgba(selectionColor, selectionAlpha),
        );
      }
      for (let x = 0; x < cells.length; x += 1) {
        const cell = cells[x];
        if (cell.selected && !isGeometricGlyphText(cell.text)) {
          pushQuad(
            solidBefore,
            x * cellWidth,
            top,
            cellWidth,
            cellHeight,
            [0, 0, 0, 0],
            rgba(selectionColor, selectionAlpha),
          );
        }
      }
      for (const run of buildTextRuns(
        cells,
        metrics,
        metrics.ligatures,
        maxAtlasRunColumns(metrics),
      )) {
        const style = run.style;
        if (style.invisible) {
          continue;
        }
        const startDeviceX = Math.round(run.x * cellWidth * metrics.dpr);
        const topDeviceY = Math.round(y * cellHeight * metrics.dpr);
        const deviceWidth = Math.round(cellWidth * metrics.dpr);
        const deviceHeight = Math.round(cellHeight * metrics.dpr);
        const blockRects = geometricGlyphRects(
          run.text,
          startDeviceX,
          topDeviceY,
          deviceWidth,
          deviceHeight,
        );
        if (blockRects) {
          const baseAlpha = style.faint ? 0.55 : 1;
          for (const blockRect of blockRects) {
            pushQuad(
              solidDecor,
              blockRect.x / metrics.dpr,
              blockRect.y / metrics.dpr,
              blockRect.w / metrics.dpr,
              blockRect.h / metrics.dpr,
              [0, 0, 0, 0],
              rgba(style.fg, baseAlpha * blockRect.alpha),
            );
          }
        }
        let tile: ReturnType<typeof rasterizeRun> = null;
        if (!blockRects) {
          const fontSpec = cellFontString(metrics, style, metrics.dpr);
          const key = `${fontSpec}\u0000${run.text}`;
          tile = rasterizeRun(this.atlas, key, run.text, fontSpec, metrics);
          const color = rgba(style.fg, style.faint ? 0.55 : 1);
          if (tile) {
            // 文本 quad 对齐整数物理像素网格，并按 tile 原生像素尺寸 1:1 绘制（不拉伸）；
            // 图集纹理使用 NEAREST 采样避免邻域渗色。
            const deviceX = Math.round(run.x * cellWidth * metrics.dpr);
            const deviceY = Math.round(y * cellHeight * metrics.dpr);
            const x = (deviceX - TEXTURE_PADDING) / metrics.dpr;
            const quadY = (deviceY - TEXTURE_PADDING) / metrics.dpr;
            const width = tile.sw / metrics.dpr;
            const height = tile.sh / metrics.dpr;
            const u0 = tile.sx / ATLAS_SIZE;
            const v0 = tile.sy / ATLAS_SIZE;
            const u1 = (tile.sx + tile.sw) / ATLAS_SIZE;
            const v1 = (tile.sy + tile.sh) / ATLAS_SIZE;
            if (tile.color) {
              pushQuad(
                coloredTextured,
                x,
                quadY,
                width,
                height,
                [u0, v0, u1, v1],
                [1, 1, 1, style.faint ? 0.55 : 1],
              );
            } else {
              pushQuad(textured, x, quadY, width, height, [u0, v0, u1, v1], color);
            }
          }
        }
        if (style.underline) {
          const underline = style.underlineColor ?? style.fg;
          pushQuad(
            solidDecor,
            run.x * cellWidth,
            top + baseline + 1,
            Math.max(run.columns * cellWidth, tile?.cssWidth ?? 0),
            Math.max(1, metrics.fontSize / 12),
            [0, 0, 0, 0],
            rgba(underline),
          );
        }
        if (style.strikethrough) {
          pushQuad(
            solidDecor,
            run.x * cellWidth,
            top + baseline - Math.max(2, metrics.fontSize * 0.3),
            Math.max(run.columns * cellWidth, tile?.cssWidth ?? 0),
            1,
            [0, 0, 0, 0],
            rgba(style.fg),
          );
        }
        if (style.overline) {
          pushQuad(
            solidDecor,
            run.x * cellWidth,
            top + 1,
            Math.max(run.columns * cellWidth, tile?.cssWidth ?? 0),
            1,
            [0, 0, 0, 0],
            rgba(style.fg),
          );
        }
      }
    }

    if (cursor.visible) {
      const geometry = resolveCursorGeometry(screen, metrics, cursor);
      if (
        geometry &&
        geometry.x >= 0 &&
        geometry.y >= 0 &&
        geometry.x < this.width &&
        geometry.y < this.height
      ) {
        const { x, y, width, height } = geometry;
        const cursorColor = screen.colors.cursorHasValue
          ? screen.colors.cursor
          : parseCssColor(theme.cursor);
        if (cursor.style === 'bar') {
          pushQuad(
            solidCursor,
            x,
            y,
            Math.max(1, this.dpr),
            height,
            [0, 0, 0, 0],
            rgba(cursorColor),
          );
        } else if (cursor.style === 'underline') {
          pushQuad(
            solidCursor,
            x,
            y + height - Math.max(1, this.dpr),
            width,
            Math.max(1, this.dpr),
            [0, 0, 0, 0],
            rgba(cursorColor),
          );
        } else if (cursor.style === 'block-hollow') {
          const lw = Math.max(1, this.dpr);
          pushQuad(solidCursor, x, y, width, lw, [0, 0, 0, 0], rgba(cursorColor));
          pushQuad(solidCursor, x, y + height - lw, width, lw, [0, 0, 0, 0], rgba(cursorColor));
          pushQuad(solidCursor, x, y, lw, height, [0, 0, 0, 0], rgba(cursorColor));
          pushQuad(solidCursor, x + width - lw, y, lw, height, [0, 0, 0, 0], rgba(cursorColor));
        } else {
          pushQuad(solidCursor, x, y, width, height, [0, 0, 0, 0], rgba(cursorColor));
          this.pushInvertedCursorGlyph(cursorGlyphTextured, cursorColorGlyph, geometry, metrics);
        }
      }
    }

    if (this.atlas.pendingUploads.length > 0) {
      // 仅上传本帧新增的 tile 区域（WebGL2 的 DOM canvas 重载），不再整张 16 MiB 重传。
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
      for (const upload of this.atlas.pendingUploads) {
        gl.texSubImage2D(
          gl.TEXTURE_2D,
          0,
          upload.sx,
          upload.sy,
          gl.RGBA,
          gl.UNSIGNED_BYTE,
          upload.canvas,
        );
      }
      this.atlas.pendingUploads.length = 0;
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
    this.drawImageLayer(activeImages, screen, metrics, IMAGE_LAYER_BELOW_BACKGROUND);
    this.drawBatch(solidBefore, 0);
    this.drawImageLayer(activeImages, screen, metrics, IMAGE_LAYER_BELOW_TEXT);
    gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
    this.drawBatch(textured, 1);
    if (coloredTextured.length > 0) {
      gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
      this.drawBatch(coloredTextured, 2);
    }
    this.drawBatch(solidDecor, 0);
    this.drawImageLayer(activeImages, screen, metrics, IMAGE_LAYER_ABOVE_TEXT);
    this.drawBatch(solidCursor, 0);
    if (cursorGlyphTextured.length > 0) {
      gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
      this.drawBatch(cursorGlyphTextured, 1);
    }
    if (cursorColorGlyph.length > 0) {
      gl.bindTexture(gl.TEXTURE_2D, this.atlasTexture);
      this.drawBatch(cursorColorGlyph, 2);
    }
    gl.bindVertexArray(null);
  }

  /**
   * 实心 block 光标上的反色字形：读取 prepare 阶段预栅格化的单字图集 tile（单图集容量内命中缓存），
   * 在光标实心块之后叠加绘制：普通字形按该格背景色走 mode=1（alpha 乘 vColor）；
   * 彩色 emoji tile 推入 colorSink，以 mode=2 白色顶点色保留 RGB 并乘 faint alpha。
   */
  private pushInvertedCursorGlyph(
    sink: VertexSink,
    colorSink: VertexSink,
    geometry: NonNullable<ReturnType<typeof resolveCursorGeometry>>,
    metrics: TerminalMetrics,
  ): void {
    const cell = geometry.headCell;
    if (!cell || cell.text === '') {
      return;
    }
    const style = resolveCellStyle(cell);
    if (style.invisible) {
      return;
    }
    const fontSpec = cellFontString(metrics, style, metrics.dpr);
    const key = `${fontSpec}\u0000${cell.text}`;
    const tile = rasterizeRun(this.atlas, key, cell.text, fontSpec, metrics);
    if (!tile) {
      return;
    }
    const deviceX = Math.round(geometry.x * metrics.dpr);
    const deviceY = Math.round(geometry.y * metrics.dpr);
    const x = (deviceX - TEXTURE_PADDING) / metrics.dpr;
    const y = (deviceY - TEXTURE_PADDING) / metrics.dpr;
    const width = tile.sw / metrics.dpr;
    const height = tile.sh / metrics.dpr;
    const u0 = tile.sx / ATLAS_SIZE;
    const v0 = tile.sy / ATLAS_SIZE;
    const u1 = (tile.sx + tile.sw) / ATLAS_SIZE;
    const v1 = (tile.sy + tile.sh) / ATLAS_SIZE;
    const alpha = style.faint ? 0.55 : 1;
    if (tile.color) {
      pushQuad(colorSink, x, y, width, height, [u0, v0, u1, v1], [1, 1, 1, alpha]);
    } else {
      pushQuad(sink, x, y, width, height, [u0, v0, u1, v1], rgba(style.bg, alpha));
    }
  }

  private syncImageTextures(
    gl: WebGL2RenderingContext,
    screen: TerminalScreen,
    images?: ReadonlyMap<number, TerminalImageResource>,
  ): Map<number, TerminalImageResource> {
    const active = new Map<number, TerminalImageResource>();
    for (const placement of screen.images) {
      const resource = images?.get(placement.imageId);
      if (resource && resource.generation === placement.imageGeneration) {
        active.set(placement.imageId, resource);
      }
    }
    for (const [imageId, entry] of this.imageTextures) {
      const resource = active.get(imageId);
      if (!resource || resource.generation !== entry.generation) {
        gl.deleteTexture(entry.texture);
        this.imageTextures.delete(imageId);
      }
    }
    for (const [imageId, resource] of active) {
      if (this.imageTextures.has(imageId)) {
        continue;
      }
      const texture = gl.createTexture();
      if (!texture) {
        continue;
      }
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA,
        resource.width,
        resource.height,
        0,
        gl.RGBA,
        gl.UNSIGNED_BYTE,
        resource.rgba,
      );
      this.imageTextures.set(imageId, {
        generation: resource.generation,
        texture,
      });
    }
    return active;
  }

  private drawImageLayer(
    activeImages: ReadonlyMap<number, TerminalImageResource>,
    screen: TerminalScreen,
    metrics: TerminalMetrics,
    layer: number,
  ): void {
    if (activeImages.size === 0 || screen.images.length === 0) {
      return;
    }
    const gl = this.gl;
    for (const placement of placementsForLayer(screen.images, layer)) {
      const resource = activeImages.get(placement.imageId);
      if (!resource) {
        continue;
      }
      const entry = this.imageTextures.get(resource.imageId);
      if (!entry) {
        continue;
      }
      const dest = computeImagePlacementRect(placement, metrics);
      if (dest.width <= 0 || dest.height <= 0) {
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
      const u0 = sourceX / resource.width;
      const v0 = sourceY / resource.height;
      const u1 = (sourceX + sourceW) / resource.width;
      const v1 = (sourceY + sourceH) / resource.height;
      const vertices: VertexSink = [];
      pushQuad(vertices, dest.x, dest.y, dest.width, dest.height, [u0, v0, u1, v1], [1, 1, 1, 1]);
      gl.bindTexture(gl.TEXTURE_2D, entry.texture);
      this.drawBatch(vertices, 2);
    }
  }

  private drawBatch(vertices: VertexSink, mode: number): void {
    if (vertices.length === 0) {
      return;
    }
    const gl = this.gl;
    gl.uniform1i(this.uMode, mode);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(vertices), gl.DYNAMIC_DRAW);
    gl.drawArrays(gl.TRIANGLES, 0, vertices.length / FLOATS_PER_VERTEX);
  }

  dispose(): void {
    this.disposeListeners();
    this.canvas.remove();
    const gl = this.gl;
    try {
      gl.deleteBuffer(this.vbo);
      gl.deleteVertexArray(this.vao);
      gl.deleteTexture(this.atlasTexture);
      for (const entry of this.imageTextures.values()) {
        gl.deleteTexture(entry.texture);
      }
      this.imageTextures.clear();
      gl.deleteProgram(this.program);
    } catch {
      // context lost / already disposed
    }
  }
}
