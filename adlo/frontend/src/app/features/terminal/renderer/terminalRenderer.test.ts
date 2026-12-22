import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { TerminalScreen } from '../model/terminalScreen';
import { TerminalCanvas2dRenderer, parseCssColorWithAlpha } from './terminalCanvas2dRenderer';
import { TerminalWebglRenderer } from './terminalWebglRenderer';
import { createTerminalRenderer } from './terminalRenderer';
import { computeImagePlacementRect } from './terminalImageGeometry';
import { measureTerminalMetrics, readTerminalRenderTheme } from './terminalFont';
import { buildBackgroundRuns, buildTextRuns } from './terminalRendererTypes';
import {
  CELL_FLAG_FAINT,
  CELL_FLAG_INVERSE,
  CELL_FLAG_OVERLINE,
  CELL_UNDERLINE_SHIFT,
  type TerminalImagePlacement,
  type TerminalRenderFrame,
} from '@shared/ipc/terminal-protocol';
import type { TerminalImageResource } from '../model/terminalImageCache';

class Fake2dContext {
  font = '';
  fillStyle = '';
  textBaseline = '';
  globalAlpha = 1;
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
  setTransform = vi.fn();
  measureText = vi.fn((text: string) => ({ width: text.length * 8 }));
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
  readonly LINEAR = 0x2601;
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
  it('keeps measured fractional cell advance so glyph runs align with cursor grid', () => {
    fake2d.measureText = vi.fn(() => ({
      width: 7.6171875,
      fontBoundingBoxAscent: 12,
      fontBoundingBoxDescent: 3,
    })) as unknown as Fake2dContext['measureText'];
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      2,
    );
    expect(metrics.cellWidth).toBeCloseTo(7.6171875, 6);
    expect(metrics.cellHeight).toBe(15);
    expect(metrics.baseline).toBe(12);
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
      cellWidth: 7.6171875,
      cellHeight: 15,
      baseline: 12.5,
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
      cellWidth: 7.6171875,
      cellHeight: 15,
      baseline: 12.5,
      fontSize: 13,
      dpr,
      ligatures: true,
    };
    fake2d.fillText.mockClear();
    renderer.resize(329, 684, dpr);
    renderer.render(screen, metrics, renderTheme);
    expect(fake2d.fillText).toHaveBeenCalled();
    for (const call of fake2d.fillText.mock.calls) {
      const x = call[1] as number;
      const y = call[2] as number;
      expect(x * dpr).toBeCloseTo(Math.round(x * dpr), 6);
      expect(y * dpr).toBeCloseTo(Math.round(y * dpr), 6);
    }
    renderer.dispose();
  });

  it('WebGL2 aligns textured quad vertices to integer device pixels without stretching tiles', () => {
    const host = document.createElement('div');
    const renderer = new TerminalWebglRenderer(host, () => {});
    const screen = new TerminalScreen();
    screen.applyFrame(makeFrame());
    const dpr = 1.25;
    const metrics = {
      ...measureTerminalMetrics({ fontFamily: 'monospace', fontSize: 13, ligatures: true }, dpr),
      cellWidth: 7.6171875,
      cellHeight: 15,
      baseline: 12.5,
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
    expect(fakeGl?.drawArrays.mock.calls.length).toBeGreaterThanOrEqual(2);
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
