import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, fireEvent, act, cleanup } from '@testing-library/react';
import { TerminalView } from '../TerminalView';
import type { TerminalTransport } from '@features/terminal/terminalTransport';
import type { TerminalRenderer } from '@features/terminal/renderer/terminalRendererTypes';
import type { TerminalRenderFrame } from '@shared/ipc/terminal-protocol';
import type { PtyControlEvent } from '@shared/ipc/pty';
import { proposeTerminalGrid } from '@features/terminal/renderer/terminalFont';
import { resizeObservers } from '../../../../test-utils/resizeObserver';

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
  it('measures grid, requests resize, filters stale frames and renders matching frame', async () => {
    const { transport, emitFrame } = makeTransport();
    const onResize = vi.fn();
    const onRendererChange = vi.fn();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        hostVisible
        fontFamily="monospace"
        fontSize={13}
        transport={transport}
        rendererOptions={rendererOptions}
        onResize={onResize}
        onRendererChange={onRendererChange}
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
    expect(onResize).toHaveBeenCalledWith(expected.cols, expected.rows);
    expect(onRendererChange).toHaveBeenCalledWith('webgl2');
    expect(container.querySelector('[data-terminal-view]')?.getAttribute('data-renderer')).toBe(
      'webgl2',
    );

    const fakeRenderer = rendererOptions.createRenderer.mock.results[0]?.value as TerminalRenderer;
    const renderMock = fakeRenderer.render as ReturnType<typeof vi.fn>;
    renderMock.mockClear();

    emitFrame(makeFrame(expected.cols - 5, expected.rows - 1, 'STALE'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(renderMock).not.toHaveBeenCalled();

    emitFrame(makeFrame(expected.cols, expected.rows, 'FRESH'));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(20);
    });
    expect(renderMock).toHaveBeenCalled();
    const drawn = renderMock.mock.calls.at(-1)?.[0] as { rowText: (y: number) => string };
    expect(drawn.rowText(0)).toContain('FRESH');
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

  it('forwards keyboard and paste input to transport and reports OSC/control events', async () => {
    const { transport, emitEvent } = makeTransport();
    const onCwd = vi.fn();
    const onTitle = vi.fn();
    const onBell = vi.fn();
    const { container } = render(
      <TerminalView
        sessionId="s1"
        transport={transport}
        rendererOptions={rendererOptions}
        onCwd={onCwd}
        onTitle={onTitle}
        onBell={onBell}
      />,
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

    act(() => {
      emitEvent({ kind: 'pwd', sessionId: 's1', cwd: 'C:\\work' });
      emitEvent({ kind: 'title', sessionId: 's1', title: 'Demo' });
      emitEvent({ kind: 'bell', sessionId: 's1' });
    });
    expect(onCwd).toHaveBeenCalledWith('C:\\work');
    expect(onTitle).toHaveBeenCalledWith('Demo');
    expect(onBell).toHaveBeenCalled();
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
});
