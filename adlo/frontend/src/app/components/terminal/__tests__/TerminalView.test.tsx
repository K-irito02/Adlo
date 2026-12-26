import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import type { ReactElement } from 'react';
import { render as rtlRender, fireEvent, act, cleanup } from '@testing-library/react';
import { TCopyProvider } from '@i18n/TCopyContext';
import { enUS } from '@i18n/en-US';
import { zhCN } from '@i18n/zh-CN';
import type { CopyDict, Locale } from '@i18n/types';
import { TerminalView } from '../TerminalView';
import type { TerminalTransport } from '@features/terminal/terminalTransport';
import type { TerminalRenderer } from '@features/terminal/renderer/terminalRendererTypes';
import type { TerminalCursor, TerminalRenderFrame } from '@shared/ipc/terminal-protocol';
import type { PtyControlEvent } from '@shared/ipc/pty';
import {
  measureTerminalMetrics,
  proposeTerminalGrid,
} from '@features/terminal/renderer/terminalFont';
import { resizeObservers } from '../../../../test-utils/resizeObserver';
import { resetTerminalPerf, snapshotTerminalPerf } from '@features/terminal/terminalPerfCounters';

function render(ui: ReactElement) {
  return rtlRender(ui, {
    wrapper: ({ children }) => (
      <TCopyProvider t={enUS} locale="en-US">
        {children}
      </TCopyProvider>
    ),
  });
}

function makeFrame(cols: number, rows: number, text: string): TerminalRenderFrame {
  return {
    sessionId: 's1',
    full: true,
    cols,
    rows,
    dirty: 2,
    cursor: {
      viewportX: 0,
      viewportY: 0,
      viewportHasValue: true,
      wideTail: false,
      visible: true,
      blinking: false,
      passwordInput: false,
      style: 'block',
    },
    colors: {
      background: { r: 0, g: 0, b: 0 },
      foreground: { r: 255, g: 255, b: 255 },
      cursor: { r: 255, g: 255, b: 0 },
      cursorHasValue: true,
      palette: Array.from({ length: 256 }, () => ({ r: 0, g: 0, b: 0 })),
    },
    rowsData: [
      {
        y: 0,
        dirty: true,
        cells: Array.from({ length: cols }, (_, index) => ({
          text: index < text.length ? text[index] : '',
          flags: 0,
          fg: { r: 255, g: 255, b: 255 },
          bg: { r: 0, g: 0, b: 0 },
          selected: false,
        })),
      },
    ],
    images: [],
    imagePlacementsGeneration: 0,
  };
}

function makeFrameWithLines(cols: number, rows: number, lines: string[]): TerminalRenderFrame {
  const base = makeFrame(cols, rows, '');
  base.rowsData = Array.from({ length: rows }, (_, y) => {
    const line = lines[y] ?? '';
    return {
      y,
      dirty: true,
      cells: Array.from({ length: cols }, (_, x) => ({
        text: line[x] ?? '',
        flags: 0,
        fg: { r: 255, g: 255, b: 255 },
        bg: { r: 0, g: 0, b: 0 },
        selected: false,
      })),
    };
  });
  return base;
}

function makeTransport() {
  let frameListener: ((frame: TerminalRenderFrame) => void) | null = null;
  let eventListener: ((event: PtyControlEvent) => void) | null = null;
  const transport: TerminalTransport = {
    subscribeFrames: vi.fn((listener) => {
      frameListener = listener;
      return () => {
        frameListener = null;
      };
    }),
    subscribeEvents: vi.fn((listener) => {
      eventListener = listener;
      return () => {
        eventListener = null;
      };
    }),
    resize: vi.fn(),
    sendKey: vi.fn(),
    sendMouse: vi.fn(),
    sendFocus: vi.fn(),
    scroll: vi.fn(),
    search: vi.fn(),
    setTheme: vi.fn(),
    sendText: vi.fn(),
    paste: vi.fn(),
    setVisibility: vi.fn(),
  };
  return {
    transport,
    emitFrame: (frame: TerminalRenderFrame) => frameListener?.(frame),
    emitEvent: (event: PtyControlEvent) => eventListener?.(event),
  };
}

function makeFakeRenderer(kind: TerminalRenderer['kind']) {
  const renders: Parameters<TerminalRenderer['render']>[0][] = [];
  const renderer: TerminalRenderer = {
    kind,
    resize: vi.fn(),
    render: vi.fn((screen) => {
      renders.push(screen);
    }),
    dispose: vi.fn(),
  };
  return { renderer, renders };
}

const rendererOptions = {
  createRenderer: vi.fn(() => makeFakeRenderer('webgl2').renderer),
};

function setHostSize(host: Element, width: number, height: number): void {
  Object.defineProperty(host, 'clientWidth', { configurable: true, value: width });
  Object.defineProperty(host, 'clientHeight', { configurable: true, value: height });
}

beforeEach(() => {
  vi.useFakeTimers();
  rendererOptions.createRenderer.mockClear();
  rendererOptions.createRenderer.mockImplementation(() => makeFakeRenderer('webgl2').renderer);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('TerminalView', () => {
  it('measures grid, requests resize per frame and renders continuous reflow frames', async () => {
    const { transport, emitFrame } = makeTransport();
    const onResize = vi.fn();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    const host = container.querySelector('[data-terminal-host]');
    expect(host).not.toBeNull();
    setHostSize(host as Element, 800, 400);
    act(() => {
      resizeObservers().forEach((observer) => observer.trigger());
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const expected = proposeTerminalGrid(800, 400, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    expect(onResize).toHaveBeenCalledWith(
      expected.cols,
      expected.rows,
      expect.any(Number),
      expect.any(Number),
    );
    expect(container.querySelector('[data-terminal-view]')?.getAttribute('data-renderer')).toBe(
      'webgl2',
    );

    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    renderMock.mockClear();

    emitFrame(makeFrame(expected.cols - 5, expected.rows - 1, 'INTERMEDIATE'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(renderMock).toHaveBeenCalled();
    const intermediate = renderMock.mock.calls.at(-1)?.[0] as { rowText: (y: number) => string };
    expect(intermediate.rowText(0)).toContain('INTERMEDIATE');

    renderMock.mockClear();
    emitFrame(makeFrame(expected.cols, expected.rows, 'FRESH'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(renderMock).toHaveBeenCalled();
    const drawn = renderMock.mock.calls.at(-1)?.[0] as { rowText: (y: number) => string };
    expect(drawn.rowText(0)).toContain('FRESH');
  });

  it('feeds image frames into the renderer cache and prunes or clears them with the session', async () => {
    const { transport, emitFrame, emitEvent } = makeTransport();
    const onResize = vi.fn();
    const view = (sessionId: string) => (
      <TerminalView
        sessionId={sessionId}
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />
    );
    const { container, rerender } = render(view('s1'));
    const host = container.querySelector('[data-terminal-host]') as Element;
    setHostSize(host, 800, 400);
    act(() => resizeObservers().forEach((observer) => observer.trigger()));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const expected = proposeTerminalGrid(800, 400, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    const placement: TerminalRenderFrame['images'][number] = {
      protocol: 0,
      imageId: 7,
      imageGeneration: 1,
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
      sourceWidth: 1,
      sourceHeight: 1,
      kittyPlacementId: 1,
      kittyKind: 2,
    };
    renderMock.mockClear();

    emitEvent({
      kind: 'image',
      sessionId: 's1',
      imageId: 7,
      generation: 1,
      width: 1,
      height: 1,
      format: 1,
      pixels: new Uint8Array([255, 0, 0, 255]),
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const firstImages = renderMock.mock.calls.at(-1)?.[5] as
      | ReadonlyMap<number, { generation: number }>
      | undefined;
    expect(firstImages?.get(7)?.generation).toBe(1);

    const frameWithImage = makeFrame(expected.cols, expected.rows, 'IMG');
    frameWithImage.images = [placement];
    emitFrame(frameWithImage);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const drawnCall = renderMock.mock.calls.at(-1);
    const drawnImages = drawnCall?.[5] as ReadonlyMap<number, { generation: number }> | undefined;
    expect(drawnImages?.get(7)?.generation).toBe(1);
    const drawnScreen = drawnCall?.[0] as { images: unknown[] };
    expect(drawnScreen.images).toHaveLength(1);

    renderMock.mockClear();
    emitFrame({ ...makeFrame(expected.cols, expected.rows, 'STALE'), sessionId: 's2' });
    emitEvent({
      kind: 'image',
      sessionId: 's2',
      imageId: 9,
      generation: 1,
      width: 1,
      height: 1,
      format: 1,
      pixels: new Uint8Array([0, 255, 0, 255]),
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(renderMock).not.toHaveBeenCalled();

    emitFrame(makeFrame(expected.cols, expected.rows, 'NO-IMAGE'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const pruned = renderMock.mock.calls.at(-1)?.[5] as
      | ReadonlyMap<number, { generation: number }>
      | undefined;
    expect(pruned?.has(7)).toBe(false);

    emitEvent({
      kind: 'image',
      sessionId: 's1',
      imageId: 7,
      generation: 2,
      width: 1,
      height: 1,
      format: 1,
      pixels: new Uint8Array([1, 2, 3, 255]),
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const refreshed = renderMock.mock.calls.at(-1)?.[5] as
      | ReadonlyMap<number, { generation: number }>
      | undefined;
    expect(refreshed?.get(7)?.generation).toBe(2);

    renderMock.mockClear();
    rerender(view('s2'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const cleared = renderMock.mock.calls.at(-1)?.[5] as
      | ReadonlyMap<number, { generation: number }>
      | undefined;
    expect(cleared?.size ?? 0).toBe(0);
  });

  it('blinks focused block cursor and shows static hollow cursor when unfocused', async () => {
    const { transport, emitFrame } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        isActive={false}
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    setHostSize(host, 800, 400);
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    const frame = makeFrameWithLines(80, 24, ['prompt']);
    frame.cursor = {
      ...frame.cursor,
      viewportX: 2,
      viewportY: 0,
      viewportHasValue: true,
      visible: true,
      blinking: true,
      style: 'block',
    };
    const lastCursor = () => renderMock.mock.calls.at(-1)?.[6] as TerminalCursor | undefined;

    emitFrame(frame);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    // 未聚焦：空心方块静态显示（即使仍在闪烁灭相位也可见）。
    expect(lastCursor()).toMatchObject({ visible: true, style: 'block-hollow' });

    // 聚焦：实心方块，600ms 后进入灭相位。
    renderMock.mockClear();
    await act(async () => {
      fireEvent.focus(input);
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(lastCursor()).toMatchObject({ visible: true, style: 'block' });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(600);
    });
    expect(lastCursor()).toMatchObject({ visible: false, style: 'block' });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(600);
    });
    expect(lastCursor()).toMatchObject({ visible: true, style: 'block' });

    // 失焦：回到静止空心方块，闪烁定时器停止。
    await act(async () => {
      fireEvent.blur(input);
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(lastCursor()).toMatchObject({ visible: true, style: 'block-hollow' });
    renderMock.mockClear();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1200);
    });
    expect(renderMock).not.toHaveBeenCalled();
  });

  it('records frame and draw counters for the active session and drops them on unmount', async () => {
    resetTerminalPerf();
    const { transport, emitFrame } = makeTransport();
    const onResize = vi.fn();
    const { container, unmount } = render(
      <TerminalView
        sessionId="s1"
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as Element;
    setHostSize(host, 800, 400);
    act(() => resizeObservers().forEach((observer) => observer.trigger()));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const expected = proposeTerminalGrid(800, 400, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    emitFrame(makeFrame(expected.cols, expected.rows, 'PERF'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const session = snapshotTerminalPerf().sessions.find((item) => item.sessionId === 's1');
    expect(session).toMatchObject({
      frameCount: 1,
      flushCount: 1,
      hidden: false,
      rendererKind: 'webgl2',
      cols: expected.cols,
      rows: expected.rows,
      viewportWidth: 800,
      viewportHeight: 400,
    });
    expect(session?.rendererResizeCount).toBeGreaterThanOrEqual(1);
    expect(session?.resizeRequestCount).toBeGreaterThanOrEqual(1);
    expect(session?.byteCount).toBeGreaterThanOrEqual(4);
    expect(session?.lastRenderAt).toBeGreaterThan(0);
    unmount();
    expect(snapshotTerminalPerf().sessions.some((item) => item.sessionId === 's1')).toBe(false);
  });

  it('records input, focus, composition and composing-skip counters for the session', async () => {
    resetTerminalPerf();
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        isActive={false}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    fireEvent.focus(input);
    fireEvent.keyDown(input, { key: 'a', code: 'KeyA' });
    fireEvent.compositionStart(input, { data: '' });
    fireEvent.compositionUpdate(input, { data: 'ni' });
    fireEvent.keyDown(input, { key: 'Enter', code: 'Enter' });
    fireEvent.compositionEnd(input, { data: '你' });
    fireEvent.blur(input);
    const session = snapshotTerminalPerf().sessions.find((item) => item.sessionId === 's1');
    expect(session).toMatchObject({
      inputKeyCount: 1,
      inputKeyChars: 1,
      inputTextCount: 1,
      inputTextChars: 1,
      inputComposingSkipCount: 1,
      focusGainCount: 1,
      focusLostCount: 1,
      compositionStartCount: 1,
      compositionUpdateCount: 1,
      compositionEndCount: 1,
    });
    expect(session?.lastInputAt).toBeGreaterThan(0);
  });

  it('focuses the active terminal input when the pane becomes active', () => {
    const { transport } = makeTransport();
    const { container, rerender } = render(
      <TerminalView
        sessionId="s1"
        isActive={false}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    expect(document.activeElement).not.toBe(input);
    rerender(
      <TerminalView
        sessionId="s1"
        isActive
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    expect(document.activeElement).toBe(input);
  });

  it('does not focus a hidden active pane', () => {
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        isActive
        hostVisible={false}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    expect(document.activeElement).not.toBe(input);
  });

  it('reports terminal focus only while active, visible, input-focused and window-focused', () => {
    const { transport } = makeTransport();
    const { container, rerender, unmount } = render(
      <TerminalView
        sessionId="s1"
        isActive
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    expect(document.activeElement).toBe(input);
    expect(transport.sendFocus).toHaveBeenLastCalledWith(true);

    act(() => {
      window.dispatchEvent(new Event('blur'));
    });
    expect(transport.sendFocus).toHaveBeenLastCalledWith(false);

    act(() => {
      window.dispatchEvent(new Event('focus'));
    });
    expect(transport.sendFocus).toHaveBeenLastCalledWith(true);

    rerender(
      <TerminalView
        sessionId="s1"
        isActive={false}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    expect(transport.sendFocus).toHaveBeenLastCalledWith(false);

    rerender(
      <TerminalView
        sessionId="s1"
        isActive
        hostVisible={false}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    expect(transport.sendFocus).toHaveBeenLastCalledWith(false);

    rerender(
      <TerminalView
        sessionId="s1"
        isActive
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    expect(transport.sendFocus).toHaveBeenLastCalledWith(true);

    // 跨会话复用同一 textarea（仍保持焦点）时为新会话引擎补发当前焦点状态。
    const beforeSwitch = vi.mocked(transport.sendFocus).mock.calls.length;
    rerender(
      <TerminalView
        sessionId="s2"
        isActive
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    expect(vi.mocked(transport.sendFocus).mock.calls.length).toBeGreaterThan(beforeSwitch);
    expect(transport.sendFocus).toHaveBeenLastCalledWith(true);
    expect(vi.mocked(transport.sendFocus).mock.calls.slice(-2)).toEqual([[false], [true]]);
    act(() => {
      unmount();
    });
    expect(transport.sendFocus).toHaveBeenLastCalledWith(false);
  });

  it('primary pointer press on terminal focuses hidden input and prevents native blur', () => {
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        isActive={false}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    expect(document.activeElement).not.toBe(input);

    const pointerDown = new MouseEvent('pointerdown', {
      bubbles: true,
      cancelable: true,
      button: 0,
    });
    act(() => {
      host.dispatchEvent(pointerDown);
    });
    expect(pointerDown.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(input);

    // 只派发 mousedown 的 WebView 也走同一聚焦并取消默认。
    const mouseDown = new MouseEvent('mousedown', { bubbles: true, cancelable: true, button: 0 });
    act(() => {
      host.dispatchEvent(mouseDown);
    });
    expect(mouseDown.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(input);

    // 右键保留默认上下文菜单动作。
    const rightDown = new MouseEvent('pointerdown', {
      bubbles: true,
      cancelable: true,
      button: 2,
    });
    act(() => {
      host.dispatchEvent(rightDown);
    });
    expect(rightDown.defaultPrevented).toBe(false);
  });

  it('coalesces continuous host resizes into one commit per frame and redraws canvas without stretch', async () => {
    const { transport } = makeTransport();
    const onResize = vi.fn();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const resizeMock = fakeRenderer.resize as ReturnType<typeof vi.fn>;
    resizeMock.mockClear();
    onResize.mockClear();

    // 同一帧内多次尺寸变化：只按最新尺寸提交一次后端 resize（不等待 settle）。
    setHostSize(host, 800, 400);
    act(() => {
      resizeObservers().forEach((observer) => observer.trigger());
    });
    setHostSize(host, 900, 450);
    act(() => {
      resizeObservers().forEach((observer) => observer.trigger());
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const latest = proposeTerminalGrid(900, 450, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    expect(onResize).toHaveBeenCalledTimes(1);
    expect(onResize).toHaveBeenLastCalledWith(
      latest.cols,
      latest.rows,
      expect.any(Number),
      expect.any(Number),
    );
    expect(resizeMock).toHaveBeenCalledWith(900, 450, expect.any(Number));

    // 下一帧尺寸继续变化：立即再次提交（连续重排，无 120ms 冻结）。
    setHostSize(host, 840, 420);
    act(() => {
      resizeObservers().forEach((observer) => observer.trigger());
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const nextGrid = proposeTerminalGrid(840, 420, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    expect(onResize).toHaveBeenCalledTimes(2);
    expect(onResize).toHaveBeenLastCalledWith(
      nextGrid.cols,
      nextGrid.rows,
      expect.any(Number),
      expect.any(Number),
    );
    expect(resizeMock).toHaveBeenLastCalledWith(840, 420, expect.any(Number));
  });

  it('uses fractional bounding-rect CSS size for renderer resize and grid measurement', async () => {
    const { transport } = makeTransport();
    const onResize = vi.fn();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const resizeMock = fakeRenderer.resize as ReturnType<typeof vi.fn>;
    resizeMock.mockClear();
    onResize.mockClear();
    // clientWidth/Height 与 rect 不同：证明视图层优先读取小数 rect 尺寸。
    setHostSize(host, 300, 600);
    host.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 329,
        height: 683.671875,
        right: 329,
        bottom: 683.671875,
        x: 0,
        y: 0,
      }) as DOMRect;
    act(() => {
      resizeObservers().forEach((observer) => observer.trigger());
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });

    const expected = proposeTerminalGrid(329, 683.671875, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    expect(onResize).toHaveBeenLastCalledWith(
      expected.cols,
      expected.rows,
      expect.any(Number),
      expect.any(Number),
    );
    expect(resizeMock).toHaveBeenLastCalledWith(329, 683.671875, expect.any(Number));
  });

  it('remeasures terminal metrics when devicePixelRatio changes between draws', async () => {
    const originalDescriptor = Object.getOwnPropertyDescriptor(window, 'devicePixelRatio');
    Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: 1 });
    try {
      const { transport, emitFrame } = makeTransport();
      const { container } = render(
        <TerminalView
          sessionId="s1"
          hostVisible
          fontFamily="monospace"
          fontSize={13}
          transport={transport}
          rendererOptions={rendererOptions}
        />,
      );
      const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
      setHostSize(host, 800, 400);
      host.getBoundingClientRect = () =>
        ({
          left: 0,
          top: 0,
          width: 800,
          height: 400,
          right: 800,
          bottom: 400,
          x: 0,
          y: 0,
        }) as DOMRect;
      const fakeRenderer = rendererOptions.createRenderer.mock.results[0]
        ?.value as TerminalRenderer;
      const resizeMock = fakeRenderer.resize as ReturnType<typeof vi.fn>;
      const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;

      emitFrame(makeFrame(80, 24, 'A'));
      await act(async () => {
        await vi.advanceTimersByTimeAsync(20);
      });
      expect(resizeMock).toHaveBeenLastCalledWith(800, 400, 1);

      Object.defineProperty(window, 'devicePixelRatio', { configurable: true, value: 1.25 });
      emitFrame(makeFrame(80, 24, 'B'));
      await act(async () => {
        await vi.advanceTimersByTimeAsync(20);
      });
      const expectedMetrics = measureTerminalMetrics(
        { fontFamily: 'monospace', fontSize: 13, ligatures: true },
        1.25,
      );
      expect(resizeMock).toHaveBeenLastCalledWith(800, 400, 1.25);
      const lastRender = renderMock.mock.calls.at(-1);
      expect(lastRender?.[1]).toMatchObject({ dpr: 1.25 });
      expect(lastRender?.[1].cellWidth).toBeCloseTo(expectedMetrics.cellWidth, 6);
    } finally {
      if (originalDescriptor) {
        Object.defineProperty(window, 'devicePixelRatio', originalDescriptor);
      } else {
        delete (window as unknown as { devicePixelRatio?: number }).devicePixelRatio;
      }
    }
  });

  it('stops drawing while hidden and redraws latest state when visible', async () => {
    const { transport, emitFrame } = makeTransport();
    const onResize = vi.fn();
    const { container, rerender } = render(
      <TerminalView
        sessionId="s1"
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as Element;
    setHostSize(host, 800, 400);
    act(() => resizeObservers().forEach((observer) => observer.trigger()));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const expected = proposeTerminalGrid(800, 400, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    renderMock.mockClear();

    rerender(
      <TerminalView
        sessionId="s1"
        hostVisible={false}
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    expect(transport.setVisibility).toHaveBeenCalledWith(true);
    emitFrame(makeFrame(expected.cols, expected.rows, 'HIDDEN'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(renderMock).not.toHaveBeenCalled();

    rerender(
      <TerminalView
        sessionId="s1"
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    expect(transport.setVisibility).toHaveBeenCalledWith(false);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(renderMock).toHaveBeenCalled();
    const drawn = renderMock.mock.calls.at(-1)?.[0] as { rowText: (y: number) => string };
    expect(drawn.rowText(0)).toContain('HIDDEN');
  });

  it('always exposes semantic viewport text and tracks focus/active pane state', async () => {
    const { transport, emitFrame } = makeTransport();
    const { container, rerender } = render(
      <TerminalView
        sessionId="s1"
        isActive
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLElement;
    setHostSize(host, 800, 400);
    const view = container.querySelector('[data-terminal-view]') as HTMLElement;
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    expect(view.getAttribute('role')).toBe('region');
    expect(view.getAttribute('aria-label')).toBe(enUS.terminalRegionLabel);
    expect(view.getAttribute('data-terminal-active')).toBe('true');
    await act(async () => {
      emitFrame(makeFrameWithLines(80, 24, ['hello world', 'second line']));
      await vi.advanceTimersByTimeAsync(20);
    });
    const semantic = container.querySelector('[data-terminal-semantic="true"]') as HTMLElement;
    expect(semantic).not.toBeNull();
    expect(semantic.getAttribute('role')).toBe('log');
    expect(semantic.getAttribute('aria-live')).toBe('polite');
    const rowTexts = () =>
      Array.from(semantic.querySelectorAll('[role="listitem"]')).map((row) => row.textContent);
    expect(rowTexts().slice(0, 2)).toEqual(['hello world', 'second line']);

    fireEvent.focus(input);
    expect(view.getAttribute('data-terminal-focused')).toBe('true');
    fireEvent.blur(input);
    expect(view.getAttribute('data-terminal-focused')).toBe('false');
    rerender(
      <TerminalView
        sessionId="s1"
        isActive={false}
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    expect(view.getAttribute('data-terminal-active')).toBe('false');

    expect(input.getAttribute('aria-hidden')).toBeNull();
    expect(input.getAttribute('aria-label')).toBe(enUS.terminalInputLabel);
    expect(view.getAttribute('aria-label')).toBe(enUS.terminalRegionLabel);
    await act(async () => {
      emitFrame(makeFrameWithLines(80, 24, ['semantic update']));
      await vi.advanceTimersByTimeAsync(200);
    });
    expect(rowTexts()[0]).toBe('semantic update');
  });

  it('does not update the semantic layer while the host is hidden and catches up when shown', async () => {
    const { transport, emitFrame } = makeTransport();
    const { container, rerender } = render(
      <TerminalView
        sessionId="s1"
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLElement;
    setHostSize(host, 800, 400);
    const grid = proposeTerminalGrid(800, 400, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    await act(async () => {
      resizeObservers().forEach((observer) => observer.trigger());
      await vi.advanceTimersByTimeAsync(200);
    });
    await act(async () => {
      emitFrame(makeFrameWithLines(grid.cols, grid.rows, ['VISIBLE_A']));
      await vi.advanceTimersByTimeAsync(20);
    });
    const semantic = container.querySelector('[data-terminal-semantic="true"]') as HTMLElement;
    const firstRow = () => semantic.querySelector('[role="listitem"]')?.textContent;
    expect(firstRow()).toBe('VISIBLE_A');

    rerender(
      <TerminalView
        sessionId="s1"
        hostVisible={false}
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    await act(async () => {
      emitFrame(makeFrameWithLines(grid.cols, grid.rows, ['HIDDEN_B']));
      await vi.advanceTimersByTimeAsync(300);
    });
    expect(firstRow()).toBe('VISIBLE_A');

    rerender(
      <TerminalView
        sessionId="s1"
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    await act(async () => {
      emitFrame(makeFrameWithLines(grid.cols, grid.rows, ['SHOWN_C']));
      await vi.advanceTimersByTimeAsync(200);
    });
    expect(firstRow()).toBe('SHOWN_C');
  });

  it('forwards keyboard and paste input to transport', () => {
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    fireEvent.keyDown(input, { key: 'a', code: 'KeyA' });
    expect(transport.sendKey).toHaveBeenCalledWith(
      expect.objectContaining({ key: 'a', action: 'press', text: 'a' }),
    );
    fireEvent.keyDown(input, { key: 'c', code: 'KeyC', ctrlKey: true });
    expect(transport.sendKey).toHaveBeenCalledWith(
      expect.objectContaining({ key: 'c', mods: ['ctrl'], action: 'press' }),
    );
    fireEvent.keyDown(input, { key: 'C', code: 'KeyC', ctrlKey: true, shiftKey: true });
    const callsAfterCopy = (transport.sendKey as ReturnType<typeof vi.fn>).mock.calls.length;
    expect(callsAfterCopy).toBe(2);
    fireEvent.paste(input, { clipboardData: { getData: () => 'pasted text' } });
    expect(transport.paste).toHaveBeenCalledWith('pasted text', false);
  });

  it('forwards Ctrl+V to the application when the clipboard holds an image with no text', () => {
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    const imageEvent = new Event('paste', { bubbles: true, cancelable: true }) as ClipboardEvent;
    Object.defineProperty(imageEvent, 'clipboardData', {
      value: {
        getData: () => '',
        types: ['Files'],
        items: [{ kind: 'file', type: 'image/png' }],
        files: [],
      },
    });
    fireEvent(input, imageEvent);
    expect(imageEvent.defaultPrevented).toBe(true);
    expect(transport.paste).not.toHaveBeenCalled();
    expect(transport.sendKey).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({
        key: 'v',
        action: 'press',
        mods: ['ctrl'],
        unshiftedCodepoint: 118,
      }),
    );
    expect(transport.sendKey).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({
        key: 'v',
        action: 'release',
        mods: ['ctrl'],
        unshiftedCodepoint: 118,
      }),
    );
    for (const call of (transport.sendKey as ReturnType<typeof vi.fn>).mock.calls) {
      expect((call[0] as { win32?: unknown }).win32).toBeUndefined();
    }
    (transport.sendKey as ReturnType<typeof vi.fn>).mockClear();
    fireEvent.keyUp(input, { key: 'v', code: 'KeyV', ctrlKey: true });
    expect(transport.sendKey).not.toHaveBeenCalled();

    fireEvent.paste(input, {
      clipboardData: { getData: () => '', types: [], items: [], files: [] },
    });
    expect(transport.sendKey).not.toHaveBeenCalled();
    expect(transport.paste).not.toHaveBeenCalled();
  });

  it('sends keyup release only for keys whose press reached the PTY', () => {
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;

    fireEvent.keyDown(input, { key: 'a', code: 'KeyA' });
    fireEvent.keyUp(input, { key: 'a', code: 'KeyA' });
    expect(transport.sendKey).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({ key: 'a', action: 'press' }),
    );
    expect(transport.sendKey).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({ key: 'a', action: 'release' }),
    );
    (transport.sendKey as ReturnType<typeof vi.fn>).mockClear();

    // 有选区的复制由 Adlo 本地消费，不向 PTY 发送 press；其 keyup 不应产生 release。
    fireEvent.keyDown(input, { key: 'C', code: 'KeyC', ctrlKey: true, shiftKey: true });
    fireEvent.keyUp(input, { key: 'C', code: 'KeyC' });
    expect(transport.sendKey).not.toHaveBeenCalled();

    // Ctrl+V 文本粘贴交给浏览器 paste 事件；随后的 keyup 不应向 TUI 发送无配对 release。
    fireEvent.keyDown(input, { key: 'v', code: 'KeyV', ctrlKey: true });
    fireEvent.keyUp(input, { key: 'v', code: 'KeyV' });
    expect(transport.sendKey).not.toHaveBeenCalled();
  });

  it('forwards keyup release events and win32 metadata for win32-input-mode applications', () => {
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    const event = (type: string) => {
      const evt = new KeyboardEvent(type, {
        key: 'ArrowLeft',
        code: 'ArrowLeft',
        bubbles: true,
        cancelable: true,
      });
      Object.defineProperty(evt, 'keyCode', { value: 37 });
      return evt;
    };
    input.dispatchEvent(event('keydown'));
    expect(transport.sendKey).toHaveBeenLastCalledWith(
      expect.objectContaining({
        key: 'arrowleft',
        action: 'press',
        win32: expect.objectContaining({ virtualKey: 37, extended: true }),
      }),
    );
    input.dispatchEvent(event('keyup'));
    expect(transport.sendKey).toHaveBeenLastCalledWith(
      expect.objectContaining({
        key: 'arrowleft',
        action: 'release',
        win32: expect.objectContaining({ virtualKey: 37, extended: true }),
      }),
    );
  });

  it('uses Canvas2D when renderer factory selects fallback', async () => {
    const { transport } = makeTransport();
    const fallbackOptions = {
      createRenderer: () => {
        const { renderer } = makeFakeRenderer('canvas2d');
        return renderer;
      },
    };
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={fallbackOptions} />,
    );
    expect(container.querySelector('[data-terminal-view]')?.getAttribute('data-renderer')).toBe(
      'canvas2d',
    );
  });

  it('selects words/lines, copies without sending interrupt and preserves selection on double click', async () => {
    const { transport, emitFrame } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    setHostSize(host, 800, 400);
    host.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 800,
        height: 400,
        right: 800,
        bottom: 400,
        x: 0,
        y: 0,
      }) as DOMRect;
    emitFrame(makeFrameWithLines(80, 24, ['hello world', 'second line']));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      window.devicePixelRatio || 1,
    );
    const x = Math.floor(metrics.cellWidth * 2 + metrics.cellWidth / 2);
    const y = Math.floor(metrics.cellHeight / 2);
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;

    // double click selects the word under the pointer (preserved after pointer up).
    fireEvent.pointerDown(host, { button: 0, pointerId: 1, clientX: x, clientY: y });
    fireEvent.pointerUp(host, { button: 0, pointerId: 1, clientX: x, clientY: y });
    fireEvent.pointerDown(host, { button: 0, pointerId: 2, clientX: x, clientY: y });
    fireEvent.pointerUp(host, { button: 0, pointerId: 2, clientX: x, clientY: y });

    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });
    const originalExecCommand = document.execCommand;
    Object.defineProperty(document, 'execCommand', {
      configurable: true,
      value: vi.fn(() => false),
    });
    fireEvent.keyDown(input, { key: 'C', code: 'KeyC', ctrlKey: true, shiftKey: true });
    expect(writeText).toHaveBeenCalledWith('hello');
    expect(transport.sendKey).not.toHaveBeenCalled();

    // Third click selects the full line.
    fireEvent.pointerDown(host, { button: 0, pointerId: 3, clientX: x, clientY: y });
    fireEvent.pointerUp(host, { button: 0, pointerId: 3, clientX: x, clientY: y });
    fireEvent.keyDown(input, { key: 'C', code: 'KeyC', ctrlKey: true, shiftKey: true });
    expect(writeText).toHaveBeenLastCalledWith('hello world');
    Object.defineProperty(document, 'execCommand', {
      configurable: true,
      value: originalExecCommand,
    });
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: undefined });

    // Without selection Ctrl+C is forwarded to PTY as interrupt.
    fireEvent.pointerDown(host, { button: 0, pointerId: 4, clientX: 4, clientY: 4 });
    fireEvent.pointerUp(host, { button: 0, pointerId: 4, clientX: 4, clientY: 4 });
    fireEvent.keyDown(input, { key: 'c', code: 'KeyC', ctrlKey: true });
    expect(transport.sendKey).toHaveBeenCalledWith(
      expect.objectContaining({ key: 'c', mods: ['ctrl'] }),
    );
  });

  it('opens terminal search with Ctrl+Shift+F, navigates with Enter/Shift+Enter and keeps search keys out of PTY', async () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    setHostSize(host, 800, 400);
    host.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 800,
        height: 400,
        right: 800,
        bottom: 400,
        x: 0,
        y: 0,
      }) as DOMRect;

    // Ctrl+F is not intercepted: forwarded to the PTY and does not open the find bar.
    fireEvent.keyDown(input, { key: 'f', code: 'KeyF', ctrlKey: true });
    expect(transport.sendKey).toHaveBeenCalledWith(
      expect.objectContaining({ key: 'f', mods: ['ctrl'] }),
    );
    expect(container.querySelector('[data-terminal-search]')).toBeNull();
    (transport.sendKey as ReturnType<typeof vi.fn>).mockClear();

    // Ctrl+Shift+F (Microsoft Pinyin simplified/traditional) no longer opens Adlo search.
    fireEvent.keyDown(input, { key: 'F', code: 'KeyF', ctrlKey: true, shiftKey: true });
    expect(container.querySelector('[data-terminal-search]')).toBeNull();
    (transport.sendKey as ReturnType<typeof vi.fn>).mockClear();

    fireEvent.keyDown(input, { key: 'f', code: 'KeyF', ctrlKey: true, altKey: true });
    expect(transport.sendKey).not.toHaveBeenCalled();
    expect(transport.search).toHaveBeenCalledWith({ action: 'clear' });
    const searchBar = container.querySelector('[data-terminal-search]') as HTMLDivElement;
    expect(searchBar).not.toBeNull();
    const searchInput = container.querySelector('[data-terminal-search-input]') as HTMLInputElement;
    expect(document.activeElement).toBe(searchInput);

    await act(async () => {
      fireEvent.change(searchInput, { target: { value: 'alpha' } });
      emitEvent({
        kind: 'search',
        sessionId: 's1',
        query: 'alpha',
        total: 3,
        index: 0,
        selected: { start: { x: 0, y: 1 }, end: { x: 4, y: 1 } },
        matches: [
          { start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
          { start: { x: 0, y: 1 }, end: { x: 4, y: 1 } },
        ],
      });
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(transport.search).toHaveBeenCalledWith({ action: 'set', query: 'alpha' });
    expect(container.querySelector('[data-terminal-search-count]')?.textContent).toBe('1/3');
    const renderCall = renderMock.mock.calls.at(-1);
    const highlight = renderCall?.[4] as {
      matches: { start: { col: number; row: number } }[];
      current: { start: { col: number; row: number } } | null;
    };
    expect(highlight.matches).toHaveLength(2);
    expect(highlight.current).toEqual({
      start: { col: 0, row: 1 },
      end: { col: 4, row: 1 },
    });

    // 查找栏聚焦时按键不触发终端输入；进入 PTY 的按键计数为 0。
    fireEvent.keyDown(searchInput, { key: 'a' });
    expect(transport.sendKey).not.toHaveBeenCalled();
    fireEvent.keyDown(searchInput, { key: 'Enter' });
    expect(transport.search).toHaveBeenLastCalledWith({ action: 'next' });
    fireEvent.keyDown(searchInput, { key: 'Enter', shiftKey: true });
    expect(transport.search).toHaveBeenLastCalledWith({ action: 'prev' });
    expect(transport.sendKey).not.toHaveBeenCalled();

    fireEvent.keyDown(searchInput, { key: 'Escape' });
    expect(container.querySelector('[data-terminal-search]')).toBeNull();
    expect(transport.search).toHaveBeenLastCalledWith({ action: 'clear' });
    expect(document.activeElement).toBe(input);
  });

  it('does not open terminal search from a hidden view', () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        hostVisible={false}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    fireEvent.keyDown(input, { key: 'f', code: 'KeyF', ctrlKey: true, altKey: true });
    expect(container.querySelector('[data-terminal-search]')).toBeNull();
    expect(transport.search).not.toHaveBeenCalled();
    act(() => {
      emitEvent({
        kind: 'search',
        sessionId: 's1',
        query: 'alpha',
        total: 1,
        index: 0,
        selected: { start: { x: 0, y: 0 }, end: { x: 4, y: 0 } },
        matches: [{ start: { x: 0, y: 0 }, end: { x: 4, y: 0 } }],
      });
    });
    expect(container.querySelector('[data-terminal-search-count]')).toBeNull();
  });

  it('ignores stale search events after closing the find bar without repainting highlights', async () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        hostVisible
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    setHostSize(host, 800, 400);
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;

    fireEvent.keyDown(input, { key: 'f', code: 'KeyF', ctrlKey: true, altKey: true });
    const searchInput = container.querySelector('[data-terminal-search-input]') as HTMLInputElement;
    fireEvent.change(searchInput, { target: { value: 'alpha' } });
    fireEvent.keyDown(searchInput, { key: 'Escape' });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    renderMock.mockClear();

    act(() => {
      emitEvent({
        kind: 'search',
        sessionId: 's1',
        query: 'alpha',
        total: 1,
        index: 0,
        selected: { start: { x: 0, y: 1 }, end: { x: 4, y: 1 } },
        matches: [{ start: { x: 0, y: 1 }, end: { x: 4, y: 1 } }],
      });
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(container.querySelector('[data-terminal-search-count]')).toBeNull();
    expect(renderMock).not.toHaveBeenCalled();
  });

  it('opens WebLinks with a single click', async () => {
    const { transport, emitFrame } = makeTransport();
    const openExternal = vi.fn(async () => undefined);
    Object.defineProperty(window, 'digitalLife', {
      configurable: true,
      value: { window: { openExternal } },
    });
    const { container } = render(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    host.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 800,
        height: 400,
        right: 800,
        bottom: 400,
        x: 0,
        y: 0,
      }) as DOMRect;
    emitFrame(makeFrameWithLines(80, 24, ['open https://example.com/x now']));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      window.devicePixelRatio || 1,
    );
    fireEvent.pointerDown(host, {
      button: 0,
      pointerId: 1,
      clientX: Math.floor(metrics.cellWidth * 7 + metrics.cellWidth / 2),
      clientY: Math.floor(metrics.cellHeight / 2),
    });
    fireEvent.pointerUp(host, {
      button: 0,
      pointerId: 1,
      clientX: Math.floor(metrics.cellWidth * 7 + metrics.cellWidth / 2),
      clientY: Math.floor(metrics.cellHeight / 2),
    });
    expect(openExternal).toHaveBeenCalledWith('https://example.com/x');
    Object.defineProperty(window, 'digitalLife', { configurable: true, value: undefined });
  });

  it('scrolls scrollback by wheel and custom scrollbar drag/jump, and sends mouse events when tracked', async () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    host.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 800,
        height: 400,
        right: 800,
        bottom: 400,
        x: 0,
        y: 0,
      }) as DOMRect;

    fireEvent.wheel(host, { deltaY: -120 });
    fireEvent.wheel(host, { deltaY: -120 });
    // 同一帧内滚轮增量合并为一次 scroll delta（不再逐事件触发后端）。
    expect(transport.scroll).not.toHaveBeenCalled();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(transport.scroll).toHaveBeenCalledTimes(1);
    expect(transport.scroll).toHaveBeenCalledWith({ action: 'delta', delta: -18 });
    (transport.scroll as ReturnType<typeof vi.fn>).mockClear();

    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 10,
        len: 20,
        mouseTracking: false,
      });
    });
    const bar = container.querySelector('[data-terminal-scrollbar]') as HTMLDivElement;
    expect(bar).not.toBeNull();
    bar.getBoundingClientRect = () =>
      ({
        left: 786,
        top: 0,
        width: 14,
        height: 200,
        right: 800,
        bottom: 200,
        x: 786,
        y: 0,
      }) as DOMRect;
    const thumb = bar.querySelector('[data-scrollbar-thumb]') as HTMLDivElement;
    expect(thumb.style.top).toBe('10%');

    fireEvent.pointerDown(thumb, { pointerId: 5, clientY: 100, button: 0 });
    fireEvent.pointerMove(bar, { pointerId: 5, clientY: 150, buttons: 1 });
    // 指针事件先更新本地预览，rAF 合并后拇指立即跟到目标位置并提交目标行。
    expect(transport.scroll).not.toHaveBeenCalled();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    // 1.5x 拖拽增益：50px 对应 20 行基础位移 * 1.5 = 30 行，offset 10 → 40。
    expect(transport.scroll).toHaveBeenCalledTimes(1);
    expect(transport.scroll).toHaveBeenLastCalledWith({ action: 'row', row: 40 });
    expect(thumb.style.top).toBe('40%');

    // 同一行内继续移动不重复发同 row 请求，但拇指仍按浮点位置连续跟随指针。
    fireEvent.pointerMove(bar, { pointerId: 5, clientY: 150.2, buttons: 1 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(transport.scroll).toHaveBeenCalledTimes(1);
    expect(parseFloat(thumb.style.top)).toBeCloseTo(40.12, 2);

    // 拖动中后端返回的旧 offset 不覆盖本地拇指预览。
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 12,
        len: 20,
        mouseTracking: false,
      });
    });
    expect(parseFloat(thumb.style.top)).toBeCloseTo(40.12, 2);

    fireEvent.pointerMove(bar, { pointerId: 5, clientY: 160, buttons: 1 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(transport.scroll).toHaveBeenLastCalledWith({ action: 'row', row: 46 });
    expect(thumb.style.top).toBe('46%');
    fireEvent.pointerUp(bar, { pointerId: 5 });

    // 松手后中间 offset 回执不拉回拇指；确认目标行后同步权威状态。
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 30,
        len: 20,
        mouseTracking: false,
      });
    });
    expect(thumb.style.top).toBe('46%');
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 46,
        len: 20,
        mouseTracking: false,
      });
    });
    expect(thumb.style.top).toBe('46%');
  });

  it('jumps optimistically on scrollbar track click and coalesces rapid pointer moves', async () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 0,
        len: 20,
        mouseTracking: false,
      });
    });
    const bar = container.querySelector('[data-terminal-scrollbar]') as HTMLDivElement;
    bar.getBoundingClientRect = () =>
      ({
        left: 786,
        top: 0,
        width: 14,
        height: 200,
        right: 800,
        bottom: 200,
        x: 786,
        y: 0,
      }) as DOMRect;
    const thumb = bar.querySelector('[data-scrollbar-thumb]') as HTMLDivElement;

    // 点轨道中点：本地拇指立刻跳到 40%（offset=40，可用行程 80%），rAF 后只发一次目标行 56。
    fireEvent.pointerDown(bar, { pointerId: 7, clientY: 100, button: 0 });
    expect(thumb.style.top).toBe('40%');
    fireEvent.pointerMove(bar, { pointerId: 7, clientY: 120, buttons: 1 });
    fireEvent.pointerMove(bar, { pointerId: 7, clientY: 140, buttons: 1 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    // 中点 40 行 → 140px 对应 40 + 40/200*80*1.5 = 64 行。
    expect(transport.scroll).toHaveBeenCalledTimes(1);
    expect(transport.scroll).toHaveBeenLastCalledWith({ action: 'row', row: 64 });
    expect(thumb.style.top).toBe('64%');
    fireEvent.pointerUp(bar, { pointerId: 7 });
  });

  it('keeps optimistic scrollbar thumb until target row confirms, then falls back on timeout', async () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 10,
        len: 20,
        mouseTracking: false,
      });
    });
    const bar = container.querySelector('[data-terminal-scrollbar]') as HTMLDivElement;
    bar.getBoundingClientRect = () =>
      ({
        left: 786,
        top: 0,
        width: 14,
        height: 200,
        right: 800,
        bottom: 200,
        x: 786,
        y: 0,
      }) as DOMRect;
    const thumb = bar.querySelector('[data-scrollbar-thumb]') as HTMLDivElement;
    fireEvent.pointerDown(thumb, { pointerId: 9, clientY: 100, button: 0 });
    fireEvent.pointerMove(bar, { pointerId: 9, clientY: 150, buttons: 1 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(transport.scroll).toHaveBeenLastCalledWith({ action: 'row', row: 40 });
    expect(thumb.style.top).toBe('40%');
    fireEvent.pointerUp(bar, { pointerId: 9 });

    // 后端只回了中间 offset（12）：保持松手预览 40%。
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 12,
        len: 20,
        mouseTracking: false,
      });
    });
    expect(thumb.style.top).toBe('40%');

    // 目标行回执丢失：超时兜底回到最近权威 offset（12 → top 12%）。
    await act(async () => {
      await vi.advanceTimersByTimeAsync(600);
    });
    expect(thumb.style.top).toBe('12%');
  });

  it('clears pending scrollbar release on wheel and accepts the next authoritative offset', async () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 10,
        len: 20,
        mouseTracking: false,
      });
    });
    const bar = container.querySelector('[data-terminal-scrollbar]') as HTMLDivElement;
    bar.getBoundingClientRect = () =>
      ({
        left: 786,
        top: 0,
        width: 14,
        height: 200,
        right: 800,
        bottom: 200,
        x: 786,
        y: 0,
      }) as DOMRect;
    const thumb = bar.querySelector('[data-scrollbar-thumb]') as HTMLDivElement;
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    fireEvent.pointerDown(thumb, { pointerId: 9, clientY: 100, button: 0 });
    fireEvent.pointerMove(bar, { pointerId: 9, clientY: 150, buttons: 1 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    fireEvent.pointerUp(bar, { pointerId: 9 });
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 12,
        len: 20,
        mouseTracking: false,
      });
    });
    expect(thumb.style.top).toBe('40%');

    // 滚轮接管滚动后未确认的松手预览应被清理，新权威 offset 直接驱动拇指。
    fireEvent.wheel(host, { deltaY: -120 });
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 60,
        len: 20,
        mouseTracking: false,
      });
    });
    expect(thumb.style.top).toBe('60%');
  });

  it('restores confirmed scrollbar offset on pointerdown without waiting for another backend event', async () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 10,
        len: 20,
        mouseTracking: false,
      });
    });
    const bar = container.querySelector('[data-terminal-scrollbar]') as HTMLDivElement;
    bar.getBoundingClientRect = () =>
      ({
        left: 786,
        top: 0,
        width: 14,
        height: 200,
        right: 800,
        bottom: 200,
        x: 786,
        y: 0,
      }) as DOMRect;
    const thumb = bar.querySelector('[data-scrollbar-thumb]') as HTMLDivElement;
    const view = container.querySelector('[data-terminal-view]') as HTMLDivElement;
    fireEvent.pointerDown(thumb, { pointerId: 9, clientY: 100, button: 0 });
    fireEvent.pointerMove(bar, { pointerId: 9, clientY: 150, buttons: 1 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    fireEvent.pointerUp(bar, { pointerId: 9 });
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 12,
        len: 20,
        mouseTracking: false,
      });
    });
    expect(thumb.style.top).toBe('40%');

    // 光标点击终端接管交互：立即回到后端已确认的 offset 12%，且不再残留超时兜底。
    fireEvent.pointerDown(view, { button: 0 });
    expect(thumb.style.top).toBe('12%');
    await act(async () => {
      await vi.advanceTimersByTimeAsync(600);
    });
    expect(thumb.style.top).toBe('12%');
  });

  it('keeps a new scrollbar interaction start when a previous release preview is still pending', async () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 10,
        len: 20,
        mouseTracking: false,
      });
    });
    const bar = container.querySelector('[data-terminal-scrollbar]') as HTMLDivElement;
    bar.getBoundingClientRect = () =>
      ({
        left: 786,
        top: 0,
        width: 14,
        height: 200,
        right: 800,
        bottom: 200,
        x: 786,
        y: 0,
      }) as DOMRect;
    const thumb = bar.querySelector('[data-scrollbar-thumb]') as HTMLDivElement;
    fireEvent.pointerDown(thumb, { pointerId: 9, clientY: 100, button: 0 });
    fireEvent.pointerMove(bar, { pointerId: 9, clientY: 150, buttons: 1 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    fireEvent.pointerUp(bar, { pointerId: 9 });
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 100,
        offset: 12,
        len: 20,
        mouseTracking: false,
      });
    });
    expect(thumb.style.top).toBe('40%');

    // 旧松手预览未确认时点击轨道：本次点击的 10% 起点保持可见，不被确认 offset 12% 覆盖。
    fireEvent.pointerDown(bar, { pointerId: 10, clientY: 25, button: 0 });
    expect(thumb.style.top).toBe('10%');
  });

  it('does not steal focus from the search box when an inactive pane becomes active', () => {
    const { transport } = makeTransport();
    const { container, rerender } = render(
      <TerminalView
        sessionId="s1"
        isActive={false}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    fireEvent.keyDown(input, { key: 'f', code: 'KeyF', ctrlKey: true, altKey: true });
    const searchInput = container.querySelector('[data-terminal-search-input]') as HTMLInputElement;
    expect(searchInput).not.toBeNull();
    expect(document.activeElement).toBe(searchInput);
    rerender(
      <TerminalView
        sessionId="s1"
        isActive
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    expect(document.activeElement).toBe(searchInput);
  });

  it('refreshes semantic cursor description when the locale changes without cursor movement', async () => {
    const { transport, emitFrame } = makeTransport();
    const build = (t: CopyDict, locale: Locale) => (
      <TCopyProvider t={t} locale={locale}>
        <TerminalView
          sessionId="s1"
          fontFamily="monospace"
          fontSize={13}
          transport={transport}
          rendererOptions={rendererOptions}
        />
      </TCopyProvider>
    );
    const { container, rerender } = rtlRender(build(enUS, 'en-US'));
    const host = container.querySelector('[data-terminal-host]') as HTMLElement;
    setHostSize(host, 800, 400);
    act(() => resizeObservers().forEach((observer) => observer.trigger()));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const expected = proposeTerminalGrid(800, 400, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    emitFrame(makeFrame(expected.cols, expected.rows, 'X'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const layer = container.querySelector('[data-terminal-semantic]') as HTMLElement;
    expect(layer.getAttribute('aria-description')).toBe('Cursor at row 1, column 1');

    rerender(build(zhCN, 'zh-CN'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    expect(layer.getAttribute('aria-description')).toBe('光标位于第 1 行，第 1 列');
  });

  it('cancels pending semantic throttle timer when the locale changes', async () => {
    const { transport, emitFrame } = makeTransport();
    const build = (t: CopyDict, locale: Locale) => (
      <TCopyProvider t={t} locale={locale}>
        <TerminalView
          sessionId="s1"
          fontFamily="monospace"
          fontSize={13}
          transport={transport}
          rendererOptions={rendererOptions}
        />
      </TCopyProvider>
    );
    const { container, rerender } = rtlRender(build(enUS, 'en-US'));
    const host = container.querySelector('[data-terminal-host]') as HTMLElement;
    setHostSize(host, 800, 400);
    act(() => resizeObservers().forEach((observer) => observer.trigger()));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const expected = proposeTerminalGrid(800, 400, {
      fontFamily: 'monospace',
      fontSize: 13,
      ligatures: true,
    });
    emitFrame(makeFrame(expected.cols, expected.rows, 'X'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const layer = container.querySelector('[data-terminal-semantic]') as HTMLElement;
    expect(layer.getAttribute('aria-description')).toBe('Cursor at row 1, column 1');

    // 节流窗口内到达新帧（光标移动），创建待触发 timer。
    const moved = makeFrame(expected.cols, expected.rows, 'X');
    moved.cursor = { ...moved.cursor, viewportX: 1 };
    emitFrame(moved);
    // 未推进时钟时立即切换语言：旧实现保留英文闭包 timer，触发后写回英文。
    rerender(build(zhCN, 'zh-CN'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    expect(layer.getAttribute('aria-description')).toBe('光标位于第 1 行，第 2 列');
  });

  it('syncs theme changes to backend and re-requests grid on font size change', async () => {
    const { transport } = makeTransport();
    const styleValues: Record<string, string> = {
      '--bg-terminal': '#0c0c0c',
      '--text-primary': '#d4d4d4',
      '--selection': '#264f78',
    };
    const styleSpy = vi.spyOn(window, 'getComputedStyle').mockImplementation(
      () =>
        ({
          getPropertyValue: (name: string) => styleValues[name] ?? '',
        }) as unknown as CSSStyleDeclaration,
    );
    const onResize = vi.fn();
    const { container, rerender } = render(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    expect(transport.setTheme).toHaveBeenCalledWith({
      foreground: [212, 212, 212],
      background: [12, 12, 12],
      cursor: [212, 212, 212],
    });

    styleValues['--bg-terminal'] = '#101010';
    styleValues['--text-primary'] = '#eeeeee';
    document.documentElement.setAttribute('data-theme', 'dark');
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(transport.setTheme).toHaveBeenLastCalledWith({
      foreground: [238, 238, 238],
      background: [16, 16, 16],
      cursor: [238, 238, 238],
    });
    document.documentElement.removeAttribute('data-theme');
    styleSpy.mockRestore();

    const host = container.querySelector('[data-terminal-host]') as Element;
    setHostSize(host, 800, 400);
    act(() => resizeObservers().forEach((observer) => observer.trigger()));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const smallGrid = onResize.mock.calls.at(-1);

    rerender(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={20}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
      />,
    );
    act(() => resizeObservers().forEach((observer) => observer.trigger()));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200);
    });
    const largeGrid = onResize.mock.calls.at(-1);
    expect(smallGrid).toBeDefined();
    expect(largeGrid).toBeDefined();
    expect(largeGrid?.[0]).toBeLessThan(smallGrid?.[0] ?? 0);
    expect(largeGrid?.[1]).toBeLessThan(smallGrid?.[1] ?? 0);
  });

  it('renders clamped IME preedit inline and commits composition once without scrolling or layout changes', async () => {
    const { transport, emitFrame } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    setHostSize(host, 60, 40);
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      window.devicePixelRatio || 1,
    );
    const frame = makeFrameWithLines(80, 24, ['prompt']);
    frame.cursor = {
      ...frame.cursor,
      viewportX: 79,
      viewportY: 23,
      viewportHasValue: true,
      visible: true,
    };
    emitFrame(frame);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });

    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    expect(input.parentElement).toBe(host);
    await act(async () => {
      fireEvent.compositionStart(input, { data: '' });
      fireEvent.compositionUpdate(input, { data: 'ni你好' });
      await vi.advanceTimersByTimeAsync(20);
    });
    const preedit = container.querySelector('[data-terminal-preedit]') as HTMLDivElement;
    expect(preedit).not.toBeNull();
    expect(preedit.textContent).toBe('ni你好');
    // 组字期画布光标让位给 preedit 末尾的 DOM 光标块（尺寸与单元格一致）。
    const preeditCaret = preedit.querySelector('[data-terminal-preedit-caret]') as HTMLSpanElement;
    expect(preeditCaret).not.toBeNull();
    expect(preeditCaret.style.width).toBe(`${metrics.cellWidth}px`);
    expect(preeditCaret.style.height).toBe(`${metrics.cellHeight}px`);
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    expect((renderMock.mock.calls.at(-1)?.[6] as TerminalCursor).visible).toBe(false);
    expect(transport.sendText).not.toHaveBeenCalled();
    expect(host.scrollLeft).toBe(0);
    expect(host.scrollTop).toBe(0);

    // Input control and inline preedit are clamped inside the visible terminal host.
    expect(parseFloat(input.style.left)).toBeGreaterThanOrEqual(0);
    expect(parseFloat(input.style.top)).toBeGreaterThanOrEqual(0);
    expect(parseFloat(input.style.left)).toBeLessThanOrEqual(60 - metrics.cellWidth + 0.01);
    expect(parseFloat(input.style.top)).toBeLessThanOrEqual(40 - metrics.cellHeight + 0.01);
    const estimatedPreeditWidth =
      (1 + 1 + 2 + 2) /* ni + two CJK chars, each 2 columns */ * metrics.cellWidth;
    expect(parseFloat(preedit.style.left)).toBeGreaterThanOrEqual(0);
    expect(parseFloat(preedit.style.left)).toBeLessThanOrEqual(
      Math.max(0, 60 - estimatedPreeditWidth) + 0.01,
    );

    // Keys during composition belong to the IME, not the PTY.
    fireEvent.keyDown(input, { key: 'Enter', code: 'Enter' });
    expect(transport.sendKey).not.toHaveBeenCalled();

    fireEvent.compositionEnd(input, { data: 'ni你好' });
    expect(transport.sendText).toHaveBeenCalledTimes(1);
    expect(transport.sendText).toHaveBeenCalledWith('ni你好');
    expect(container.querySelector('[data-terminal-preedit]')).toBeNull();

    // The synchronous follow-up input event must not duplicate the committed text.
    input.value = 'ni你好';
    fireEvent.input(input);
    expect(transport.sendText).toHaveBeenCalledTimes(1);
    await act(async () => {
      await Promise.resolve();
    });
    input.value = 'x';
    fireEvent.input(input);
    expect(transport.sendText).toHaveBeenLastCalledWith('x');
  });

  it('passes IME preedit cell span to the renderer so underlying TUI cells can shift right', async () => {
    const { transport, emitFrame } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    setHostSize(host, 200, 80);
    const frame = makeFrameWithLines(40, 4, ['Ask anything...']);
    frame.cursor = {
      ...frame.cursor,
      viewportX: 0,
      viewportY: 0,
      viewportHasValue: true,
      visible: true,
    };
    emitFrame(frame);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });

    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    await act(async () => {
      fireEvent.compositionStart(input, { data: '' });
      fireEvent.compositionUpdate(input, { data: 'ni' });
      await vi.advanceTimersByTimeAsync(20);
    });
    const fakeRenderer = rendererOptions.createRenderer.mock.results.at(-1)
      ?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    // 独立真值：`ni` 占 2 列 + 预编辑末尾光标 1 列 = 3 列；后续 TUI 文本需从第 3 列开始绘制。
    expect(renderMock.mock.calls.at(-1)?.[7]).toEqual({ row: 0, col: 0, columns: 3 });

    await act(async () => {
      fireEvent.compositionEnd(input, { data: '你' });
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(renderMock.mock.calls.at(-1)?.[7] ?? null).toBeNull();
  });

  it('anchors the hidden IME textarea across the viewport row and keeps scroll untouched during composition updates and idle redraws', async () => {
    const { transport, emitFrame } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    setHostSize(host, 120, 80);
    const metrics = measureTerminalMetrics(
      { fontFamily: 'monospace', fontSize: 13, ligatures: true },
      window.devicePixelRatio || 1,
    );
    const frame = makeFrameWithLines(80, 24, ['prompt']);
    frame.cursor = {
      ...frame.cursor,
      viewportX: 5,
      viewportY: 2,
      viewportHasValue: true,
      visible: true,
    };
    emitFrame(frame);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    expect(parseFloat(input.style.left)).toBe(0);
    expect(parseFloat(input.style.width)).toBeCloseTo(120, 5);
    expect(parseFloat(input.style.paddingLeft)).toBeCloseTo(5 * metrics.cellWidth, 5);
    expect(parseFloat(input.style.top)).toBeCloseTo(2 * metrics.cellHeight, 5);
    expect(parseFloat(input.style.height)).toBeCloseTo(metrics.cellHeight, 5);

    let scrollLeftValue = 0;
    const scrollLeftWrites: number[] = [];
    Object.defineProperty(input, 'scrollLeft', {
      configurable: true,
      get: () => scrollLeftValue,
      set: (value: number) => {
        scrollLeftWrites.push(value);
        scrollLeftValue = value;
      },
    });
    fireEvent.compositionStart(input, { data: '' });
    expect(scrollLeftWrites).toEqual([0]);
    scrollLeftWrites.length = 0;
    fireEvent.compositionUpdate(input, { data: 'ni' });
    fireEvent.compositionUpdate(input, { data: 'ni' });
    expect(transport.sendText).not.toHaveBeenCalled();
    expect(scrollLeftWrites).toEqual([]);

    // 组字停顿期间的光标闪烁重绘/TUI 帧保持滚动与定位不变（由断言校验）。
    await act(async () => {
      emitFrame(frame);
      await vi.advanceTimersByTimeAsync(1200);
    });
    expect(scrollLeftWrites).toEqual([]);
    expect(parseFloat(input.style.left)).toBe(0);
    expect(parseFloat(input.style.width)).toBeCloseTo(120, 5);
    expect(parseFloat(input.style.paddingLeft)).toBeCloseTo(5 * metrics.cellWidth, 5);
  });

  it('moves the preedit caret with composition selection while arrow keys stay with the IME', async () => {
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    await act(async () => {
      fireEvent.compositionStart(input, { data: '' });
      input.value = 'ni你好';
      input.setSelectionRange(4, 4);
      fireEvent.compositionUpdate(input, { data: 'ni你好' });
    });
    const preedit = container.querySelector('[data-terminal-preedit]') as HTMLDivElement;
    const caretSplit = (): { before: string; after: string } => {
      const caret = preedit.querySelector('[data-terminal-preedit-caret]') as HTMLSpanElement;
      return {
        before: caret.previousSibling?.nodeValue ?? '',
        after: caret.nextSibling?.nodeValue ?? '',
      };
    };
    expect(caretSplit()).toEqual({ before: 'ni你好', after: '' });

    // 方向键在隐藏 textarea 的组字文本内移动光标：浏览器只更新 selection，覆盖层需跟随。
    input.setSelectionRange(2, 2);
    await act(async () => {
      document.dispatchEvent(new Event('selectionchange'));
    });
    expect(caretSplit()).toEqual({ before: 'ni', after: '你好' });

    await act(async () => {
      fireEvent.keyDown(input, { key: 'ArrowLeft', code: 'ArrowLeft' });
      input.setSelectionRange(1, 1);
      fireEvent.keyUp(input, { key: 'ArrowLeft', code: 'ArrowLeft' });
    });
    expect(caretSplit()).toEqual({ before: 'n', after: 'i你好' });
    expect(transport.sendKey).not.toHaveBeenCalled();

    await act(async () => {
      fireEvent.compositionEnd(input, { data: 'ni你好' });
    });
    expect(container.querySelector('[data-terminal-preedit]')).toBeNull();
  });

  it('commits or clears pending IME composition on blur without losing or duplicating text', async () => {
    const { transport } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    await act(async () => {
      fireEvent.compositionStart(input, { data: '' });
      fireEvent.compositionUpdate(input, { data: 'zhong' });
    });
    input.value = 'zhong';
    await act(async () => {
      fireEvent.blur(input);
    });
    expect(transport.sendText).toHaveBeenCalledTimes(1);
    expect(transport.sendText).toHaveBeenCalledWith('zhong');
    expect(transport.sendFocus).toHaveBeenLastCalledWith(false);
    expect(container.querySelector('[data-terminal-preedit]')).toBeNull();

    // Late compositionend after blur must not resend committed text.
    fireEvent.compositionEnd(input, { data: 'zhong' });
    expect(transport.sendText).toHaveBeenCalledTimes(1);
  });

  it('forwards mouse press/motion/release and wheel buttons while mouse tracking is active', () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    host.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 800,
        height: 400,
        right: 800,
        bottom: 400,
        x: 0,
        y: 0,
      }) as DOMRect;
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 24,
        offset: 0,
        len: 24,
        mouseTracking: true,
      });
    });
    fireEvent.pointerDown(host, { button: 0, pointerId: 1, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(host, { pointerId: 1, clientX: 20, clientY: 20, buttons: 1 });
    fireEvent.pointerUp(host, { button: 0, pointerId: 1, clientX: 20, clientY: 20 });
    expect(transport.sendMouse).toHaveBeenNthCalledWith(
      1,
      expect.objectContaining({ action: 'press', button: 'left' }),
    );
    expect(transport.sendMouse).toHaveBeenNthCalledWith(
      2,
      expect.objectContaining({ action: 'motion', button: 'left' }),
    );
    expect(transport.sendMouse).toHaveBeenNthCalledWith(
      3,
      expect.objectContaining({ action: 'release', button: 'left' }),
    );
    fireEvent.wheel(host, { deltaY: -60 });
    expect(transport.sendMouse).toHaveBeenCalledWith(
      expect.objectContaining({ action: 'press', button: 'four' }),
    );
    expect(transport.sendMouse).toHaveBeenCalledWith(
      expect.objectContaining({ action: 'release', button: 'four' }),
    );
    fireEvent.wheel(host, { deltaY: 60 });
    expect(transport.sendMouse).toHaveBeenCalledWith(
      expect.objectContaining({ action: 'press', button: 'five' }),
    );
  });

  it('resets blink phase to visible when the cursor moves or the user presses a key', async () => {
    const { transport, emitFrame } = makeTransport();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        isActive={false}
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
      />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    setHostSize(host, 800, 400);
    const input = container.querySelector('[data-terminal-input]') as HTMLTextAreaElement;
    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    const lastCursor = () => renderMock.mock.calls.at(-1)?.[6] as TerminalCursor | undefined;
    const frame = makeFrameWithLines(80, 24, ['prompt']);
    frame.cursor = {
      ...frame.cursor,
      viewportX: 2,
      viewportY: 0,
      viewportHasValue: true,
      visible: true,
      blinking: true,
      style: 'block',
    };
    emitFrame(frame);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    await act(async () => {
      fireEvent.focus(input);
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(lastCursor()).toMatchObject({ visible: true, viewportX: 2 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(600);
    });
    expect(lastCursor()).toMatchObject({ visible: false });

    // 光标移动帧应立刻重置为可见并重启 600ms 节拍。
    const moved = makeFrameWithLines(80, 24, ['prompt']);
    moved.cursor = { ...frame.cursor, viewportX: 3 };
    await act(async () => {
      emitFrame(moved);
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(lastCursor()).toMatchObject({ visible: true, viewportX: 3 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(600);
    });
    expect(lastCursor()).toMatchObject({ visible: false });

    // 方向键输入同样立即重置为可见（不等待下一次 600ms 半周期）。
    await act(async () => {
      fireEvent.keyDown(input, { key: 'ArrowLeft', code: 'ArrowLeft' });
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(lastCursor()).toMatchObject({ visible: true });
    expect(transport.sendKey).toHaveBeenCalledWith(
      expect.objectContaining({ key: 'arrowleft', mods: [] }),
    );
  });

  it('applies OSC 22 mouse shape events and clears stale I-beam when mouse tracking starts', () => {
    const { transport, emitEvent } = makeTransport();
    const { container } = render(
      <TerminalView sessionId="s1" transport={transport} rendererOptions={rendererOptions} />,
    );
    const host = container.querySelector('[data-terminal-host]') as HTMLDivElement;
    host.getBoundingClientRect = () =>
      ({
        left: 0,
        top: 0,
        width: 800,
        height: 400,
        right: 800,
        bottom: 400,
        x: 0,
        y: 0,
      }) as DOMRect;

    // 普通 shell 悬停文本 → I-beam。
    fireEvent.pointerMove(host, { clientX: 10, clientY: 10 });
    expect(host.style.cursor).toBe('text');

    // TUI 开启 mouseTracking：即使 OSC 22 尚未到达，也不能残留 I-beam。
    act(() => {
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 24,
        offset: 0,
        len: 24,
        mouseTracking: true,
      });
    });
    expect(host.style.cursor).toBe('default');

    act(() => {
      emitEvent({ kind: 'mouseShape', sessionId: 's1', shape: 'default' });
    });
    fireEvent.pointerMove(host, { clientX: 20, clientY: 10 });
    expect(host.style.cursor).toBe('default');

    // 应用通过 OSC 22 请求其他形状时应立即生效。
    act(() => {
      emitEvent({ kind: 'mouseShape', sessionId: 's1', shape: 'pointer' });
    });
    expect(host.style.cursor).toBe('pointer');

    // 退出 mouseTracking 且应用恢复 text 形状后回到文本 I-beam。
    act(() => {
      emitEvent({ kind: 'mouseShape', sessionId: 's1', shape: 'text' });
      emitEvent({
        kind: 'scrollbar',
        sessionId: 's1',
        total: 24,
        offset: 0,
        len: 24,
        mouseTracking: false,
      });
    });
    expect(host.style.cursor).toBe('text');
  });
});
