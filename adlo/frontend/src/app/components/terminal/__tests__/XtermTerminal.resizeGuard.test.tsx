import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, cleanup, act } from '@testing-library/react';
import { XtermTerminal } from '../XtermTerminal';
import { terminalXtermPool } from '@features/terminal/terminalXtermPool';
import { TERMINAL_RENDERER_REFIT_MS } from '@features/terminal/terminalTiming';
import { TERMINAL_RESIZE_SETTLE_MS } from '@features/terminal/terminalResizeController';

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
  const proposeDimensions = vi.fn(() => ({ cols: 23, rows: 6 }));
  const hostEl = document.createElement('div');
  const terminalElement = document.createElement('div');
  let bufferType: 'normal' | 'alternate' = 'normal';
  const bufferListeners: ((next: { type: 'normal' | 'alternate' }) => void)[] = [];
  let webglAddon: { dispose: () => void } | undefined;
  const terminal = {
    onData: vi.fn(() => ({ dispose: vi.fn() })),
    attachCustomKeyEventHandler: vi.fn(),
    focus: vi.fn(),
    rows: 6,
    cols: 23,
    // xterm 真实实现：write 异步解析、回调在解析完成后触发（这里同步模拟）。
    write: vi.fn((_data: string, callback?: () => void) => {
      callback?.();
    }),
    resize: vi.fn((cols: number, rows: number) => {
      terminal.cols = cols;
      terminal.rows = rows;
    }),
    refresh: vi.fn(),
    element: terminalElement,
    buffer: {
      get active() {
        return { type: bufferType };
      },
      onBufferChange: (callback: (next: { type: 'normal' | 'alternate' }) => void) => {
        bufferListeners.push(callback);
        return { dispose: vi.fn() };
      },
    },
  };
  const entry = {
    sessionId: 'pty-test',
    hostEl,
    hostVisible: true,
    get webglAddon() {
      return webglAddon;
    },
    set webglAddon(next: { dispose: () => void } | undefined) {
      webglAddon = next;
    },
    terminal,
    fitAddon: { proposeDimensions },
    onGridApplied: undefined as ((cols: number, rows: number) => void) | undefined,
  };
  const poolInternals = terminalXtermPool as unknown as {
    pool: Map<string, unknown>;
  };
  const gridInternals = () =>
    terminalXtermPool.grid as unknown as {
      pendingGrid: Map<string, unknown>;
      gridScheduled: Set<string>;
    };

  beforeEach(() => {
    CapturingResizeObserver.instances = [];
    rafQueue.length = 0;
    bufferType = 'normal';
    bufferListeners.length = 0;
    webglAddon = undefined;
    terminalElement.style.visibility = '';
    terminal.cols = 23;
    terminal.rows = 6;
    terminal.write.mockClear();
    terminal.resize.mockClear();
    terminal.refresh.mockClear();
    entry.onGridApplied = undefined;
    entry.hostVisible = true;
    poolInternals.pool.set('pty-test', entry);
    gridInternals().pendingGrid.clear();
    gridInternals().gridScheduled.clear();
    (terminalXtermPool.pacer as unknown as { buffers: Map<string, string[]> }).buffers.clear();
    vi.stubGlobal('ResizeObserver', CapturingResizeObserver);
    vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
      rafQueue.push(callback);
      return rafQueue.length;
    });
    vi.stubGlobal('cancelAnimationFrame', () => {});
    vi.spyOn(terminalXtermPool, 'acquire').mockReturnValue(entry as never);
    proposeDimensions.mockClear();
    proposeDimensions.mockReturnValue({ cols: 23, rows: 6 });
    Object.defineProperty(document, 'hidden', { configurable: true, value: false });
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: 1024 });
    Object.defineProperty(window, 'innerHeight', { configurable: true, value: 768 });
    document.body.innerHTML = '';
    hostEl.remove();
  });

  afterEach(() => {
    cleanup();
    poolInternals.pool.delete('pty-test');
    gridInternals().pendingGrid.clear();
    gridInternals().gridScheduled.clear();
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    vi.useRealTimers();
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

  it('flushes buffered output before scheduling the grid commit (order guard)', () => {
    // 回归：删掉 terminalXtermPool.applyGrid 入口的 pacer.flushSync 调用时，
    // 合批缓冲里的旧几何帧会排在空写入之后，下面的 write 顺序断言变红。
    // 不 spy 包装节奏器的 flushSync：那会让本用例无法验证真实的写入顺序。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    proposeDimensions.mockReturnValue({ cols: 30, rows: 10 });
    (terminalXtermPool.pacer as unknown as { buffers: Map<string, string[]> }).buffers.set(
      'pty-test',
      ['old-frame'],
    );
    renderTerminal();
    const observer = CapturingResizeObserver.instances.at(-1);
    act(() => {
      observer?.trigger();
      flushFrame();
      // 拖拽冻结：尺寸稳定 120ms 后才提交网格。
      vi.advanceTimersByTime(TERMINAL_RESIZE_SETTLE_MS);
    });
    const writes = terminal.write.mock.calls.map((call) => call[0]);
    const oldFrame = writes.indexOf('old-frame');
    expect(oldFrame, `writes: ${JSON.stringify(writes)}`).toBeGreaterThanOrEqual(0);
    // 先落地旧几何输出，再把「提交网格」排到解析队列末尾。
    expect(oldFrame).toBeLessThan(writes.indexOf(''));
    expect(entry.terminal.resize).toHaveBeenCalledWith(30, 10);
  });

  it('defers the grid resize until xterm has parsed the pending output (async parser)', () => {
    // 真实 xterm 的 write() 是异步解析（WriteBuffer 分片）；resize 若插在解析中途，
    // 旧几何的字节会落进新网格，留下应用模型之外的残留单元格。删掉池里的排队
    // （直接同步 resize）时，本用例必须变红。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const callbacks: (() => void)[] = [];
    terminal.write.mockImplementation((_data: string, callback?: () => void) => {
      if (callback) {
        callbacks.push(callback);
      }
    });
    proposeDimensions.mockReturnValue({ cols: 30, rows: 10 });
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);
    act(() => {
      observer?.trigger();
      flushFrame();
    });
    expect(entry.terminal.resize).not.toHaveBeenCalled();
    expect(onResize).not.toHaveBeenCalled();

    act(() => {
      // 冻结窗口结束才提交网格（并把空写入排进解析队列）。
      vi.advanceTimersByTime(TERMINAL_RESIZE_SETTLE_MS);
    });
    expect(entry.terminal.resize).not.toHaveBeenCalled();
    act(() => {
      callbacks.splice(0).forEach((callback) => callback());
    });
    expect(entry.terminal.resize).toHaveBeenCalledWith(30, 10);
    // 网格生效后立即上报 PTY（不做延迟去抖）：上报必须晚于网格生效，
    // 先上报会让应用在旧网格上重绘。
    expect(onResize).toHaveBeenCalledWith(30, 10);
    expect(entry.terminal.resize.mock.invocationCallOrder[0]).toBeLessThan(
      onResize.mock.invocationCallOrder[0],
    );
  });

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

  it('does not skip measurement when DOM blur fires without a paired focus (titlebar drag/maximize)', () => {
    // 本用例模拟 DOM blur 无成对 focus；fit 门控不包含 focus，尺寸变化照常提交。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);

    act(() => {
      window.dispatchEvent(new Event('blur'));
      proposeDimensions.mockReturnValue({ cols: 100, rows: 30 });
      observer?.trigger();
      flushFrame();
      vi.advanceTimersByTime(TERMINAL_RESIZE_SETTLE_MS);
    });
    expect(onResize).toHaveBeenCalledTimes(1);
    expect(onResize).toHaveBeenCalledWith(100, 30);
  });

  it('skips measurement while viewport is collapsed (minimized), then re-measures after restore', () => {
    // 真实最小化形态：WebView2 document.hidden 仍为 false，但视口坍缩到 144×19
    // （CSS 最小尺寸把容器托到 200×120，直接 fit 会得到 23×6 的极小网格）。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    Object.defineProperty(window, 'innerWidth', { configurable: true, value: 144 });
    Object.defineProperty(window, 'innerHeight', { configurable: true, value: 19 });
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);

    act(() => {
      observer?.trigger();
      flushFrame();
      vi.advanceTimersByTime(200);
    });
    expect(proposeDimensions).not.toHaveBeenCalled();
    expect(onResize).not.toHaveBeenCalled();

    act(() => {
      Object.defineProperty(window, 'innerWidth', { configurable: true, value: 1280 });
      Object.defineProperty(window, 'innerHeight', { configurable: true, value: 800 });
      proposeDimensions.mockReturnValue({ cols: 80, rows: 30 });
      window.dispatchEvent(new Event('resize'));
      flushFrame();
      vi.advanceTimersByTime(TERMINAL_RESIZE_SETTLE_MS);
    });
    expect(onResize).toHaveBeenCalledTimes(1);
    expect(onResize).toHaveBeenCalledWith(80, 30);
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
    Object.defineProperty(document, 'hidden', { configurable: true, value: true });
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);
    act(() => {
      observer?.trigger();
      flushFrame();
      vi.advanceTimersByTime(200);
    });
    expect(proposeDimensions).not.toHaveBeenCalled();
    expect(onResize).not.toHaveBeenCalled();

    act(() => {
      Object.defineProperty(document, 'hidden', { configurable: true, value: false });
      proposeDimensions.mockReturnValue({ cols: 80, rows: 30 });
      document.dispatchEvent(new Event('visibilitychange'));
      flushFrame();
      // 冻结 120ms 后提交网格；网格生效后立即上报 PTY。
      vi.advanceTimersByTime(TERMINAL_RESIZE_SETTLE_MS);
    });
    expect(onResize).toHaveBeenCalledTimes(1);
    expect(onResize).toHaveBeenCalledWith(80, 30);
  });

  it('coalesces shell commits to the settle interval and reports the trailing size', () => {
    // 只伪造定时器，保留自建的 rAF 队列（flushFrame 需要）。
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const onResize = vi.fn();
    renderTerminal(onResize);
    const observer = CapturingResizeObserver.instances.at(-1);

    // shell（普通缓冲区）：拖拽期间冻结网格，稳定 120ms 提交，网格生效后立即上报 PTY。
    act(() => {
      observer?.trigger();
      flushFrame();
    });
    expect(onResize).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(TERMINAL_RESIZE_SETTLE_MS);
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
    // 连续变化期间网格与上报都冻结（避免提示符折行点左右抖动）。
    expect(onResize).toHaveBeenCalledTimes(1);
    expect(entry.terminal.resize).toHaveBeenCalledTimes(0);

    act(() => {
      vi.advanceTimersByTime(TERMINAL_RESIZE_SETTLE_MS);
    });
    expect(entry.terminal.resize).toHaveBeenCalledWith(50, 12);
    expect(onResize).toHaveBeenCalledTimes(2);
    expect(onResize).toHaveBeenLastCalledWith(50, 12);
  });

  it('aligns the renderer with the current buffer on mount', () => {
    const enable = vi.spyOn(terminalXtermPool, 'enableWebgl');
    const disable = vi.spyOn(terminalXtermPool, 'disableWebgl');
    renderTerminal();
    // shell 缓冲区：重挂时确保回到 DOM 渲染器（离屏期间可能进过 TUI）。
    expect(disable).toHaveBeenCalledWith('pty-test');
    expect(enable).not.toHaveBeenCalled();
  });

  it('switches to WebGL when the buffer enters the alternate screen and refits', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const enable = vi.spyOn(terminalXtermPool, 'enableWebgl').mockImplementation(() => {
      webglAddon = { dispose: vi.fn() };
    });
    vi.spyOn(terminalXtermPool, 'disableWebgl').mockImplementation(() => {
      webglAddon = undefined;
    });
    renderTerminal();

    act(() => {
      bufferType = 'alternate';
      bufferListeners.forEach((callback) => callback({ type: 'alternate' }));
    });
    expect(enable).toHaveBeenCalledWith('pty-test');
    // 切换后补 fit：refit 的 rAF 先请求，再由下一帧测量并进入 TUI 冻结提交。
    proposeDimensions.mockReturnValue({ cols: 100, rows: 30 });
    act(() => {
      flushFrame();
      flushFrame();
      vi.advanceTimersByTime(120);
      flushFrame();
    });
    expect(entry.terminal.resize).toHaveBeenCalledWith(100, 30);
  });

  it('hides the WebGL canvas for one frame when committing a TUI resize', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    vi.spyOn(terminalXtermPool, 'enableWebgl').mockImplementation(() => {
      webglAddon = { dispose: vi.fn() };
    });
    vi.spyOn(terminalXtermPool, 'disableWebgl').mockImplementation(() => {
      webglAddon = undefined;
    });
    renderTerminal();

    act(() => {
      bufferType = 'alternate';
      bufferListeners.forEach((callback) => callback({ type: 'alternate' }));
    });
    proposeDimensions.mockReturnValue({ cols: 100, rows: 30 });
    const observer = CapturingResizeObserver.instances.at(-1);
    act(() => {
      observer?.trigger();
      flushFrame();
    });
    act(() => {
      vi.advanceTimersByTime(200);
    });

    // TUI 冻结结束提交：先隐藏画布等下一帧渲染完成。
    expect(entry.terminal.resize).toHaveBeenCalledWith(100, 30);
    expect(terminalElement.style.visibility).toBe('hidden');
    act(() => {
      flushFrame();
    });
    expect(terminalElement.style.visibility).toBe('');
  });

  it('宿主不可见时释放 WebGL，隐藏期间缓冲区切换不重建，恢复可见后重新启用', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const enable = vi.spyOn(terminalXtermPool, 'enableWebgl').mockImplementation(() => {
      webglAddon = { dispose: vi.fn() };
    });
    const disable = vi.spyOn(terminalXtermPool, 'disableWebgl').mockImplementation(() => {
      webglAddon = undefined;
    });
    const view = render(<XtermTerminal sessionId="pty-test" hostVisible />);
    const outer = view.container.firstElementChild as HTMLElement;
    outer.appendChild(hostEl);
    Object.defineProperty(outer, 'clientWidth', { configurable: true, value: 800 });
    Object.defineProperty(outer, 'clientHeight', { configurable: true, value: 600 });
    act(() => {
      bufferType = 'alternate';
      bufferListeners.forEach((callback) => callback({ type: 'alternate' }));
    });
    expect(enable).toHaveBeenCalledWith('pty-test');
    // 清掉初始渲染器切换已排队的 refit，避免干扰后面的恢复路径断言。
    act(() => {
      flushFrame();
      vi.advanceTimersByTime(TERMINAL_RENDERER_REFIT_MS);
      flushFrame();
    });
    proposeDimensions.mockClear();
    enable.mockClear();
    disable.mockClear();

    view.rerender(<XtermTerminal sessionId="pty-test" hostVisible={false} />);
    expect(disable).toHaveBeenCalledWith('pty-test');

    disable.mockClear();
    enable.mockClear();
    act(() => {
      bufferListeners.forEach((callback) => callback({ type: 'alternate' }));
      flushFrame();
      vi.advanceTimersByTime(TERMINAL_RENDERER_REFIT_MS);
      flushFrame();
    });
    expect(enable).not.toHaveBeenCalled();

    view.rerender(<XtermTerminal sessionId="pty-test" hostVisible />);
    expect(enable).toHaveBeenCalledWith('pty-test');
    proposeDimensions.mockClear();
    act(() => {
      flushFrame();
      vi.advanceTimersByTime(TERMINAL_RENDERER_REFIT_MS);
      flushFrame();
    });
    expect(proposeDimensions).toHaveBeenCalled();
  });

  it('文档隐藏转可见时恢复 WebGL 并延迟 refit', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
    const enable = vi.spyOn(terminalXtermPool, 'enableWebgl').mockImplementation(() => {
      webglAddon = { dispose: vi.fn() };
    });
    const disable = vi.spyOn(terminalXtermPool, 'disableWebgl').mockImplementation(() => {
      webglAddon = undefined;
    });
    const view = render(<XtermTerminal sessionId="pty-test" hostVisible />);
    const outer = view.container.firstElementChild as HTMLElement;
    outer.appendChild(hostEl);
    Object.defineProperty(outer, 'clientWidth', { configurable: true, value: 800 });
    Object.defineProperty(outer, 'clientHeight', { configurable: true, value: 600 });
    act(() => {
      bufferType = 'alternate';
      bufferListeners.forEach((callback) => callback({ type: 'alternate' }));
      flushFrame();
      vi.advanceTimersByTime(TERMINAL_RENDERER_REFIT_MS);
      flushFrame();
    });
    enable.mockClear();
    disable.mockClear();

    Object.defineProperty(document, 'hidden', { configurable: true, value: true });
    act(() => {
      document.dispatchEvent(new Event('visibilitychange'));
    });
    expect(disable).toHaveBeenCalledWith('pty-test');
    act(() => {
      flushFrame();
      vi.advanceTimersByTime(TERMINAL_RENDERER_REFIT_MS);
      flushFrame();
    });

    enable.mockClear();
    Object.defineProperty(document, 'hidden', { configurable: true, value: false });
    act(() => {
      document.dispatchEvent(new Event('visibilitychange'));
    });
    expect(enable).toHaveBeenCalledWith('pty-test');
    // 第一次 flushFrame 只覆盖可见性恢复的立即 requestFit；之后清空，验证延迟 refit 再测一次。
    act(() => {
      flushFrame();
    });
    proposeDimensions.mockClear();
    act(() => {
      vi.advanceTimersByTime(TERMINAL_RENDERER_REFIT_MS);
      flushFrame();
    });
    expect(proposeDimensions).toHaveBeenCalled();
  });

  it('卸载窗格时把宿主登记为不可见（后台标签降级）', () => {
    const view = render(<XtermTerminal sessionId="pty-test" />);
    expect(terminalXtermPool.getHostVisible('pty-test')).toBe(true);
    view.unmount();
    expect(terminalXtermPool.getHostVisible('pty-test')).toBe(false);
  });

  it('先 release 再卸载时不会写回残留不可见键（未知 id 默认可见）', () => {
    const view = render(<XtermTerminal sessionId="pty-test" hostVisible={false} />);
    expect(terminalXtermPool.getHostVisible('pty-test')).toBe(false);
    terminalXtermPool.release('pty-test');
    expect(terminalXtermPool.getHostVisible('pty-test')).toBe(true);
    view.unmount();
    expect(terminalXtermPool.getHostVisible('pty-test')).toBe(true);
  });
});
