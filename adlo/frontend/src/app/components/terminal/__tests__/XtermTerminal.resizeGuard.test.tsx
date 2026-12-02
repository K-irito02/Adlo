import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, cleanup, act } from '@testing-library/react';
import { XtermTerminal } from '../XtermTerminal';
import { terminalXtermPool } from '@features/terminal/terminalXtermPool';
import { setWindowFocused } from '@features/terminal/terminalFitGuard';

class CapturingResizeObserver {
  static instances: CapturingResizeObserver[] = [];
  private callback: ResizeObserverCallback;
  constructor(callback: ResizeObserverCallback) {
    this.callback = callback;
    CapturingResizeObserver.instances.push(this);
  }
  observe() {}
  unobserve() {}
  disconnect() {}
  takeRecords(): ResizeObserverEntry[] {
    return [];
  }
  trigger() {
    this.callback([], this as unknown as ResizeObserver);
  }
}

/** 手动帧队列：测试自行决定何时执行一帧（控制器按 rAF 合并 fit）。 */
const rafQueue: FrameRequestCallback[] = [];
function flushFrame() {
  const batch = rafQueue.splice(0);
  batch.forEach((callback) => callback(0));
}

describe('XtermTerminal resize guard', () => {
  const fit = vi.fn();
  const proposeDimensions = vi.fn(() => ({ cols: 23, rows: 6 }));
  const hostEl = document.createElement('div');
  const entry = {
    sessionId: 'pty-test',
    hostEl,
    terminal: {
      onData: vi.fn(() => ({ dispose: vi.fn() })),
      attachCustomKeyEventHandler: vi.fn(),
      focus: vi.fn(),
      rows: 6,
      resize: vi.fn(),
      refresh: vi.fn(),
    },
    fitAddon: { fit, proposeDimensions },
  };

  beforeEach(() => {
    CapturingResizeObserver.instances = [];
    rafQueue.length = 0;
    vi.stubGlobal('ResizeObserver', CapturingResizeObserver);
    vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
      rafQueue.push(callback);
      return rafQueue.length;
    });
    vi.stubGlobal('cancelAnimationFrame', () => {});
    vi.spyOn(terminalXtermPool, 'acquire').mockReturnValue(entry as never);
    fit.mockClear();
    proposeDimensions.mockClear();
    proposeDimensions.mockReturnValue({ cols: 23, rows: 6 });
    setWindowFocused(true);
    Object.defineProperty(document, 'hidden', { configurable: true, value: false });
    document.body.innerHTML = '';
    hostEl.remove();
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    vi.useRealTimers();
    setWindowFocused(true);
    document.body.innerHTML = '';
  });

  function renderTerminal(onResize: (cols: number, rows: number) => void = () => {}) {
    const view = render(<XtermTerminal sessionId="pty-test" onResize={onResize} />);
    const outer = view.container.firstElementChild as HTMLElement;
    outer.appendChild(hostEl);
    Object.defineProperty(outer, 'clientWidth', { configurable: true, value: 800 });
    Object.defineProperty(outer, 'clientHeight', { configurable: true, value: 600 });
    return outer;
  }

  it('does not measure or report a tiny resize while the document is hidden (minimized)', () => {
    // 只伪造定时器，保留自建的 rAF 队列（flushFrame 需要）。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    Object.defineProperty(document, 'hidden', { configurable: true, value: true });
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);
    expect(observer).toBeDefined();
    act(() => {
      observer?.trigger();
      flushFrame();
      vi.advanceTimersByTime(200);
    });
    expect(proposeDimensions).not.toHaveBeenCalled();
    expect(onResize).not.toHaveBeenCalled();
  });

  it('skips measurement while the window is blurred, then re-measures and reports on focus', () => {
    // 只伪造定时器，保留自建的 rAF 队列（flushFrame 需要）。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    // 真实故障形态：最小化时 document.hidden 仍为 false，只有窗口失焦。
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);

    act(() => {
      window.dispatchEvent(new Event('blur'));
      observer?.trigger();
      flushFrame();
      vi.advanceTimersByTime(200);
    });
    expect(proposeDimensions).not.toHaveBeenCalled();
    expect(onResize).not.toHaveBeenCalled();

    act(() => {
      window.dispatchEvent(new Event('focus'));
      flushFrame();
      vi.advanceTimersByTime(200);
    });
    expect(onResize).toHaveBeenCalledTimes(1);
    expect(onResize).toHaveBeenCalledWith(23, 6);
  });

  it('skips measurement when the container has zero size (panel hidden / not laid out)', () => {
    // 只伪造定时器，保留自建的 rAF 队列（flushFrame 需要）。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const onResize = vi.fn();
    const outer = renderTerminal(onResize);
    Object.defineProperty(outer, 'clientWidth', { configurable: true, value: 0 });
    Object.defineProperty(outer, 'clientHeight', { configurable: true, value: 0 });
    const observer = CapturingResizeObserver.instances.at(-1);

    act(() => {
      observer?.trigger();
      flushFrame();
      vi.advanceTimersByTime(200);
    });
    expect(proposeDimensions).not.toHaveBeenCalled();
    expect(onResize).not.toHaveBeenCalled();
  });

  it('measures and reports once visible again', () => {
    // 只伪造定时器，保留自建的 rAF 队列（flushFrame 需要）。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);
    act(() => {
      observer?.trigger();
      flushFrame();
      vi.advanceTimersByTime(200);
    });
    expect(onResize).toHaveBeenCalledTimes(1);
    expect(onResize).toHaveBeenCalledWith(23, 6);
  });

  it('coalesces shell commits to the interval and reports the trailing size', () => {
    // 只伪造定时器，保留自建的 rAF 队列（flushFrame 需要）。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);

    // shell（普通缓冲区）：拖动帧立即同步网格与 PTY。
    act(() => {
      observer?.trigger();
      flushFrame();
    });
    expect(onResize).toHaveBeenCalledTimes(1);
    expect(onResize).toHaveBeenLastCalledWith(23, 6);

    proposeDimensions.mockReturnValue({ cols: 50, rows: 12 });
    act(() => {
      observer?.trigger();
      flushFrame();
      observer?.trigger();
      flushFrame();
      observer?.trigger();
      flushFrame();
    });
    // 提交间隔内的连续变化不立即上报（减少逐帧重排造成的左右抖动）。
    expect(onResize).toHaveBeenCalledTimes(1);

    act(() => {
      vi.advanceTimersByTime(200);
    });
    expect(onResize).toHaveBeenCalledTimes(2);
    expect(onResize).toHaveBeenLastCalledWith(50, 12);
  });
});
