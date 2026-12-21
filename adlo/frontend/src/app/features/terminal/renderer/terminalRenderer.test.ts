import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import { TerminalScreen } from '../model/terminalScreen';
import { TerminalCanvas2dRenderer } from './terminalCanvas2dRenderer';
import { TerminalWebglRenderer } from './terminalWebglRenderer';
import { createTerminalRenderer } from './terminalRenderer';
import { measureTerminalMetrics } from './terminalFont';
import { buildTextRuns } from './terminalRendererTypes';
import type { TerminalRenderFrame } from '@shared/ipc/terminal-protocol';

class Fake2dContext {
  font = '';
  fillStyle = '';
  textBaseline = '';
  globalAlpha = 1;
  fillText = vi.fn();
  fillRect = vi.fn();
  clearRect = vi.fn();
  setTransform = vi.fn();
  save = vi.fn();
  restore = vi.fn();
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
    expect(host.querySelector('canvas')?.getAttribute('data-renderer')).toBe('webgl2');
    host.querySelector('canvas')?.dispatchEvent(new Event('webglcontextlost'));
    expect(onLost).toHaveBeenCalledTimes(1);
    renderer.dispose();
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
