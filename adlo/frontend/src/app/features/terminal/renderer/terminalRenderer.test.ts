import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { TerminalScreen } from '../model/terminalScreen';
import { TerminalCanvas2dRenderer, parseCssColorWithAlpha } from './terminalCanvas2dRenderer';
import { TerminalWebglRenderer } from './terminalWebglRenderer';
import { createTerminalRenderer } from './terminalRenderer';
import { computeImagePlacementRect } from './terminalImageGeometry';
import { measureTerminalMetrics, readTerminalRenderTheme } from './terminalFont';
import { buildBackgroundRuns, buildTextRuns, resolveRenderRowCells } from './terminalRendererTypes';
import { blockElementRects } from './terminalBlockGlyphs';
import { boxDrawingRects } from './terminalBoxDrawingGlyphs';
import { isGeometricGlyphText } from './terminalGlyphGeometry';
import { resolveCursorSpan } from './terminalCursorGeometry';
import { textColumns } from '../model/terminalGlyphWidth';
import {
  CELL_FLAG_FAINT,
  CELL_FLAG_INVERSE,
  CELL_FLAG_OVERLINE,
  CELL_UNDERLINE_SHIFT,
  type TerminalCell,
  type TerminalImagePlacement,
  type TerminalRenderFrame,
  type TerminalRgb,
} from '@shared/ipc/terminal-protocol';
import type { TerminalImageResource } from '../model/terminalImageCache';

class Fake2dContext {
  font = '';
  fillStyle = '';
  textBaseline = '';
  globalAlpha = 1;
  lastTransform = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
  fillText = vi.fn();
  fillRect = vi.fn();
  clearRect = vi.fn();
  drawImage = vi.fn();
  putImageData = vi.fn();
  createImageData = vi.fn((width: number, height: number) => ({
    width,
    height,
    data: new Uint8ClampedArray(width * height * 4),
  }));
  setTransform = vi.fn((a: number, b: number, c: number, d: number, e: number, f: number) => {
    this.lastTransform = { a, b, c, d, e, f };
  });
  measureText = vi.fn((text: string) => ({ width: text.length * 8 }));
  getImageData = vi.fn((_x: number, _y: number, width: number, height: number) => ({
    width,
    height,
    data: new Uint8ClampedArray(width * height * 4),
  }));
}

class FakeWebgl2 {
  readonly VERTEX_SHADER = 0x8b31;
  readonly FRAGMENT_SHADER = 0x8b30;
  readonly COMPILE_STATUS = 0x8b81;
  readonly LINK_STATUS = 0x8b82;
  readonly FLOAT = 0x1406;
  readonly ARRAY_BUFFER = 0x8892;
  readonly DYNAMIC_DRAW = 0x88e8;
  readonly TRIANGLES = 0x0004;
  readonly TEXTURE_2D = 0x0de1;
  readonly TEXTURE_MIN_FILTER = 0x2801;
  readonly TEXTURE_MAG_FILTER = 0x2800;
  readonly TEXTURE_WRAP_S = 0x2802;
  readonly TEXTURE_WRAP_T = 0x2803;
  readonly NEAREST = 0x2600;
  readonly CLAMP_TO_EDGE = 0x812f;
  readonly RGBA = 0x1908;
  readonly UNSIGNED_BYTE = 0x1401;
  readonly TEXTURE0 = 0x84c0;
  readonly COLOR_BUFFER_BIT = 0x4000;
  readonly SRC_ALPHA = 0x0302;
  readonly ONE_MINUS_SRC_ALPHA = 0x0303;
  lost = false;
  createShader = vi.fn(() => ({}));
  shaderSource = vi.fn();
  compileShader = vi.fn();
  getShaderParameter = vi.fn(() => true);
  getShaderInfoLog = vi.fn(() => '');
  deleteShader = vi.fn();
  createProgram = vi.fn(() => ({}));
  attachShader = vi.fn();
  linkProgram = vi.fn();
  getProgramParameter = vi.fn(() => true);
  getProgramInfoLog = vi.fn(() => '');
  deleteProgram = vi.fn();
  createVertexArray = vi.fn(() => ({}));
  createBuffer = vi.fn(() => ({}));
  createTexture = vi.fn(() => ({}));
  getUniformLocation = vi.fn(() => ({}));
  getAttribLocation = vi.fn(() => 0);
  bindVertexArray = vi.fn();
  bindBuffer = vi.fn();
  enableVertexAttribArray = vi.fn();
  vertexAttribPointer = vi.fn();
  bindTexture = vi.fn();
  texParameteri = vi.fn();
  texImage2D = vi.fn();
  texSubImage2D = vi.fn();
  enable = vi.fn();
  blendFunc = vi.fn();
  viewport = vi.fn();
  clearColor = vi.fn();
  clear = vi.fn();
  useProgram = vi.fn();
  uniform2f = vi.fn();
  uniform1i = vi.fn();
  activeTexture = vi.fn();
  bufferData = vi.fn();
  drawArrays = vi.fn();
  deleteBuffer = vi.fn();
  deleteVertexArray = vi.fn();
  deleteTexture = vi.fn();
  isContextLost = vi.fn(() => this.lost);
}

let fake2d: Fake2dContext;
let fakeGl: FakeWebgl2 | null;

function makeFrame(): TerminalRenderFrame {
  return {
    sessionId: 's1',
    full: true,
    cols: 4,
    rows: 2,
    dirty: 2,
    cursor: {
      viewportX: 1,
      viewportY: 1,
      viewportHasValue: true,
      wideTail: false,
      visible: true,
      blinking: false,
      passwordInput: false,
      style: 'bar',
    },
    colors: {
      background: { r: 0, g: 0, b: 0 },
      foreground: { r: 255, g: 255, b: 255 },
      cursor: { r: 255, g: 255, b: 0 },
      cursorHasValue: true,
      palette: Array.from({ length: 256 }, (_, i) => ({ r: i, g: i, b: i })),
    },
    rowsData: [
      {
        y: 0,
        dirty: true,
        cells: [
          {
            text: '=',
            flags: 0,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
          {
            text: '>',
            flags: 0,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
          {
            text: '中',
            flags: 1 | 2,
            fg: { r: 1, g: 2, b: 3 },
            bg: { r: 9, g: 8, b: 7 },
            selected: true,
          },
          {
            text: '',
            flags: 0,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
        ],
      },
      {
        y: 1,
        dirty: true,
        cells: [
          {
            text: '😀',
            flags: 0,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
        ],
      },
    ],
    images: [],
    imagePlacementsGeneration: 0,
  };
}

function makePlacement(overrides: Partial<TerminalImagePlacement> = {}): TerminalImagePlacement {
  return {
    protocol: 0,
    imageId: 9,
    imageGeneration: 5,
    layer: 1,
    z: 0,
    viewportCol: 0,
    viewportRow: 0,
    gridCols: 1,
    gridRows: 1,
    cellOffsetX: 0,
    cellOffsetY: 0,
    pixelWidth: 16,
    pixelHeight: 16,
    sourceX: 0,
    sourceY: 0,
    sourceWidth: 4,
    sourceHeight: 4,
    kittyPlacementId: 1,
    kittyKind: 2,
    ...overrides,
  };
}

function makeImageResource(overrides: Partial<TerminalImageResource> = {}): TerminalImageResource {
  const width = overrides.width ?? 4;
  const height = overrides.height ?? 4;
  return {
    imageId: 9,
    generation: 5,
    width,
    height,
    rgba: new Uint8Array(width * height * 4),
    ...overrides,
  };
}

function makeTextScreen(
  text: string,
  cursorX: number,
  cols = 20,
  options?: {
    backgrounds?: Record<number, TerminalRgb>;
    rowSelection?: { start: number; end: number };
  },
): TerminalScreen {
  const frame = makeFrame();
  frame.cols = cols;
  frame.rows = 1;
  frame.cursor = {
    ...frame.cursor,
    viewportX: cursorX,
    viewportY: 0,
    viewportHasValue: true,
    visible: false,
  };
  const cells: TerminalCell[] = Array.from({ length: cols }, (_, x) => ({
    text: text[x] ?? '',
    flags: 0,
    fg: { r: 255, g: 255, b: 255 },
    bg: options?.backgrounds?.[x] ?? { r: 0, g: 0, b: 0 },
    selected: false,
  }));
  frame.rowsData = [{ y: 0, dirty: true, selection: options?.rowSelection, cells }];
  const screen = new TerminalScreen();
  screen.applyFrame(frame);
  return screen;
}

interface SolidQuad {
  x: number;
  y: number;
  w: number;
  h: number;
  r: number;
  g: number;
  b: number;
  a: number;
}

function solidQuads(gl: FakeWebgl2): SolidQuad[] {
  return gl.bufferData.mock.calls
    .map((call) => call[1])
    .filter((value): value is Float32Array => value instanceof Float32Array)
    .filter((vertices) => {
      for (let index = 2; index < vertices.length; index += 8) {
        if (vertices[index] !== 0 || vertices[index + 1] !== 0) {
          return false;
        }
      }
      return vertices.length > 0;
    })
    .flatMap((vertices) =>
      Array.from({ length: vertices.length / 48 }, (_, quad) => {
        const offset = quad * 48;
        return {
          x: vertices[offset],
          y: vertices[offset + 1],
          w: vertices[offset + 8] - vertices[offset],
          h: vertices[offset + 17] - vertices[offset + 1],
          r: vertices[offset + 4],
          g: vertices[offset + 5],
          b: vertices[offset + 6],
          a: vertices[offset + 7],
        };
      }),
    );
}

function texturedQuadStarts(gl: FakeWebgl2): number[] {
  return gl.bufferData.mock.calls
    .map((call) => call[1])
    .filter((value): value is Float32Array => value instanceof Float32Array)
    .filter((vertices) => {
      for (let index = 2; index < vertices.length; index += 8) {
        if (vertices[index] !== 0 || vertices[index + 1] !== 0) {
          return true;
        }
      }
      return false;
    })
    .flatMap((vertices) =>
      Array.from({ length: vertices.length / 48 }, (_, quad) => vertices[quad * 48]),
    );
}

const renderTheme = {
  background: '#000',
  foreground: '#fff',
  cursor: '#ff0',
  selection: '#00f',
};

beforeEach(() => {
  fake2d = new Fake2dContext();
  fakeGl = new FakeWebgl2();
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(((type: string) => {
    if (type === '2d') {
      return fake2d as unknown as CanvasRenderingContext2D;
    }
    if (type === 'webgl2') {
      return fakeGl as unknown as WebGL2RenderingContext;
    }
    return null;
  }) as HTMLCanvasElement['getContext']);
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe('terminal renderers', () => {
  it('snaps the cell grid to integer device pixels while recording the horizontal glyph scale', () => {
    fake2d.measureText = vi.fn(() => ({
      width: 8.7890625,
      fontBoundingBoxAscent: 12,
      fontBoundingBoxDescent: 3,
    })) as unknown as Fake2dContext['measureText'];
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 15, ligatures: true },
      1,
    );
    // 15px Cascadia Code 自然 advance 8.7890625px → 网格取整到 9 物理像素；
    // 字形按 9 / 8.7890625 水平缩放填满单元格，避免分数像素发虚与块字符缝隙。
    expect(metrics.cellWidth).toBe(9);
    expect(metrics.cellHeight).toBe(15);
    expect(metrics.baseline).toBe(12);
    expect(metrics.glyphScaleX).toBeCloseTo(9 / 8.7890625, 6);
  });

  it('snaps cell metrics to integer device pixels at fractional dpr', () => {
    fake2d.measureText = vi.fn(() => ({
      width: 7.6171875,
      fontBoundingBoxAscent: 12,
      fontBoundingBoxDescent: 3,
    })) as unknown as Fake2dContext['measureText'];
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      2,
    );
    expect(metrics.cellWidth).toBe(7.5);
    expect(metrics.cellHeight).toBe(15);
    expect(metrics.baseline).toBe(12);
    expect(metrics.glyphScaleX).toBeCloseTo(15 / (7.6171875 * 2), 6);
  });

  it('resize keeps canvas CSS box at exact device pixel ratio to avoid whole-canvas resampling', () => {
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    renderer.resize(329, 683.671875, 1.25);
    const canvas = host.querySelector('canvas') as HTMLCanvasElement;
    expect(canvas.width).toBe(411);
    expect(canvas.height).toBe(855);
    expect(canvas.style.width).toBe('328.8px');
    expect(canvas.style.height).toBe('684px');
    expect(canvas.width / parseFloat(canvas.style.width)).toBe(1.25);
    expect(canvas.height / parseFloat(canvas.style.height)).toBe(1.25);
    renderer.dispose();
  });

  it('Canvas2D resize keeps canvas CSS box at exact device pixel ratio', () => {
    const host = document.createElement('div');
    const renderer = new TerminalCanvas2dRenderer(host);
    renderer.resize(329, 683.671875, 1.25);
    const canvas = host.querySelector('canvas') as HTMLCanvasElement;
    expect(canvas.width).toBe(411);
    expect(canvas.height).toBe(855);
    expect(canvas.style.width).toBe('328.8px');
    expect(canvas.style.height).toBe('684px');
    expect(canvas.width / parseFloat(canvas.style.width)).toBe(1.25);
    expect(canvas.height / parseFloat(canvas.style.height)).toBe(1.25);
    renderer.dispose();
  });

  it('WebGL2 rasterizes run baselines on integer device pixels', () => {
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    const screen = new TerminalScreen();
    screen.applyFrame(makeFrame());
    const metrics = {
      ...measureTerminalMetrics({ fontFamily: 'monospace', fontSize: 13, ligatures: true }, 1.25),
      cellWidth: 8,
      cellHeight: 15,
      baseline: 12.5,
      glyphScaleX: 1,
      fontSize: 13,
      dpr: 1.25,
      ligatures: true,
    };
    fake2d.fillText.mockClear();
    renderer.resize(329, 684, 1.25);
    renderer.render(screen, metrics, renderTheme);
    expect(fake2d.fillText).toHaveBeenCalled();
    for (const call of fake2d.fillText.mock.calls) {
      // tile 顶部 padding 1 + round(12.5 * 1.25) = 17（旧实现为 1 + 15.625 = 16.625）。
      expect(call[1]).toBe(1);
      expect(call[2]).toBe(17);
    }
    renderer.dispose();
  });

  it('Canvas2D snaps run origins and baselines to integer device pixels', () => {
    const host = document.createElement('div');
    const renderer = new TerminalCanvas2dRenderer(host);
    const screen = new TerminalScreen();
    screen.applyFrame(makeFrame());
    const dpr = 1.25;
    const metrics = {
      ...measureTerminalMetrics({ fontFamily: 'monospace', fontSize: 13, ligatures: true }, dpr),
      cellWidth: 8,
      cellHeight: 15,
      baseline: 12.5,
      glyphScaleX: 1.05,
      fontSize: 13,
      dpr,
      ligatures: true,
    };
    const recorded: { text: string; x: number; y: number; a: number }[] = [];
    fake2d.fillText.mockImplementation((text: string, x: number, y: number) => {
      recorded.push({ text, x, y, a: fake2d.lastTransform.a });
    });
    renderer.resize(329, 684, dpr);
    renderer.render(screen, metrics, renderTheme);
    expect(recorded.length).toBeGreaterThan(0);
    for (const call of recorded) {
      const deviceX = call.x * call.a;
      const deviceY = call.y * dpr;
      expect(deviceX).toBeCloseTo(Math.round(deviceX), 6);
      expect(deviceY).toBeCloseTo(Math.round(deviceY), 6);
      expect(call.a).toBeCloseTo(dpr * metrics.glyphScaleX, 6);
    }
    renderer.dispose();
  });

  it('keeps glyph cell positions identical when selection styles split text runs', () => {
    fake2d.measureText = vi.fn((text: string) => ({
      width: text.length * 8.7890625,
      fontBoundingBoxAscent: 12,
      fontBoundingBoxDescent: 3,
    })) as unknown as Fake2dContext['measureText'];
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 15, ligatures: true },
      1,
    );
    expect(metrics.cellWidth).toBe(9);
    const makeCells = (highlightMiddle: boolean) => [
      {
        text: 'A',
        flags: 0,
        fg: { r: 255, g: 255, b: 255 },
        bg: { r: 0, g: 0, b: 0 },
        selected: false,
      },
      {
        text: 'B',
        flags: 0,
        fg: highlightMiddle ? { r: 0, g: 255, b: 0 } : { r: 255, g: 255, b: 255 },
        bg: { r: 0, g: 0, b: 0 },
        selected: false,
      },
      {
        text: 'C',
        flags: 0,
        fg: { r: 255, g: 255, b: 255 },
        bg: { r: 0, g: 0, b: 0 },
        selected: false,
      },
    ];
    const renderCalls = (highlightMiddle: boolean) => {
      const frame = makeFrame();
      frame.cols = 3;
      frame.rows = 1;
      frame.rowsData = [{ y: 0, dirty: true, cells: makeCells(highlightMiddle) }];
      const screen = new TerminalScreen();
      screen.applyFrame(frame);
      const host = document.createElement('div');
      const renderer = new TerminalCanvas2dRenderer(host);
      const calls: { text: string; deviceX: number; scale: number }[] = [];
      fake2d.fillText.mockImplementation((text: string, x: number) => {
        calls.push({
          text,
          deviceX: x * fake2d.lastTransform.a,
          scale: fake2d.lastTransform.a,
        });
      });
      renderer.resize(200, 100, 1);
      renderer.render(screen, metrics, renderTheme);
      renderer.dispose();
      return calls;
    };
    const naturalAdvance = 8.7890625;
    const combined = renderCalls(false);
    expect(combined.map((c) => c.text)).toEqual(['ABC']);
    const glyphBInCombined = combined[0].deviceX + naturalAdvance * combined[0].scale;
    const split = renderCalls(true);
    expect(split.map((c) => c.text)).toEqual(['A', 'B', 'C']);
    const glyphBInSplit = split[1].deviceX;
    // 独立真值：无论是否因选中样式切分 run，B 都应落在第 1 列整数设备像素（9px）。
    expect(glyphBInCombined).toBeCloseTo(9, 6);
    expect(glyphBInSplit).toBeCloseTo(9, 6);
  });

  it('WebGL2 aligns textured quad vertices to integer device pixels without stretching tiles', () => {
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    const screen = new TerminalScreen();
    screen.applyFrame(makeFrame());
    const dpr = 1.25;
    const metrics = {
      ...measureTerminalMetrics({ fontFamily: 'monospace', fontSize: 13, ligatures: true }, dpr),
      cellWidth: 8,
      cellHeight: 15,
      baseline: 12.5,
      glyphScaleX: 1.05,
      fontSize: 13,
      dpr,
      ligatures: true,
    };
    renderer.resize(329, 684, dpr);
    fakeGl!.bufferData.mockClear();
    renderer.render(screen, metrics, renderTheme);

    const texturedBatches = fakeGl!.bufferData.mock.calls
      .map((call) => call[1])
      .filter((value): value is Float32Array => value instanceof Float32Array)
      .filter((vertices) => {
        for (let index = 2; index < vertices.length; index += 8) {
          if (vertices[index] !== 0 || vertices[index + 1] !== 0) {
            return true;
          }
        }
        return false;
      });
    expect(texturedBatches.length).toBeGreaterThan(0);

    let quadCount = 0;
    for (const vertices of texturedBatches) {
      for (let offset = 0; offset < vertices.length; offset += 48) {
        const x = vertices[offset];
        const y = vertices[offset + 1];
        const width = vertices[offset + 8] - x;
        const height = vertices[offset + 17] - y;
        // 本用例断言 quad 起点 + TEXTURE_PADDING 落在整数设备像素（Float32 顶点含精度误差）。
        expect((x + 1 / dpr) * dpr).toBeCloseTo(Math.round((x + 1 / dpr) * dpr), 4);
        expect((y + 1 / dpr) * dpr).toBeCloseTo(Math.round((y + 1 / dpr) * dpr), 4);
        expect(width * dpr).toBeCloseTo(Math.round(width * dpr), 4);
        expect(height * dpr).toBeCloseTo(Math.round(height * dpr), 4);
        quadCount += 1;
      }
    }
    expect(quadCount).toBeGreaterThan(0);
    renderer.dispose();
  });

  it('renders block elements as crisp cell-filling rectangles instead of font glyphs', () => {
    // 独立真值：Unicode Block Elements 以设备像素矩形填满单元格/半格；
    // 15px Cascadia 网格 cellWidth=9/cellHeight=18 下块字符不再留 1px 抗锯齿缝。
    expect(blockElementRects('█', 0, 0, 9, 18)).toEqual([{ x: 0, y: 0, w: 9, h: 18, alpha: 1 }]);
    expect(blockElementRects('▀', 9, 0, 9, 18)).toEqual([{ x: 9, y: 0, w: 9, h: 9, alpha: 1 }]);
    expect(blockElementRects('▄', 18, 0, 9, 18)).toEqual([{ x: 18, y: 9, w: 9, h: 9, alpha: 1 }]);
    expect(blockElementRects('▌', 27, 0, 9, 18)).toEqual([{ x: 27, y: 0, w: 5, h: 18, alpha: 1 }]);
    expect(blockElementRects('▐', 36, 0, 9, 18)).toEqual([{ x: 41, y: 0, w: 4, h: 18, alpha: 1 }]);
    expect(blockElementRects('░', 0, 0, 10, 10)).toEqual([
      { x: 0, y: 0, w: 10, h: 10, alpha: 0.25 },
    ]);

    const frame = makeFrame();
    frame.cols = 3;
    frame.rows = 1;
    frame.rowsData = [
      {
        y: 0,
        dirty: true,
        cells: ['█', '▀', '▄'].map((text) => ({
          text,
          flags: 0,
          fg: { r: 255, g: 255, b: 255 },
          bg: { r: 0, g: 0, b: 0 },
          selected: false,
        })),
      },
    ];
    const screen = new TerminalScreen();
    screen.applyFrame(frame);
    const metrics = {
      cellWidth: 9,
      cellHeight: 18,
      baseline: 14,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 15,
      dpr: 1,
      ligatures: true,
    };
    const host = document.createElement('div');
    const canvasRenderer = new TerminalCanvas2dRenderer(host);
    const fills: { style: string; x: number; y: number; w: number; h: number }[] = [];
    fake2d.fillRect.mockImplementation((x: number, y: number, w: number, h: number) => {
      fills.push({ style: String(fake2d.fillStyle), x, y, w, h });
    });
    fake2d.fillText.mockClear();
    canvasRenderer.resize(200, 100, 1);
    canvasRenderer.render(screen, metrics, renderTheme);
    expect(fake2d.fillText).not.toHaveBeenCalled();
    expect(fills).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ style: 'rgb(255, 255, 255)', x: 0, y: 0, w: 9, h: 18 }),
        expect.objectContaining({ style: 'rgb(255, 255, 255)', x: 9, y: 0, w: 9, h: 9 }),
        expect.objectContaining({ style: 'rgb(255, 255, 255)', x: 18, y: 9, w: 9, h: 9 }),
      ]),
    );
    canvasRenderer.dispose();

    const webglHost = document.createElement('div');
    const webglRenderer = new TerminalWebglRenderer(webglHost, () => {});
    fake2d.fillText.mockClear();
    fakeGl!.bufferData.mockClear();
    webglRenderer.resize(200, 100, 1);
    webglRenderer.render(screen, metrics, renderTheme);
    expect(fake2d.fillText).not.toHaveBeenCalled();
    const solidVertices = fakeGl!.bufferData.mock.calls
      .map((call) => call[1])
      .filter((value): value is Float32Array => value instanceof Float32Array);
    expect(solidVertices.some((vertices) => vertices.length >= 3 * 48)).toBe(true);
    webglRenderer.dispose();
  });

  it('shifts cells after the IME preedit span right in both renderers', () => {
    const metrics = {
      cellWidth: 8,
      cellHeight: 15,
      baseline: 12,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 13,
      dpr: 1,
      ligatures: true,
    };

    const placeholderScreen = makeTextScreen('Ask anything...', 0);
    const placeholderPreedit = { row: 0, col: 0, columns: 3 };

    const host = document.createElement('div');
    const canvasRenderer = new TerminalCanvas2dRenderer(host);
    canvasRenderer.resize(240, 60, 1);
    fake2d.fillText.mockClear();
    canvasRenderer.render(
      placeholderScreen,
      metrics,
      renderTheme,
      null,
      null,
      undefined,
      undefined,
      placeholderPreedit,
    );
    const placeholderCall = fake2d.fillText.mock.calls.find(
      (call) => call[0] === 'Ask anything...',
    );
    expect(placeholderCall).toBeDefined();
    expect(placeholderCall?.[1]).toBe(3 * metrics.cellWidth);
    canvasRenderer.dispose();

    const webglHost = document.createElement('div');
    const webglRenderer = new TerminalWebglRenderer(webglHost, () => {});
    webglRenderer.resize(240, 60, 1);
    fakeGl!.bufferData.mockClear();
    webglRenderer.render(
      placeholderScreen,
      metrics,
      renderTheme,
      null,
      null,
      undefined,
      undefined,
      placeholderPreedit,
    );
    // WebGL quad 起点 = 文本起点 - TEXTURE_PADDING(1) / dpr(1)。
    expect(texturedQuadStarts(fakeGl!)).toContain(3 * metrics.cellWidth - 1);
    webglRenderer.dispose();

    const confirmedScreen = makeTextScreen('abXYZ', 2);
    const confirmedPreedit = { row: 0, col: 2, columns: 3 };
    const confirmedHost = document.createElement('div');
    const confirmedCanvasRenderer = new TerminalCanvas2dRenderer(confirmedHost);
    confirmedCanvasRenderer.resize(240, 60, 1);
    fake2d.fillText.mockClear();
    confirmedCanvasRenderer.render(
      confirmedScreen,
      metrics,
      renderTheme,
      null,
      null,
      undefined,
      undefined,
      confirmedPreedit,
    );
    const suffixCall = fake2d.fillText.mock.calls.find((call) => call[0] === 'XYZ');
    expect(suffixCall).toBeDefined();
    expect(suffixCall?.[1]).toBe(5 * metrics.cellWidth);
    confirmedCanvasRenderer.dispose();

    const confirmedWebglHost = document.createElement('div');
    const confirmedWebglRenderer = new TerminalWebglRenderer(confirmedWebglHost, () => {});
    confirmedWebglRenderer.resize(240, 60, 1);
    fakeGl!.bufferData.mockClear();
    fake2d.fillText.mockClear();
    confirmedWebglRenderer.render(
      confirmedScreen,
      metrics,
      renderTheme,
      null,
      null,
      undefined,
      undefined,
      confirmedPreedit,
    );
    expect(texturedQuadStarts(fakeGl!)).toContain(5 * metrics.cellWidth - 1);
    // 本用例覆盖预打包基于移位后的行：原整段 `abXYZ` 不被栅格化，`ab` / `XYZ` 各只栅格化一次。
    const rasterizedTexts = fake2d.fillText.mock.calls.map((call) => String(call[0]));
    expect(rasterizedTexts).not.toContain('abXYZ');
    expect(rasterizedTexts.filter((text) => text === 'ab')).toHaveLength(1);
    expect(rasterizedTexts.filter((text) => text === 'XYZ')).toHaveLength(1);
    confirmedWebglRenderer.dispose();
  });

  it('keeps background runs fixed while shifting text cells during IME preedit', () => {
    const metrics = {
      cellWidth: 8,
      cellHeight: 15,
      baseline: 12,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 13,
      dpr: 1,
      ligatures: true,
    };
    const backgroundScreen = makeTextScreen('abXYZ', 2, 8, {
      backgrounds: {
        2: { r: 10, g: 200, b: 10 },
        3: { r: 200, g: 10, b: 10 },
      },
    });
    const preedit = { row: 0, col: 2, columns: 3 };

    const fills: { style: string; x: number; y: number; w: number; h: number }[] = [];
    fake2d.fillRect.mockImplementation((x: number, y: number, w: number, h: number) => {
      fills.push({ style: String(fake2d.fillStyle), x, y, w, h });
    });
    const host = document.createElement('div');
    const canvasRenderer = new TerminalCanvas2dRenderer(host);
    canvasRenderer.resize(200, 60, 1);
    fake2d.fillText.mockClear();
    canvasRenderer.render(
      backgroundScreen,
      metrics,
      renderTheme,
      null,
      null,
      undefined,
      undefined,
      preedit,
    );
    // 背景留在原位（不随预编辑右移），避免 TUI 边框/背景被撑出额外元素。
    expect(fills).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          style: 'rgb(10, 200, 10)',
          x: 2 * metrics.cellWidth,
          w: metrics.cellWidth,
        }),
        expect.objectContaining({
          style: 'rgb(200, 10, 10)',
          x: 3 * metrics.cellWidth,
          w: metrics.cellWidth,
        }),
      ]),
    );
    expect(
      fills.some(
        (fill) =>
          (fill.style === 'rgb(10, 200, 10)' || fill.style === 'rgb(200, 10, 10)') &&
          (fill.x === 5 * metrics.cellWidth || fill.x === 6 * metrics.cellWidth),
      ),
    ).toBe(false);
    const suffixCall = fake2d.fillText.mock.calls.find((call) => call[0] === 'X');
    expect(suffixCall?.[1]).toBe(5 * metrics.cellWidth);
    canvasRenderer.dispose();

    const webglHost = document.createElement('div');
    const webglRenderer = new TerminalWebglRenderer(webglHost, () => {});
    webglRenderer.resize(200, 60, 1);
    fakeGl!.bufferData.mockClear();
    webglRenderer.render(
      backgroundScreen,
      metrics,
      renderTheme,
      null,
      null,
      undefined,
      undefined,
      preedit,
    );
    const quads = solidQuads(fakeGl!);
    const hasBackgroundQuad = (x: number, r: number, g: number, b: number): boolean =>
      quads.some(
        (quad) =>
          Math.abs(quad.x - x) < 0.001 &&
          Math.abs(quad.w - metrics.cellWidth) < 0.001 &&
          Math.abs(quad.r - r / 255) < 0.001 &&
          Math.abs(quad.g - g / 255) < 0.001 &&
          Math.abs(quad.b - b / 255) < 0.001,
      );
    expect(hasBackgroundQuad(2 * metrics.cellWidth, 10, 200, 10)).toBe(true);
    expect(hasBackgroundQuad(3 * metrics.cellWidth, 200, 10, 10)).toBe(true);
    expect(hasBackgroundQuad(5 * metrics.cellWidth, 10, 200, 10)).toBe(false);
    expect(hasBackgroundQuad(6 * metrics.cellWidth, 200, 10, 10)).toBe(false);
    expect(texturedQuadStarts(fakeGl!)).toContain(5 * metrics.cellWidth - 1);
    webglRenderer.dispose();

    const overflowScreen = makeTextScreen('abcdef', 4, 6);
    const overflowPreedit = { row: 0, col: 4, columns: 3 };
    const overflowHost = document.createElement('div');
    const overflowCanvasRenderer = new TerminalCanvas2dRenderer(overflowHost);
    overflowCanvasRenderer.resize(120, 60, 1);
    fake2d.fillText.mockClear();
    overflowCanvasRenderer.render(
      overflowScreen,
      metrics,
      renderTheme,
      null,
      null,
      undefined,
      undefined,
      overflowPreedit,
    );
    const overflowCanvasTexts = fake2d.fillText.mock.calls.map((call) => String(call[0]));
    expect(overflowCanvasTexts).toContain('abcd');
    expect(overflowCanvasTexts.some((text) => /[ef]/.test(text))).toBe(false);
    overflowCanvasRenderer.dispose();

    const overflowWebglHost = document.createElement('div');
    const overflowWebglRenderer = new TerminalWebglRenderer(overflowWebglHost, () => {});
    overflowWebglRenderer.resize(120, 60, 1);
    fakeGl!.bufferData.mockClear();
    fake2d.fillText.mockClear();
    overflowWebglRenderer.render(
      overflowScreen,
      metrics,
      renderTheme,
      null,
      null,
      undefined,
      undefined,
      overflowPreedit,
    );
    const overflowWebglTexts = fake2d.fillText.mock.calls.map((call) => String(call[0]));
    expect(overflowWebglTexts).toContain('abcd');
    expect(overflowWebglTexts.some((text) => /[ef]/.test(text))).toBe(false);
    expect(texturedQuadStarts(fakeGl!).every((x) => x < 6 * metrics.cellWidth)).toBe(true);
    overflowWebglRenderer.dispose();
  });

  it('keeps geometric glyph cells fixed while shifting only text cells during preedit', () => {
    const screen = makeTextScreen('ab', 0, 8);
    const row = screen.rowsData[0];
    row.cells[6] = { ...row.cells[6], text: '█' };
    const shifted = resolveRenderRowCells(row, screen.colors, { row: 0, col: 0, columns: 1 });
    expect(shifted[0].text).toBe('');
    expect(shifted[1].text).toBe('a');
    expect(shifted[2].text).toBe('b');
    // 几何字形（边框/块元素）留在原列，不随文本右移。
    expect(shifted[6].text).toBe('█');
    expect(shifted[7].text).toBe('');
  });

  it('shifts selection and search overlays with the IME preedit row in both renderers', () => {
    const metrics = {
      cellWidth: 8,
      cellHeight: 15,
      baseline: 12,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 13,
      dpr: 1,
      ligatures: true,
    };
    const selection = { start: { row: 0, col: 3 }, end: { row: 0, col: 4 } };
    const search = { matches: [selection], current: selection };
    const screen = makeTextScreen('abXYZ', 2, 8, {
      rowSelection: { start: 3, end: 4 },
    });
    const preedit = { row: 0, col: 2, columns: 3 };

    const fills: { style: string; x: number; y: number; w: number; h: number }[] = [];
    fake2d.fillRect.mockImplementation((x: number, y: number, w: number, h: number) => {
      fills.push({ style: String(fake2d.fillStyle), x, y, w, h });
    });
    const host = document.createElement('div');
    const canvasRenderer = new TerminalCanvas2dRenderer(host);
    canvasRenderer.resize(200, 60, 1);
    canvasRenderer.render(
      screen,
      metrics,
      renderTheme,
      selection,
      search,
      undefined,
      undefined,
      preedit,
    );
    expect(fills).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          style: '#00f',
          x: 6 * metrics.cellWidth,
          w: 2 * metrics.cellWidth,
        }),
        expect.objectContaining({
          style: 'rgba(255, 213, 79, 0.32)',
          x: 6 * metrics.cellWidth,
          w: 2 * metrics.cellWidth,
        }),
        expect.objectContaining({
          style: 'rgba(255, 152, 0, 0.55)',
          x: 6 * metrics.cellWidth,
          w: 2 * metrics.cellWidth,
        }),
      ]),
    );
    expect(
      fills.some(
        (fill) =>
          (fill.style === '#00f' || fill.style.startsWith('rgba(')) &&
          fill.x === 3 * metrics.cellWidth,
      ),
    ).toBe(false);
    canvasRenderer.dispose();

    const webglHost = document.createElement('div');
    const webglRenderer = new TerminalWebglRenderer(webglHost, () => {});
    webglRenderer.resize(200, 60, 1);
    fakeGl!.bufferData.mockClear();
    webglRenderer.render(
      screen,
      metrics,
      renderTheme,
      selection,
      search,
      undefined,
      undefined,
      preedit,
    );
    const quads = solidQuads(fakeGl!);
    const hasOverlayQuad = (x: number, r: number, g: number, b: number, a: number): boolean =>
      quads.some(
        (quad) =>
          Math.abs(quad.x - x) < 0.001 &&
          Math.abs(quad.w - 2 * metrics.cellWidth) < 0.001 &&
          Math.abs(quad.r - r) < 0.001 &&
          Math.abs(quad.g - g) < 0.001 &&
          Math.abs(quad.b - b) < 0.001 &&
          Math.abs(quad.a - a) < 0.001,
      );
    expect(hasOverlayQuad(6 * metrics.cellWidth, 0, 0, 1, 1)).toBe(true);
    expect(hasOverlayQuad(3 * metrics.cellWidth, 0, 0, 1, 1)).toBe(false);
    expect(hasOverlayQuad(6 * metrics.cellWidth, 1, 213 / 255, 79 / 255, 0.32)).toBe(true);
    expect(hasOverlayQuad(6 * metrics.cellWidth, 1, 152 / 255, 0, 0.55)).toBe(true);
    webglRenderer.dispose();
  });

  it('keeps selection and search overlays off fixed geometric glyph columns during preedit', () => {
    const metrics = {
      cellWidth: 8,
      cellHeight: 15,
      baseline: 12,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 13,
      dpr: 1,
      ligatures: true,
    };
    const screen = makeTextScreen('ab c', 1, 6, { rowSelection: { start: 1, end: 3 } });
    const row = screen.rowsData[0];
    row.cells[2] = { ...row.cells[2], text: '┃', selected: true };
    row.cells[3] = { ...row.cells[3], selected: true };
    const selection = { start: { row: 0, col: 0 }, end: { row: 0, col: 1 } };
    const match = { start: { row: 0, col: 0 }, end: { row: 0, col: 3 } };
    const search = { matches: [match], current: match };
    const preedit = { row: 0, col: 1, columns: 1 };

    const fills: { style: string; x: number; w: number }[] = [];
    fake2d.fillRect.mockImplementation((x: number, _y: number, w: number) => {
      fills.push({ style: String(fake2d.fillStyle), x, w });
    });
    const host = document.createElement('div');
    const canvasRenderer = new TerminalCanvas2dRenderer(host);
    canvasRenderer.resize(200, 60, 1);
    canvasRenderer.render(
      screen,
      metrics,
      renderTheme,
      selection,
      search,
      undefined,
      undefined,
      preedit,
    );
    const isOverlay = (style: string): boolean => style === '#00f' || style.startsWith('rgba(');
    const overlayFills = fills.filter((fill) => isOverlay(fill.style));
    expect(overlayFills).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ style: '#00f', x: 0, w: metrics.cellWidth }),
        expect.objectContaining({
          style: 'rgba(255, 213, 79, 0.32)',
          x: 0,
          w: metrics.cellWidth,
        }),
        expect.objectContaining({
          style: 'rgba(255, 152, 0, 0.55)',
          x: 4 * metrics.cellWidth,
          w: metrics.cellWidth,
        }),
      ]),
    );
    expect(
      overlayFills.some(
        (fill) =>
          [1, 2, 3].includes(fill.x / metrics.cellWidth) || fill.w === 2 * metrics.cellWidth,
      ),
    ).toBe(false);
    canvasRenderer.dispose();

    const webglHost = document.createElement('div');
    const webglRenderer = new TerminalWebglRenderer(webglHost, () => {});
    webglRenderer.resize(200, 60, 1);
    fakeGl!.bufferData.mockClear();
    webglRenderer.render(
      screen,
      metrics,
      renderTheme,
      selection,
      search,
      undefined,
      undefined,
      preedit,
    );
    const quads = solidQuads(fakeGl!);
    const hasOverlayQuad = (
      x: number,
      r: number,
      g: number,
      b: number,
      a: number,
      width = metrics.cellWidth,
    ): boolean =>
      quads.some(
        (quad) =>
          Math.abs(quad.x - x) < 0.001 &&
          Math.abs(quad.w - width) < 0.001 &&
          Math.abs(quad.r - r) < 0.001 &&
          Math.abs(quad.g - g) < 0.001 &&
          Math.abs(quad.b - b) < 0.001 &&
          Math.abs(quad.a - a) < 0.001,
      );
    expect(hasOverlayQuad(0, 0, 0, 1, 1)).toBe(true);
    expect(hasOverlayQuad(0, 1, 213 / 255, 79 / 255, 0.32)).toBe(true);
    expect(hasOverlayQuad(4 * metrics.cellWidth, 1, 152 / 255, 0, 0.55)).toBe(true);
    for (const col of [1, 2, 3]) {
      const x = col * metrics.cellWidth;
      expect(hasOverlayQuad(x, 0, 0, 1, 1)).toBe(false);
      expect(hasOverlayQuad(x, 1, 213 / 255, 79 / 255, 0.32)).toBe(false);
      expect(hasOverlayQuad(x, 1, 152 / 255, 0, 0.55)).toBe(false);
    }
    expect(hasOverlayQuad(0, 0, 0, 1, 1, 2 * metrics.cellWidth)).toBe(false);
    webglRenderer.dispose();
  });

  it('Canvas2D groups ligature runs, styles cells and draws cursor', () => {
    const host = document.createElement('div');
    const renderer = new TerminalCanvas2dRenderer(host);
    const screen = new TerminalScreen();
    screen.applyFrame(makeFrame());
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      2,
    );
    renderer.resize(400, 200, 2);
    renderer.render(screen, metrics, {
      background: '#000',
      foreground: '#fff',
      cursor: '#ff0',
      selection: '#00f',
    });
    const drawn = fake2d.fillText.mock.calls.map((call) => call[0]);
    expect(drawn).toContain('=>');
    expect(drawn).toContain('中');
    expect(drawn).toContain('😀');
    expect(fake2d.fillRect.mock.calls.length).toBeGreaterThan(0);
    expect(fake2d.font).toContain('13px');

    fake2d.fillText.mockClear();
    renderer.render(
      screen,
      { ...metrics, ligatures: false },
      { background: '#000', foreground: '#fff', cursor: '#ff0', selection: '#00f' },
    );
    const separate = fake2d.fillText.mock.calls.map((call) => call[0]);
    expect(separate).toContain('=');
    expect(separate).toContain('>');
    renderer.dispose();
    expect(host.querySelector('canvas')).toBeNull();
  });

  it('WebGL2 renderer uses shaping atlas + GL draw batches and reports context loss', () => {
    const host = document.createElement('div');
    const onLost = vi.fn();
    const renderer = new TerminalWebglRenderer(host, onLost);
    const screen = new TerminalScreen();
    screen.applyFrame(makeFrame());
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    renderer.resize(320, 160, 1);
    renderer.render(screen, metrics, {
      background: '#000',
      foreground: '#fff',
      cursor: '#ff0',
      selection: '#00f',
    });
    expect(fake2d.fillText).toHaveBeenCalled();
    const runCall = fake2d.fillText.mock.calls.find((call) => call[0] === '=>');
    expect(runCall).toBeDefined();
    expect(runCall?.[1]).toBeCloseTo(1 / metrics.glyphScaleX, 6);
    expect(fake2d.setTransform).toHaveBeenCalledWith(metrics.glyphScaleX, 0, 0, 1, 0, 0);
    const gl = fakeGl!;
    expect(gl.texParameteri).toHaveBeenCalledWith(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    expect(gl.texParameteri).toHaveBeenCalledWith(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    expect(gl.drawArrays.mock.calls.length).toBeGreaterThanOrEqual(2);
    const atlasTexts = fake2d.fillText.mock.calls.map((call) => call[0]);
    expect(atlasTexts).toContain('=>');
    // 文本图集使用局部 texSubImage2D 上传新增 tile，不再整张 canvas 重传 16 MiB。
    expect(fakeGl?.texSubImage2D.mock.calls.length).toBeGreaterThan(0);
    expect(
      fakeGl?.texImage2D.mock.calls.every(
        (call) => !(call[call.length - 1] instanceof HTMLCanvasElement),
      ),
    ).toBe(true);
    expect(host.querySelector('canvas')?.getAttribute('data-renderer')).toBe('webgl2');
    host.querySelector('canvas')?.dispatchEvent(new Event('webglcontextlost'));
    expect(onLost).toHaveBeenCalledTimes(1);
    host.querySelector('canvas')?.dispatchEvent(new Event('webglcontextrestored'));
    expect(onLost).toHaveBeenCalledTimes(1);
    renderer.dispose();
  });

  it('WebGL2 atlas reuses cached tiles across frames and uploads only new tiles', () => {
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    const screen = new TerminalScreen();
    screen.applyFrame(makeFrame());
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    renderer.resize(320, 160, 1);
    const theme = {
      background: '#000',
      foreground: '#fff',
      cursor: '#ff0',
      selection: '#00f',
    };
    fake2d.fillText.mockClear();
    fakeGl!.texSubImage2D.mockClear();
    renderer.render(screen, metrics, theme);
    const firstUploads = fakeGl!.texSubImage2D.mock.calls.length;
    const firstDraws = fake2d.fillText.mock.calls.length;
    expect(firstUploads).toBeGreaterThan(0);
    expect(firstDraws).toBeGreaterThan(0);

    fake2d.fillText.mockClear();
    fakeGl!.texSubImage2D.mockClear();
    renderer.render(screen, metrics, theme);
    expect(fake2d.fillText).not.toHaveBeenCalled();
    expect(fakeGl!.texSubImage2D).not.toHaveBeenCalled();

    // 新增一行文本只上传新 run 的 tile。
    const next = makeFrame();
    next.rowsData = [
      ...next.rowsData,
      {
        y: 2,
        dirty: true,
        cells: Array.from({ length: 4 }, (_, index) => ({
          text: 'new!'[index] ?? '',
          flags: 0,
          fg: { r: 255, g: 255, b: 255 },
          bg: { r: 0, g: 0, b: 0 },
          selected: false,
        })),
      },
    ];
    next.rows = 3;
    next.full = false;
    screen.applyFrame(next);
    renderer.render(screen, metrics, theme);
    expect(fake2d.fillText).toHaveBeenCalled();
    expect(fakeGl!.texSubImage2D).toHaveBeenCalled();
    renderer.dispose();
  });

  it('WebGL2 preserves color emoji via texture-mode batch instead of alpha-tinting them into solid blocks', () => {
    const fg = { r: 10, g: 20, b: 30 };
    const frame = makeFrame();
    frame.cols = 4;
    frame.rows = 1;
    frame.cursor = { ...frame.cursor, visible: false };
    frame.rowsData = [
      {
        y: 0,
        dirty: true,
        cells: ['A', '➡️', '', 'B'].map((text) => ({
          text,
          flags: 0,
          fg,
          bg: { r: 0, g: 0, b: 0 },
          selected: false,
        })),
      },
    ];
    const screen = new TerminalScreen();
    screen.applyFrame(frame);
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    const fillText = fake2d.fillText;
    fake2d.getImageData.mockImplementation(
      (_x: number, _y: number, width: number, height: number) => {
        const data = new Uint8ClampedArray(width * height * 4);
        const last = fillText.mock.calls.at(-1)?.[0];
        if (typeof last === 'string' && last.includes('➡')) {
          data[0] = 85;
          data[1] = 155;
          data[2] = 240;
          data[3] = 255;
        }
        return { width, height, data };
      },
    );

    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    renderer.resize(200, 100, 1);
    fakeGl!.uniform1i.mockClear();
    fakeGl!.bufferData.mockClear();
    renderer.render(screen, metrics, renderTheme);

    const batches = fakeGl!.bufferData.mock.calls
      .map((call) => call[1])
      .filter((value): value is Float32Array => value instanceof Float32Array);
    const modes = fakeGl!.uniform1i.mock.calls.slice(1).map((call) => call[1]);
    expect(batches.length).toBe(modes.length);
    const colorBatchIndex = batches.findIndex((vertices) => {
      for (let offset = 0; offset + 7 < vertices.length; offset += 8) {
        const r = vertices[offset + 4];
        const g = vertices[offset + 5];
        const b = vertices[offset + 6];
        const hasUv = vertices[offset + 2] !== 0 || vertices[offset + 3] !== 0;
        if (hasUv && r === 1 && g === 1 && b === 1) {
          return true;
        }
      }
      return false;
    });
    expect(colorBatchIndex).toBeGreaterThanOrEqual(0);
    expect(modes[colorBatchIndex]).toBe(2);

    const normalTextBatch = batches.find((vertices) => {
      for (let offset = 0; offset + 7 < vertices.length; offset += 8) {
        if (
          Math.abs(vertices[offset + 4] - 10 / 255) < 0.001 &&
          Math.abs(vertices[offset + 5] - 20 / 255) < 0.001 &&
          Math.abs(vertices[offset + 6] - 30 / 255) < 0.001
        ) {
          return true;
        }
      }
      return false;
    });
    expect(normalTextBatch).toBeDefined();
    renderer.dispose();
  });

  it.each([
    ['black', 0],
    ['light gray', 240],
  ])('WebGL2 treats equal-channel %s emoji pixels as color tiles', (_name, channel) => {
    const fg = { r: 10, g: 20, b: 30 };
    const frame = makeFrame();
    frame.cols = 2;
    frame.rows = 1;
    frame.cursor = { ...frame.cursor, visible: false };
    frame.rowsData = [
      {
        y: 0,
        dirty: true,
        cells: [
          {
            text: '🖤',
            flags: 0,
            fg,
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
          {
            text: '',
            flags: 0,
            fg,
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
        ],
      },
    ];
    const screen = new TerminalScreen();
    screen.applyFrame(frame);
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    const fillText = fake2d.fillText;
    fake2d.getImageData.mockImplementation(
      (_x: number, _y: number, width: number, height: number) => {
        const data = new Uint8ClampedArray(width * height * 4);
        const last = fillText.mock.calls.at(-1)?.[0];
        if (typeof last === 'string' && last.includes('🖤')) {
          data[0] = channel;
          data[1] = channel;
          data[2] = channel;
          data[3] = 255;
        }
        return { width, height, data };
      },
    );

    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    renderer.resize(200, 100, 1);
    fakeGl!.uniform1i.mockClear();
    fakeGl!.bufferData.mockClear();
    renderer.render(screen, metrics, renderTheme);

    const batches = fakeGl!.bufferData.mock.calls
      .map((call) => call[1])
      .filter((value): value is Float32Array => value instanceof Float32Array);
    const modes = fakeGl!.uniform1i.mock.calls.slice(1).map((call) => call[1]);
    expect(batches.length).toBe(modes.length);
    const colorBatchIndex = batches.findIndex((vertices) => {
      for (let offset = 0; offset + 7 < vertices.length; offset += 8) {
        const r = vertices[offset + 4];
        const g = vertices[offset + 5];
        const b = vertices[offset + 6];
        const hasUv = vertices[offset + 2] !== 0 || vertices[offset + 3] !== 0;
        if (hasUv && r === 1 && g === 1 && b === 1) {
          return true;
        }
      }
      return false;
    });
    expect(colorBatchIndex).toBeGreaterThanOrEqual(0);
    expect(modes[colorBatchIndex]).toBe(2);
    renderer.dispose();
  });

  it('Canvas2D draws images by layer and z with source clipping and caches bitmaps', () => {
    const host = document.createElement('div');
    const renderer = new TerminalCanvas2dRenderer(host);
    const screen = new TerminalScreen();
    const frame = makeFrame();
    frame.images = [
      makePlacement({ imageId: 9, imageGeneration: 5, layer: 2, sourceX: 2, sourceWidth: 2 }),
      makePlacement({ imageId: 9, imageGeneration: 5, layer: 0, sourceX: 1, sourceWidth: 3 }),
      makePlacement({ imageId: 10, imageGeneration: 6, layer: 1, z: 5, sourceX: 4 }),
      makePlacement({ imageId: 10, imageGeneration: 6, layer: 1, z: -2, sourceX: 3 }),
    ];
    screen.applyFrame(frame);
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      2,
    );
    const resources = new Map<number, TerminalImageResource>([
      [9, makeImageResource({ imageId: 9, generation: 5, width: 8, height: 8 })],
      [10, makeImageResource({ imageId: 10, generation: 6, width: 8, height: 8 })],
    ]);
    renderer.resize(400, 200, 2);
    fake2d.putImageData.mockClear();
    fake2d.drawImage.mockClear();
    fake2d.fillText.mockClear();
    fake2d.fillRect.mockClear();

    renderer.render(screen, metrics, renderTheme, null, null, resources);

    expect(fake2d.putImageData).toHaveBeenCalledTimes(2);
    const drawCalls = fake2d.drawImage.mock.calls;
    expect(drawCalls).toHaveLength(4);
    expect(drawCalls.map((call) => [call[1], call[2], call[3], call[4]])).toEqual([
      [1, 0, 3, 4],
      [3, 0, 4, 4],
      [4, 0, 4, 4],
      [2, 0, 2, 4],
    ]);
    const scaleX = metrics.cellWidth / Math.round(metrics.cellWidth);
    const scaleY = metrics.cellHeight / Math.round(metrics.cellHeight);
    expect(drawCalls[0][7]).toBeCloseTo(16 * scaleX);
    expect(drawCalls[0][8]).toBeCloseTo(16 * scaleY);

    const fillRectOrder = fake2d.fillRect.mock.invocationCallOrder;
    const fillTextOrder = fake2d.fillText.mock.invocationCallOrder;
    const drawOrder = fake2d.drawImage.mock.invocationCallOrder;
    expect(drawOrder[0]).toBeGreaterThan(fillRectOrder[0]);
    expect(drawOrder[3]).toBeGreaterThan(drawOrder[2]);
    expect(drawOrder[1]).toBeLessThan(fillTextOrder[0]);
    expect(drawOrder[2]).toBeLessThan(fillTextOrder[0]);
    expect(drawOrder[3]).toBeGreaterThan(fillTextOrder[0]);
    expect(drawOrder[3]).toBeLessThan(fillRectOrder[fillRectOrder.length - 1]);

    fake2d.putImageData.mockClear();
    fake2d.drawImage.mockClear();
    renderer.render(screen, metrics, renderTheme, null, null, resources);
    expect(fake2d.putImageData).not.toHaveBeenCalled();
    expect(fake2d.drawImage).toHaveBeenCalledTimes(4);

    const refreshed = new Map<number, TerminalImageResource>([
      [9, makeImageResource({ imageId: 9, generation: 7, width: 8, height: 8 })],
      [10, resources.get(10)!],
    ]);
    const updatedFrame = {
      ...frame,
      images: frame.images.map((placement) => ({
        ...placement,
        imageGeneration: placement.imageId === 9 ? 7 : placement.imageGeneration,
      })),
    };
    screen.applyFrame(updatedFrame);
    fake2d.putImageData.mockClear();
    renderer.render(screen, metrics, renderTheme, null, null, refreshed);
    expect(fake2d.putImageData).toHaveBeenCalledTimes(1);

    fake2d.drawImage.mockClear();
    renderer.render(screen, metrics, renderTheme, null, null, new Map());
    expect(fake2d.drawImage).not.toHaveBeenCalled();
    fake2d.putImageData.mockClear();
    renderer.render(screen, metrics, renderTheme, null, null, refreshed);
    expect(fake2d.putImageData).toHaveBeenCalledTimes(2);
    renderer.dispose();
  });

  it('WebGL2 uploads, reuses and releases image textures across layers', () => {
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    const screen = new TerminalScreen();
    const frame = makeFrame();
    frame.images = [
      makePlacement({ imageId: 9, imageGeneration: 5, layer: 2, sourceX: 2 }),
      makePlacement({ imageId: 9, imageGeneration: 5, layer: 0, sourceX: 1 }),
      makePlacement({ imageId: 9, imageGeneration: 5, layer: 1, sourceX: 3 }),
    ];
    screen.applyFrame(frame);
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    const resource = makeImageResource({ imageId: 9, generation: 5, width: 4, height: 4 });
    const images = new Map<number, TerminalImageResource>([[9, resource]]);
    renderer.resize(320, 160, 1);
    fakeGl!.texImage2D.mockClear();
    fakeGl!.uniform1i.mockClear();
    fakeGl!.drawArrays.mockClear();
    fakeGl!.deleteTexture.mockClear();
    fakeGl!.createTexture.mockClear();

    renderer.render(screen, metrics, renderTheme, null, null, images);

    const uploadCall = fakeGl!.texImage2D.mock.calls.find((call) => call[8] === resource.rgba);
    expect(uploadCall).toBeDefined();
    expect(uploadCall?.[3]).toBe(4);
    expect(uploadCall?.[4]).toBe(4);
    expect(fakeGl!.uniform1i.mock.calls.slice(1).map((call) => call[1])).toEqual([
      2, 0, 2, 1, 2, 0,
    ]);
    expect(fakeGl!.drawArrays).toHaveBeenCalledTimes(6);

    fakeGl!.createTexture.mockClear();
    fakeGl!.texImage2D.mockClear();
    fakeGl!.deleteTexture.mockClear();
    renderer.render(screen, metrics, renderTheme, null, null, images);
    expect(fakeGl!.createTexture).not.toHaveBeenCalled();
    expect(fakeGl!.texImage2D.mock.calls.some((call) => call[8] === resource.rgba)).toBe(false);
    expect(fakeGl!.deleteTexture).not.toHaveBeenCalled();

    const refreshed = makeImageResource({ imageId: 9, generation: 6, width: 4, height: 4 });
    const updatedFrame = {
      ...frame,
      images: frame.images.map((placement) => ({ ...placement, imageGeneration: 6 })),
    };
    screen.applyFrame(updatedFrame);
    fakeGl!.texImage2D.mockClear();
    fakeGl!.deleteTexture.mockClear();
    renderer.render(
      screen,
      metrics,
      renderTheme,
      null,
      null,
      new Map<number, TerminalImageResource>([[9, refreshed]]),
    );
    expect(fakeGl!.deleteTexture).toHaveBeenCalledTimes(1);
    expect(fakeGl!.texImage2D.mock.calls.some((call) => call[8] === refreshed.rgba)).toBe(true);

    const cleared = { ...updatedFrame, images: [] };
    screen.applyFrame(cleared);
    fakeGl!.deleteTexture.mockClear();
    fakeGl!.drawArrays.mockClear();
    renderer.render(
      screen,
      metrics,
      renderTheme,
      null,
      null,
      new Map<number, TerminalImageResource>([[9, refreshed]]),
    );
    expect(fakeGl!.deleteTexture).toHaveBeenCalledTimes(1);
    expect(fakeGl!.drawArrays).toHaveBeenCalledTimes(3);
    renderer.dispose();
  });

  it('scales Kitty placements against the rounded backend cell metrics', () => {
    const metrics = {
      cellWidth: 14,
      cellHeight: 30,
      baseline: 25,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 24,
      dpr: 1,
      ligatures: true,
    };
    const rect = computeImagePlacementRect(
      makePlacement({
        viewportCol: 1,
        viewportRow: 1,
        cellOffsetX: 7,
        cellOffsetY: 15,
        pixelWidth: 14,
        pixelHeight: 30,
      }),
      metrics,
    );
    expect(rect).toEqual({ x: 21, y: 45, width: 14, height: 30 });

    // 非整数真实度量以 round(metrics) 为后端单元格：7.6→8、15.4→15。
    const fractional = computeImagePlacementRect(
      makePlacement({ pixelWidth: 8, pixelHeight: 15, cellOffsetX: 4, cellOffsetY: 5 }),
      { ...metrics, cellWidth: 7.6, cellHeight: 15.4 },
    );
    expect(fractional.x).toBeCloseTo(3.8);
    expect(fractional.y).toBeCloseTo(5.1333333);
    expect(fractional.width).toBeCloseTo(7.6);
    expect(fractional.height).toBeCloseTo(15.4);
  });

  it('draws inverse cells with swapped background and foreground', () => {
    const frame = makeFrame();
    frame.cols = 2;
    frame.rows = 1;
    frame.rowsData = [
      {
        y: 0,
        dirty: true,
        cells: [
          {
            text: 'A',
            flags: CELL_FLAG_INVERSE,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
          {
            text: 'B',
            flags: 0,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 0, g: 0, b: 0 },
            selected: false,
          },
        ],
      },
    ];
    const screen = new TerminalScreen();
    screen.applyFrame(frame);
    const bgRuns = buildBackgroundRuns(screen.rowsData[0].cells);
    expect(bgRuns[0].bg).toEqual({ r: 255, g: 255, b: 255 });
    expect(bgRuns[1].bg).toEqual({ r: 0, g: 0, b: 0 });

    const host = document.createElement('div');
    const renderer = new TerminalCanvas2dRenderer(host);
    const fills: { style: string; x: number }[] = [];
    const textStyles: string[] = [];
    fake2d.fillRect.mockImplementation((x) => {
      fills.push({ style: String(fake2d.fillStyle), x });
    });
    fake2d.fillText.mockImplementation(() => {
      textStyles.push(String(fake2d.fillStyle));
    });
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    renderer.resize(200, 100, 1);
    renderer.render(screen, metrics, renderTheme);
    expect(fills.some((fill) => fill.x === 0 && fill.style === 'rgb(255, 255, 255)')).toBe(true);
    expect(textStyles).toContain('rgb(0, 0, 0)');
    expect(textStyles).toContain('rgb(255, 255, 255)');
    renderer.dispose();
  });

  it('splits ultra-wide same-style text runs to stay within the WebGL atlas tile limit', () => {
    const cols = 300;
    const frame = makeFrame();
    frame.cols = cols;
    frame.rows = 1;
    frame.rowsData = [
      {
        y: 0,
        dirty: true,
        cells: Array.from({ length: cols }, () => ({
          text: 'W',
          flags: 0,
          fg: { r: 255, g: 255, b: 255 },
          bg: { r: 0, g: 0, b: 0 },
          selected: false,
        })),
      },
    ];
    const screen = new TerminalScreen();
    screen.applyFrame(frame);
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    renderer.resize(3000, 100, 1);
    fake2d.fillText.mockClear();
    renderer.render(screen, metrics, renderTheme);
    const drawn = fake2d.fillText.mock.calls.map((call) => String(call[0]));
    expect(drawn.length).toBeGreaterThanOrEqual(2);
    expect(drawn.join('')).toBe('W'.repeat(cols));
    renderer.dispose();
  });

  it('buildTextRuns splits cells whose faint, overline or underline color differs', () => {
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    const cell = (
      text: string,
      flags = 0,
      underlineColor?: { r: number; g: number; b: number },
    ) => ({
      text,
      flags,
      fg: { r: 255, g: 255, b: 255 },
      bg: { r: 0, g: 0, b: 0 },
      underlineColor,
      selected: false,
    });
    const underline = 1 << CELL_UNDERLINE_SHIFT;
    const runs = buildTextRuns(
      [
        cell('A'),
        cell('B', CELL_FLAG_OVERLINE),
        cell('C'),
        cell('D', CELL_FLAG_FAINT),
        cell('E', underline, { r: 1, g: 2, b: 3 }),
        cell('F', underline, { r: 4, g: 5, b: 6 }),
      ],
      metrics,
      true,
    );
    expect(runs.map((run) => run.text)).toEqual(['A', 'B', 'C', 'D', 'E', 'F']);
  });

  it('reads selection color from --editor-selection token and preserves alpha', () => {
    const spy = vi.spyOn(window, 'getComputedStyle').mockReturnValue({
      getPropertyValue: (name: string) =>
        name === '--editor-selection' ? 'rgba(37, 99, 235, 0.18)' : '',
    } as CSSStyleDeclaration);
    try {
      const theme = readTerminalRenderTheme();
      expect(theme.selection).toBe('rgba(37, 99, 235, 0.18)');
      expect(parseCssColorWithAlpha(theme.selection)).toEqual({
        rgb: { r: 37, g: 99, b: 235 },
        alpha: 0.18,
      });
    } finally {
      spy.mockRestore();
    }
  });

  it('preserves selection alpha in both Canvas2D and WebGL2 render paths', () => {
    const frame = makeFrame();
    frame.rowsData[0].cells[0].selected = false;
    const screen = new TerminalScreen();
    screen.applyFrame(frame);
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    const rgbaTheme = {
      ...renderTheme,
      selection: 'rgba(37, 99, 235, 0.18)',
    };
    const selection = { start: { col: 0, row: 0 }, end: { col: 1, row: 0 } };

    const host = document.createElement('div');
    const canvasRenderer = new TerminalCanvas2dRenderer(host);
    const fillStyles: string[] = [];
    fake2d.fillRect.mockImplementation(() => {
      fillStyles.push(String(fake2d.fillStyle));
    });
    canvasRenderer.resize(200, 100, 1);
    canvasRenderer.render(screen, metrics, rgbaTheme, selection);
    expect(fillStyles).toContain('rgba(37, 99, 235, 0.18)');
    canvasRenderer.dispose();

    const webglHost = document.createElement('div');
    const webglRenderer = new TerminalWebglRenderer(webglHost, () => {});
    webglRenderer.resize(200, 100, 1);
    fakeGl!.bufferData.mockClear();
    webglRenderer.render(screen, metrics, rgbaTheme, selection);
    const hasSelectionColor = fakeGl!.bufferData.mock.calls.some((call) => {
      const vertices = call[1];
      if (!(vertices instanceof Float32Array)) {
        return false;
      }
      for (let offset = 0; offset + 7 < vertices.length; offset += 8) {
        const r = vertices[offset + 4];
        const g = vertices[offset + 5];
        const b = vertices[offset + 6];
        const a = vertices[offset + 7];
        if (
          Math.abs(r - 37 / 255) < 0.001 &&
          Math.abs(g - 99 / 255) < 0.001 &&
          Math.abs(b - 235 / 255) < 0.001 &&
          Math.abs(a - 0.18) < 0.001
        ) {
          return true;
        }
      }
      return false;
    });
    expect(hasSelectionColor).toBe(true);
    webglRenderer.dispose();
  });

  it('buildTextRuns does not stretch runs over trailing or wide-tail empty cells', () => {
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      1,
    );
    const cell = (text: string) => ({
      text,
      flags: 0,
      fg: { r: 255, g: 255, b: 255 },
      bg: { r: 0, g: 0, b: 0 },
      selected: false,
    });
    const runs = buildTextRuns([cell('A'), cell(''), cell(''), cell('B')], metrics, true);
    expect(runs).toHaveLength(2);
    expect(runs[0]).toMatchObject({ x: 0, columns: 1, text: 'A' });
    expect(runs[1]).toMatchObject({ x: 3, columns: 1, text: 'B' });

    const emojiRuns = buildTextRuns([cell('A'), cell('➡️'), cell('B')], metrics, true);
    expect(emojiRuns.map((run) => run.text)).toEqual(['A', '➡️', 'B']);
  });

  it('renders box drawing glyphs as contiguous integer-pixel geometry', () => {
    // 独立真值：9×18 设备像素网格下 heavy 线宽 4px（与 PowerShell 4px 实色竖杠一致），
    // light 线宽 2px；相邻行的 `┃` 上下无缝，`╹`（heavy up）占上半格作为底端帽。
    expect(boxDrawingRects('┃', 0, 0, 9, 18)).toEqual([{ x: 3, y: 0, w: 4, h: 18, alpha: 1 }]);
    expect(boxDrawingRects('┃', 0, 18, 9, 18)).toEqual([{ x: 3, y: 18, w: 4, h: 18, alpha: 1 }]);
    expect(boxDrawingRects('╹', 0, 0, 9, 18)).toEqual([{ x: 3, y: 0, w: 4, h: 9, alpha: 1 }]);
    expect(boxDrawingRects('─', 0, 0, 9, 18)).toEqual([{ x: 0, y: 8, w: 9, h: 2, alpha: 1 }]);
    expect(boxDrawingRects('│', 0, 0, 9, 18)).toEqual([{ x: 4, y: 0, w: 2, h: 18, alpha: 1 }]);
    expect(boxDrawingRects('╴', 0, 0, 9, 18)).toEqual([{ x: 0, y: 8, w: 5, h: 2, alpha: 1 }]);
    // 未列入 ARMS 的双线等字符回退字体；几何判定须与几何矩形是否可产出保持一致。
    expect(isGeometricGlyphText('┃')).toBe(true);
    expect(isGeometricGlyphText('█')).toBe(true);
    expect(isGeometricGlyphText('═')).toBe(false);
    expect(boxDrawingRects('═', 0, 0, 9, 18)).toBeNull();

    const frame = makeFrame();
    frame.cols = 2;
    frame.rows = 2;
    frame.cursor = { ...frame.cursor, visible: false };
    frame.rowsData = [0, 1].map((y) => ({
      y,
      dirty: true,
      cells: ['┃', '╹'].map((text) => ({
        text,
        flags: 0,
        fg: { r: 118, g: 153, b: 254 },
        bg: { r: 8, g: 8, b: 8 },
        selected: false,
      })),
    }));
    const screen = new TerminalScreen();
    screen.applyFrame(frame);
    const metrics = {
      cellWidth: 9,
      cellHeight: 18,
      baseline: 14,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 15,
      dpr: 1,
      ligatures: true,
    };
    const host = document.createElement('div');
    const renderer = new TerminalCanvas2dRenderer(host);
    const fills: { style: string; x: number; y: number; w: number; h: number }[] = [];
    fake2d.fillRect.mockImplementation((x: number, y: number, w: number, h: number) => {
      fills.push({ style: String(fake2d.fillStyle), x, y, w, h });
    });
    fake2d.fillText.mockClear();
    renderer.resize(100, 100, 1);
    renderer.render(screen, metrics, renderTheme);
    expect(fake2d.fillText).not.toHaveBeenCalled();
    expect(fills).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          style: 'rgb(118, 153, 254)',
          x: 3,
          y: 0,
          w: 4,
          h: 18,
        }),
        expect.objectContaining({
          style: 'rgb(118, 153, 254)',
          x: 12,
          y: 18,
          w: 4,
          h: 9,
        }),
      ]),
    );
    renderer.dispose();
  });

  it('covers wide characters with a 2-cell cursor and redraws the glyph inverted', () => {
    const makeWideScreen = (cursorX: number, wideTail: boolean) => {
      const frame = makeFrame();
      frame.cols = 4;
      frame.rows = 1;
      frame.cursor = {
        ...frame.cursor,
        viewportX: cursorX,
        viewportY: 0,
        viewportHasValue: true,
        wideTail,
        visible: true,
        blinking: false,
        style: 'block',
      };
      frame.rowsData = [
        {
          y: 0,
          dirty: true,
          cells: ['A', '果', '', 'B'].map((text) => ({
            text,
            flags: 0,
            fg: { r: 255, g: 255, b: 255 },
            bg: { r: 10, g: 20, b: 30 },
            selected: false,
          })),
        },
      ];
      const screen = new TerminalScreen();
      screen.applyFrame(frame);
      return screen;
    };
    const metrics = {
      cellWidth: 9,
      cellHeight: 18,
      baseline: 14,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 15,
      dpr: 1,
      ligatures: true,
    };
    expect(
      resolveCursorSpan(
        makeWideScreen(1, false).rowsData[0].cells,
        makeWideScreen(1, false).cursor,
      ),
    ).toMatchObject({ col: 1, columns: 2 });
    expect(
      resolveCursorSpan(makeWideScreen(2, true).rowsData[0].cells, makeWideScreen(2, true).cursor),
    ).toMatchObject({ col: 1, columns: 2 });

    // 宽 emoji（🚀 U+1F680 等）与区域指示符按 2 列处理，首格/尾格光标覆盖 2 格。
    expect(textColumns('🚀')).toBe(2);
    expect(textColumns('🇨🇳')).toBe(4);
    const emojiCells = ['A', '🚀', '', 'B'].map((text) => ({
      text,
      flags: 0,
      fg: { r: 255, g: 255, b: 255 },
      bg: { r: 0, g: 0, b: 0 },
      selected: false,
    }));
    const emojiCursor = makeWideScreen(1, false).cursor;
    expect(resolveCursorSpan(emojiCells, emojiCursor)).toMatchObject({ col: 1, columns: 2 });
    expect(
      resolveCursorSpan(emojiCells, { ...emojiCursor, viewportX: 2, wideTail: true }),
    ).toMatchObject({ col: 1, columns: 2 });

    for (const [cursorX, wideTail] of [
      [1, false],
      [2, true],
    ] as const) {
      const screen = makeWideScreen(cursorX, wideTail);
      const host = document.createElement('div');
      const renderer = new TerminalCanvas2dRenderer(host);
      const rects: { style: string; x: number; y: number; w: number; h: number; seq: number }[] =
        [];
      const texts: { text: string; style: string; seq: number }[] = [];
      let seq = 0;
      fake2d.fillRect.mockImplementation((x: number, y: number, w: number, h: number) => {
        rects.push({ style: String(fake2d.fillStyle), x, y, w, h, seq: seq++ });
      });
      fake2d.fillText.mockImplementation((text: string) => {
        texts.push({ text, style: String(fake2d.fillStyle), seq: seq++ });
      });
      renderer.resize(100, 100, 1);
      renderer.render(screen, metrics, renderTheme);
      const cursorRect = rects.find(
        (rect) =>
          rect.style === 'rgb(255, 255, 0)' &&
          rect.x === 9 &&
          rect.y === 0 &&
          rect.w === 18 &&
          rect.h === 18,
      );
      expect(cursorRect).toBeDefined();
      const invertedGlyph = texts.find(
        (entry) =>
          entry.text === '果' &&
          entry.style === 'rgb(10, 20, 30)' &&
          entry.seq > (cursorRect?.seq ?? Number.MAX_SAFE_INTEGER),
      );
      expect(invertedGlyph).toBeDefined();
      renderer.dispose();
    }
  });

  it('WebGL2 draws inverted wide cursor glyph after the 2-cell cursor block', () => {
    const frame = makeFrame();
    frame.cols = 4;
    frame.rows = 1;
    frame.cursor = {
      ...frame.cursor,
      viewportX: 1,
      viewportY: 0,
      viewportHasValue: true,
      wideTail: false,
      visible: true,
      blinking: false,
      style: 'block',
    };
    frame.rowsData = [
      {
        y: 0,
        dirty: true,
        cells: ['A', '果', '', 'B'].map((text) => ({
          text,
          flags: 0,
          fg: { r: 255, g: 255, b: 255 },
          bg: { r: 10, g: 20, b: 30 },
          selected: false,
        })),
      },
    ];
    const screen = new TerminalScreen();
    screen.applyFrame(frame);
    const metrics = {
      cellWidth: 9,
      cellHeight: 18,
      baseline: 14,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 15,
      dpr: 1,
      ligatures: true,
    };
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    renderer.resize(100, 100, 1);
    fakeGl!.bufferData.mockClear();
    fake2d.fillText.mockClear();
    renderer.render(screen, metrics, renderTheme);
    expect(fake2d.fillText.mock.calls.some((call) => call[0] === '果')).toBe(true);
    const batches = fakeGl!.bufferData.mock.calls
      .map((call) => call[1])
      .filter((value): value is Float32Array => value instanceof Float32Array);
    const cursorBatchIndex = batches.findIndex((vertices) =>
      Array.from({ length: vertices.length / 8 }, (_, vertex) => vertex * 8).some(
        (offset) =>
          Math.abs(vertices[offset + 4] - 1) < 0.001 &&
          Math.abs(vertices[offset + 5] - 1) < 0.001 &&
          Math.abs(vertices[offset + 6]) < 0.001 &&
          vertices[offset + 8] - vertices[offset] === 18,
      ),
    );
    expect(cursorBatchIndex).toBeGreaterThanOrEqual(0);
    const invertedBatch = batches
      .slice(cursorBatchIndex + 1)
      .find((vertices) =>
        Array.from({ length: vertices.length / 8 }, (_, vertex) => vertex * 8).some(
          (offset) =>
            Math.abs(vertices[offset + 4] - 10 / 255) < 0.001 &&
            Math.abs(vertices[offset + 5] - 20 / 255) < 0.001 &&
            Math.abs(vertices[offset + 6] - 30 / 255) < 0.001 &&
            (vertices[offset + 2] !== 0 || vertices[offset + 3] !== 0),
        ),
      );
    expect(invertedBatch).toBeDefined();
    renderer.dispose();
  });

  it('prepares cursor glyph tiles before rendering so atlas overflow cannot corrupt a frame', () => {
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    const metrics = {
      cellWidth: 9,
      cellHeight: 15,
      baseline: 12,
      glyphScaleX: 1,
      fontFamily: 'monospace',
      fontSize: 13,
      dpr: 1,
      ligatures: true,
    };
    renderer.resize(1600, 160, 1);

    // 120 行各用不同的 128 字符文本，生成 120 个缓存键不同的 1026×17 tile，
    // 逐行占满 2048 图集（最后一行位于 y=2023，行内剩余宽 1022px）。
    const fillFrame = makeFrame();
    fillFrame.cols = 128;
    fillFrame.rows = 120;
    fillFrame.cursor = { ...fillFrame.cursor, visible: false };
    fillFrame.rowsData = Array.from({ length: 120 }, (_, y) => {
      const rowText = `${String(y).padStart(3, '0')}${'A'.repeat(125)}`;
      return {
        y,
        dirty: true,
        cells: Array.from(rowText, (text) => ({
          text,
          flags: 0,
          fg: { r: 255, g: 255, b: 255 },
          bg: { r: 0, g: 0, b: 0 },
          selected: false,
        })),
      };
    });
    const fillScreen = new TerminalScreen();
    fillScreen.applyFrame(fillFrame);
    renderer.render(fillScreen, metrics, renderTheme);
    expect(fakeGl!.texSubImage2D).toHaveBeenCalledTimes(120);
    const lastFillUpload = fakeGl!.texSubImage2D.mock.calls.at(-1);
    expect(lastFillUpload?.[3]).toBe(2023);
    expect((lastFillUpload?.[6] as HTMLCanvasElement).width).toBe(1026);

    // 目标帧文本 run 宽 1018 可放进最后一行剩余 1022px；游标 'A' 单字 tile 宽 10 放不下，
    // 追加时触发图集重置。若游标 tile 未在 prepare 阶段预打包，重置会清掉本帧待上传文本 tile。
    const targetFrame = makeFrame();
    targetFrame.cols = 127;
    targetFrame.rows = 1;
    targetFrame.cursor = {
      ...targetFrame.cursor,
      viewportX: 0,
      viewportY: 0,
      viewportHasValue: true,
      wideTail: false,
      visible: true,
      blinking: false,
      style: 'block',
    };
    targetFrame.rowsData = [
      {
        y: 0,
        dirty: true,
        cells: Array.from({ length: 127 }, () => ({
          text: 'A',
          flags: 0,
          fg: { r: 255, g: 255, b: 255 },
          bg: { r: 0, g: 0, b: 0 },
          selected: false,
        })),
      },
    ];
    const targetScreen = new TerminalScreen();
    targetScreen.applyFrame(targetFrame);
    fakeGl!.texSubImage2D.mockClear();
    renderer.render(targetScreen, metrics, renderTheme);
    const uploadedWidths = fakeGl!.texSubImage2D.mock.calls.map(
      (call) => (call[6] as HTMLCanvasElement).width,
    );
    expect(uploadedWidths).toEqual([10, 1018]);
    expect(fakeGl!.texSubImage2D.mock.calls.map((call) => [call[2], call[3]])).toEqual([
      [0, 0],
      [10, 0],
    ]);
    renderer.dispose();
  });

  it('factory selects WebGL2 when available and falls back to Canvas2D', () => {
    const host = document.createElement('div');
    const preferred = createTerminalRenderer(host);
    expect(preferred.kind).toBe('webgl2');
    preferred.dispose();
    fakeGl = null;
    const fallback = createTerminalRenderer(host);
    expect(fallback.kind).toBe('canvas2d');
    fallback.dispose();
  });
});
