import { describe, expect, it, vi } from 'vitest';
import type { Terminal } from '@xterm/xterm';
import { useAppStore } from '@stores/slicedStore';
import { recordOutputFrame, snapshotTerminalPerf } from '../terminalPerfCounters';
import { terminalXtermPool } from '../terminalXtermPool';

const xtermMock = vi.hoisted(() => ({
  writes: [] as string[],
  callbacks: [] as (() => void)[],
  deferWriteCallbacks: false,
  failNextWrites: 0,
  disposed: 0,
  options: [] as Record<string, unknown>[],
}));

const reflowMock = vi.hoisted(() => ({ install: vi.fn() }));

vi.mock('../xtermCursorReflow', () => ({
  installCursorLineReflowPatch: reflowMock.install,
}));

vi.mock('@xterm/xterm', () => ({
  Terminal: class {
    options: Record<string, unknown> = {};
    constructor(options: Record<string, unknown> = {}) {
      this.options = { ...options };
      xtermMock.options.push(options);
    }
    loadAddon(): void {}
    open(): void {}
    write(data: string, callback?: () => void): void {
      if (xtermMock.failNextWrites > 0) {
        xtermMock.failNextWrites -= 1;
        throw new Error('simulated write failure');
      }
      xtermMock.writes.push(data);
      if (!callback) {
        return;
      }
      if (xtermMock.deferWriteCallbacks) {
        xtermMock.callbacks.push(callback);
      } else {
        callback();
      }
    }
    resize(): void {}
    dispose(): void {
      xtermMock.disposed += 1;
    }
  },
}));

vi.mock('@xterm/addon-fit', () => ({
  FitAddon: class {
    fit(): void {}
    proposeDimensions(): { cols: number; rows: number } {
      return { cols: 80, rows: 24 };
    }
  },
}));

vi.mock('@xterm/addon-web-links', () => ({ WebLinksAddon: class {} }));
vi.mock('@xterm/addon-webgl', () => ({
  WebglAddon: class {
    onContextLoss(): void {}
    dispose(): void {}
  },
}));

function fakeTerminal(): Terminal {
  return { write: vi.fn() } as unknown as Terminal;
}

function flushPending(sessionId: string, terminal: Terminal): void {
  (
    terminalXtermPool as unknown as { flushPending: (id: string, t: Terminal) => void }
  ).flushPending(sessionId, terminal);
}

/** 节奏器的私有账本（与池边界：写队列属于节奏器，不再挂在池上）。 */
interface PacerInternals {
  buffers: Map<string, string[]>;
  bytes: Map<string, number>;
  scheduled: Set<string>;
  enqueue(id: string, data: string): void;
  flushScheduled(id: string): void;
}

function pacerInternals(): PacerInternals {
  return terminalXtermPool.pacer as unknown as PacerInternals;
}

/** 网格提交器的私有账本（队列状态已从池搬到 committer）。 */
interface GridInternals {
  pendingGrid: Map<string, { cols: number; rows: number }>;
  gridScheduled: Set<string>;
}

function gridInternals(): GridInternals {
  return terminalXtermPool.grid as unknown as GridInternals;
}

describe('terminalXtermPool 输出缓冲与尺寸测量', () => {
  it('池条目不存在时缓冲输出，flush 时一次性补写并清空', () => {
    const sessionId = 'pool-test-buffer';
    const terminal = fakeTerminal();

    terminalXtermPool.write(sessionId, 'PS ');
    terminalXtermPool.write(sessionId, '> ');
    expect(terminal.write).not.toHaveBeenCalled();

    flushPending(sessionId, terminal);
    expect(terminal.write).toHaveBeenCalledTimes(1);
    expect(terminal.write).toHaveBeenCalledWith('PS > ');

    // 已清空：再次 flush 不重复补写
    flushPending(sessionId, terminal);
    expect(terminal.write).toHaveBeenCalledTimes(1);
  });

  it('rekey 把旧会话实例改名给新会话并用 RIS 清屏，避免重建 xterm', () => {
    const entry = {
      terminal: { reset: vi.fn(), write: vi.fn() },
      fitAddon: {},
      hostEl: document.createElement('div'),
      sessionId: 'pool-test-rekey-old',
    };
    const internals = terminalXtermPool as unknown as {
      pool: Map<string, typeof entry>;
    };
    internals.pool.set('pool-test-rekey-old', entry);

    expect(terminalXtermPool.rekey('pool-test-rekey-old', 'pool-test-rekey-new')).toBe(true);
    expect(entry.terminal.reset).not.toHaveBeenCalled();
    expect(entry.terminal.write).toHaveBeenCalledWith('\x1bc', expect.any(Function));
    // RIS 会重建 Buffer：回调必须重新安装光标行补丁，否则复用窗格 resize 时光标丢失。
    const risCallback = entry.terminal.write.mock.calls.find(([data]) => data === '\x1bc')?.[1];
    risCallback?.();
    expect(reflowMock.install).toHaveBeenCalledWith(entry.terminal);
    expect(entry.sessionId).toBe('pool-test-rekey-new');
    expect(internals.pool.get('pool-test-rekey-new')).toBe(entry);
    expect(internals.pool.has('pool-test-rekey-old')).toBe(false);

    internals.pool.delete('pool-test-rekey-new');
  });

  it('rekey 前有待刷新的 writeBuffers 时先同步落地再写 RIS，避免丢输出', () => {
    const writes: string[] = [];
    const entry = {
      terminal: {
        reset: vi.fn(),
        write: vi.fn((data: string) => {
          writes.push(data);
        }),
      },
      fitAddon: {},
      hostEl: document.createElement('div'),
      sessionId: 'pool-test-rekey-buf-old',
    };
    const internals = terminalXtermPool as unknown as {
      pool: Map<string, typeof entry>;
    };
    const pacer = pacerInternals();
    internals.pool.set('pool-test-rekey-buf-old', entry);
    pacer.buffers.set('pool-test-rekey-buf-old', ['A', 'B']);
    pacer.scheduled.add('pool-test-rekey-buf-old');

    expect(terminalXtermPool.rekey('pool-test-rekey-buf-old', 'pool-test-rekey-buf-new')).toBe(
      true,
    );

    expect(writes).toEqual(['AB', '\x1bc']);
    expect(pacer.buffers.has('pool-test-rekey-buf-old')).toBe(false);
    expect(pacer.scheduled.has('pool-test-rekey-buf-old')).toBe(false);
    expect(entry.sessionId).toBe('pool-test-rekey-buf-new');
    internals.pool.delete('pool-test-rekey-buf-new');
  });

  it('rekey 清掉旧会话的 pendingGrid / gridScheduled（不把调度状态留在失效键上）', () => {
    const terminal = {
      cols: 80,
      rows: 24,
      write: vi.fn((_data: string, callback?: () => void) => {
        callback?.();
      }),
      resize: vi.fn((cols: number, rows: number) => {
        terminal.cols = cols;
        terminal.rows = rows;
      }),
      refresh: vi.fn(),
      buffer: { active: { type: 'normal' } },
      element: document.createElement('div'),
    };
    const entry = {
      terminal,
      fitAddon: { proposeDimensions: () => ({ cols: 100, rows: 30 }) },
      hostEl: document.createElement('div'),
      sessionId: 'pool-test-grid-old',
      onGridApplied: vi.fn(),
    };
    const internals = terminalXtermPool as unknown as {
      pool: Map<string, typeof entry>;
    };
    const grid = gridInternals();
    internals.pool.set('pool-test-grid-old', entry);
    grid.pendingGrid.set('pool-test-grid-old', { cols: 100, rows: 30 });
    grid.gridScheduled.add('pool-test-grid-old');

    expect(terminalXtermPool.rekey('pool-test-grid-old', 'pool-test-grid-new')).toBe(true);

    expect(grid.pendingGrid.has('pool-test-grid-old')).toBe(false);
    expect(grid.gridScheduled.has('pool-test-grid-old')).toBe(false);

    // 这里刻意断言内部表：清理守护的就是「旧键上的待提交状态」，它在行为上只表现为
    // 回调触发前多留两条键（回调会自清），没有可从公共入口观察到的差异。
    // 删掉 rekey 里的清理时，上面两条断言变红。
    terminalXtermPool.applyGrid('pool-test-grid-new', 90, 20);
    expect(terminal.resize).toHaveBeenCalledWith(90, 20);

    internals.pool.delete('pool-test-grid-new');
    grid.pendingGrid.delete('pool-test-grid-new');
    grid.gridScheduled.delete('pool-test-grid-new');
  });

  it('连续 applyGrid 只排一次提交，并用最后一帧尺寸', () => {
    const callbacks: (() => void)[] = [];
    const terminal = {
      cols: 80,
      rows: 24,
      write: vi.fn((_data: string, callback?: () => void) => {
        if (callback) {
          callbacks.push(callback);
        }
      }),
      resize: vi.fn((cols: number, rows: number) => {
        terminal.cols = cols;
        terminal.rows = rows;
      }),
      refresh: vi.fn(),
      buffer: { active: { type: 'normal' } },
      element: document.createElement('div'),
    };
    const entry = {
      terminal,
      fitAddon: { proposeDimensions: () => ({ cols: 80, rows: 24 }) },
      hostEl: document.createElement('div'),
      sessionId: 'pool-test-grid-coalesce',
      onGridApplied: vi.fn(),
    };
    const internals = terminalXtermPool as unknown as {
      pool: Map<string, typeof entry>;
    };
    const grid = gridInternals();
    internals.pool.set('pool-test-grid-coalesce', entry);

    terminalXtermPool.applyGrid('pool-test-grid-coalesce', 100, 24);
    terminalXtermPool.applyGrid('pool-test-grid-coalesce', 110, 24);
    terminalXtermPool.applyGrid('pool-test-grid-coalesce', 120, 24);

    // 删掉 committer 的合并时：下面会多次 resize，且最后一帧可能不是 120。
    expect(callbacks).toHaveLength(1);
    callbacks.splice(0).forEach((callback) => callback());
    expect(terminal.resize).toHaveBeenCalledTimes(1);
    expect(terminal.resize).toHaveBeenCalledWith(120, 24);
    // 网格生效后立即上报 PTY（不做延迟去抖）：否则 shell 会在旧宽度上处理后续按键。
    expect(entry.onGridApplied).toHaveBeenCalledWith(120, 24);

    internals.pool.delete('pool-test-grid-coalesce');
    grid.pendingGrid.delete('pool-test-grid-coalesce');
    grid.gridScheduled.delete('pool-test-grid-coalesce');
  });

  it('rekey 找不到旧实例时返回 false，并丢弃该 sessionId 的计数', () => {
    const hasCounters = () =>
      snapshotTerminalPerf().sessions.some((s) => s.sessionId === 'pool-test-missing');
    recordOutputFrame('pool-test-missing', 12);
    expect(hasCounters()).toBe(true);

    expect(terminalXtermPool.rekey('pool-test-missing', 'pool-test-missing-2')).toBe(false);
    expect(hasCounters()).toBe(false);
  });

  it('applyGrid 先落地该会话的合批输出，再把空写入排到解析队列（防旧几何字节落进新网格）', () => {
    const sessionId = 'pool-test-flush-before-resize';
    const writes: string[] = [];
    const terminal = {
      cols: 80,
      rows: 24,
      write: vi.fn((data: string, callback?: () => void) => {
        writes.push(data);
        callback?.();
      }),
      resize: vi.fn((cols: number, rows: number) => {
        terminal.cols = cols;
        terminal.rows = rows;
      }),
      refresh: vi.fn(),
      buffer: { active: { type: 'normal' } },
      element: document.createElement('div'),
    };
    const entry = {
      terminal,
      fitAddon: { proposeDimensions: () => ({ cols: 100, rows: 30 }) },
      hostEl: document.createElement('div'),
      sessionId,
      onGridApplied: vi.fn(),
    };
    const internals = terminalXtermPool as unknown as {
      pool: Map<string, typeof entry>;
    };
    const pacer = pacerInternals();
    const grid = gridInternals();
    internals.pool.set(sessionId, entry);
    pacer.buffers.set(sessionId, ['old-frame-a', 'old-frame-b']);
    pacer.scheduled.add(sessionId);

    // 删掉 applyGrid 入口的 flushSync 时：'old-frame…' 落到空写入之后，顺序断言变红。
    terminalXtermPool.applyGrid(sessionId, 100, 30);

    expect(writes).toEqual(['old-frame-aold-frame-b', '']);
    expect(entry.terminal.resize).toHaveBeenCalledWith(100, 30);
    // 已落地：缓冲与待刷标记都清空，后续 rAF 不会再重复写一遍。
    expect(pacer.buffers.has(sessionId)).toBe(false);
    expect(pacer.scheduled.has(sessionId)).toBe(false);

    internals.pool.delete(sessionId);
    grid.pendingGrid.delete(sessionId);
    grid.gridScheduled.delete(sessionId);
  });

  it('setFontSize 按新度量的网格收敛并上报 PTY（字号改网格必须通知）', () => {
    const sessionId = 'pool-test-font-size';
    const terminal = {
      options: { fontSize: 13 },
      cols: 80,
      rows: 24,
      write: (_data: string, callback?: () => void) => {
        callback?.();
      },
      resize(this: { cols: number; rows: number }, cols: number, rows: number) {
        this.cols = cols;
        this.rows = rows;
      },
      refresh: vi.fn(),
      buffer: { active: { type: 'normal' } },
      element: document.createElement('div'),
    };
    const hostEl = document.createElement('div');
    Object.defineProperty(hostEl, 'clientWidth', { configurable: true, value: 400 });
    Object.defineProperty(hostEl, 'clientHeight', { configurable: true, value: 200 });
    const entry = {
      terminal,
      fitAddon: { proposeDimensions: () => ({ cols: 100, rows: 30 }) },
      hostEl,
      sessionId,
      onGridApplied: vi.fn(),
    };
    const internals = terminalXtermPool as unknown as {
      pool: Map<string, typeof entry>;
    };
    const grid = gridInternals();
    internals.pool.set(sessionId, entry);

    terminalXtermPool.setFontSize(18);

    expect(terminal.options.fontSize).toBe(18);
    // 删掉 setFontSize 里的 requestFit 时：网格不变、PTY 也收不到新尺寸（本用例变红）。
    expect(terminal.cols).toBe(100);
    expect(terminal.rows).toBe(30);
    // 网格生效后立即上报（与拖动冻结解耦，不再有 250ms 延迟窗口）。
    expect(entry.onGridApplied).toHaveBeenCalledWith(100, 30);

    internals.pool.delete(sessionId);
    grid.pendingGrid.delete(sessionId);
    grid.gridScheduled.delete(sessionId);
  });

  it('acquire 为实时实例打开 reflowCursorLine 并安装光标行补丁', () => {
    const sessionId = 'pool-test-reflow-wiring';
    const container = document.createElement('div');
    document.body.appendChild(container);
    xtermMock.options.length = 0;

    const entry = terminalXtermPool.acquire(sessionId, container);

    expect(xtermMock.options.at(-1)).toMatchObject({ reflowCursorLine: true });
    expect(reflowMock.install).toHaveBeenCalledWith(entry.terminal);
    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('acquire 把池条目建立前的缓冲补写到新实例（公共路径）', () => {
    const sessionId = 'pool-test-acquire';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);

    terminalXtermPool.write(sessionId, 'hello');
    terminalXtermPool.acquire(sessionId, container);

    expect(xtermMock.writes).toContain('hello');
    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('dropPending 丢弃缓冲后 acquire 不再补写', () => {
    const sessionId = 'pool-test-drop';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);

    terminalXtermPool.write(sessionId, 'stale');
    terminalXtermPool.dropPending(sessionId);
    terminalXtermPool.acquire(sessionId, container);

    expect(xtermMock.writes).not.toContain('stale');
    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('rekey 找不到旧条目时清掉旧 key 缓冲（旧 key acquire 不再补写）', () => {
    const from = 'pool-test-rekey-missing-old';
    const to = 'pool-test-rekey-missing-new';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);

    terminalXtermPool.write(from, 'stale');
    terminalXtermPool.setHostVisible(from, true);
    expect(terminalXtermPool.rekey(from, to)).toBe(false);
    // 条目不存在：清掉旧键后未知 id 回到默认可见，不留墓碑。
    expect(terminalXtermPool.getHostVisible(from)).toBe(true);
    terminalXtermPool.acquire(from, container);

    expect(xtermMock.writes).not.toContain('stale');
    terminalXtermPool.release(from);
    container.remove();
  });

  it('acquire 命中已存在条目时补写缓冲（rekey 竞态）', () => {
    const oldId = 'pool-test-existing-old';
    const newId = 'pool-test-existing-new';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);

    terminalXtermPool.acquire(oldId, container);
    terminalXtermPool.setHostVisible(oldId, true);
    terminalXtermPool.write(newId, 'late-first-prompt');
    terminalXtermPool.rekey(oldId, newId);
    // 旧键删除（回到默认可见），新键保持不可见直到新视图挂载上报。
    expect(terminalXtermPool.getHostVisible(oldId)).toBe(true);
    expect(terminalXtermPool.getHostVisible(newId)).toBe(false);
    terminalXtermPool.acquire(newId, container);

    expect(xtermMock.writes).toContain('late-first-prompt');
    terminalXtermPool.release(newId);
    container.remove();
  });

  it('measureDimensions 复用离屏宿主、同步字号并在字号变化时重建', () => {
    const internals = terminalXtermPool as unknown as {
      measureEntry: {
        hostEl: HTMLDivElement;
        fontSize: number;
        terminal: { options: Record<string, unknown> };
      } | null;
    };
    const first = terminalXtermPool.measureDimensions(640, 480);
    expect(first).toEqual({ cols: 80, rows: 24 });
    const hostEl = internals.measureEntry?.hostEl;
    expect(hostEl).toBeTruthy();

    const second = terminalXtermPool.measureDimensions(320, 240);
    expect(second).toEqual({ cols: 80, rows: 24 });
    expect(internals.measureEntry?.hostEl).toBe(hostEl);

    terminalXtermPool.setFontSize(18);
    expect(internals.measureEntry?.terminal.options.fontSize).toBe(18);
    expect(internals.measureEntry?.fontSize).toBe(18);

    // store 字号变化 → measureDimensions 重建离屏实例（旧宿主释放 + 新宿主）
    const hostBeforeFontChange = internals.measureEntry?.hostEl;
    const disposedBefore = xtermMock.disposed;
    useAppStore.setState({ terminalFontSize: 20 });
    terminalXtermPool.measureDimensions(640, 480);
    expect(internals.measureEntry?.hostEl).not.toBe(hostBeforeFontChange);
    expect(hostBeforeFontChange?.isConnected).toBe(false);
    expect(xtermMock.disposed).toBe(disposedBefore + 1);
    expect(internals.measureEntry?.fontSize).toBe(20);
  });

  it('池条目已存在时 write 走合批落地（TEST 环境同步生效）', () => {
    const sessionId = 'pool-test-direct';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);

    terminalXtermPool.write(sessionId, 'direct');

    expect(xtermMock.writes).toContain('direct');
    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('待写字节数 O(1) 维护：只入队不落地，攒够预算一次交给 xterm', () => {
    const sessionId = 'pool-test-byte-cap';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    const internals = pacerInternals();
    const chunk = 'a'.repeat(64 * 1024);
    for (let i = 0; i < 3; i += 1) {
      internals.enqueue(sessionId, chunk);
    }
    expect(internals.bytes.get(sessionId)).toBe(3 * chunk.length);
    expect(xtermMock.writes).toHaveLength(0);

    internals.flushScheduled(sessionId);
    expect(xtermMock.writes).toHaveLength(1);
    expect(xtermMock.writes[0]).toHaveLength(3 * chunk.length);
    expect(internals.bytes.has(sessionId)).toBe(false);

    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('可见会话按 256 KiB 预算分批落地，积压留到下一帧', () => {
    const sessionId = 'pool-test-budget-visible';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    const internals = pacerInternals();
    const chunk = 'a'.repeat(64 * 1024);
    for (let i = 0; i < 10; i += 1) {
      internals.enqueue(sessionId, chunk); // 640 KiB
    }

    internals.flushScheduled(sessionId);
    expect(xtermMock.writes[0]).toHaveLength(256 * 1024);
    expect(internals.bytes.get(sessionId)).toBe(384 * 1024);

    internals.flushScheduled(sessionId);
    expect(xtermMock.writes[1]).toHaveLength(256 * 1024);
    expect(internals.bytes.get(sessionId)).toBe(128 * 1024);

    internals.flushScheduled(sessionId);
    expect(xtermMock.writes[2]).toHaveLength(128 * 1024);
    expect(internals.bytes.has(sessionId)).toBe(false);

    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('不可见会话按 8 KiB 预算降级，切回可见后按可见预算追平', () => {
    const sessionId = 'pool-test-budget-hidden';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    const internals = pacerInternals();
    terminalXtermPool.setHostVisible(sessionId, false);
    internals.enqueue(sessionId, 'b'.repeat(100 * 1024));
    internals.flushScheduled(sessionId);
    expect(xtermMock.writes[0]).toHaveLength(8 * 1024);
    expect(internals.bytes.get(sessionId)).toBe(92 * 1024);

    // 切回可见：同样一次落地吃掉剩余全部。
    terminalXtermPool.setHostVisible(sessionId, true);
    internals.flushScheduled(sessionId);
    expect(xtermMock.writes[1]).toHaveLength(92 * 1024);

    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('预算切分不撕开代理对（emoji 不会被截成孤立高代理）', () => {
    const sessionId = 'pool-test-budget-surrogate';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    const internals = pacerInternals();
    terminalXtermPool.setHostVisible(sessionId, false);
    // 让 8 KiB 预算边界正好落在 😀 的两个码元之间。
    const chunk = 'a'.repeat(8191) + '😀' + 'c'.repeat(64);
    internals.enqueue(sessionId, chunk);
    internals.flushScheduled(sessionId);
    const written = xtermMock.writes[0] ?? '';
    expect(written).toHaveLength(8193);
    const last = written.charCodeAt(written.length - 1);
    expect(last >= 0xdc00 && last <= 0xdfff).toBe(true);

    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('公共入口 write 走预算：可见会话单次 640 KiB 只落地 256 KiB', () => {
    const sessionId = 'pool-test-public-visible';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);

    terminalXtermPool.write(sessionId, 'a'.repeat(640 * 1024));

    expect(xtermMock.writes).toHaveLength(1);
    expect(xtermMock.writes[0]).toHaveLength(256 * 1024);

    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('公共入口 write 在显式不可见宿主（右面板工具切换）下按 8 KiB 降级', () => {
    const sessionId = 'pool-test-public-hidden';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    terminalXtermPool.setHostVisible(sessionId, false);

    terminalXtermPool.write(sessionId, 'b'.repeat(100 * 1024));

    expect(xtermMock.writes[0]).toHaveLength(8 * 1024);
    const counters = snapshotTerminalPerf().sessions.find((s) => s.sessionId === sessionId);
    expect(counters?.hidden).toBe(true);

    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('不可见会话积压到 2 MiB 后回落可见预算，回落区间以下恢复 8 KiB', () => {
    const sessionId = 'pool-test-public-fallback';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    terminalXtermPool.setHostVisible(sessionId, false);

    // 首帧积压已 ≥2 MiB：直接按可见预算落地 256 KiB，不被隐藏预算饿住。
    terminalXtermPool.write(sessionId, 'c'.repeat(2 * 1024 * 1024 + 4096));
    expect(xtermMock.writes[0]).toHaveLength(256 * 1024);
    // 积压降到阈值以下：恢复 8 KiB 隐藏预算。
    terminalXtermPool.write(sessionId, ' ');
    expect(xtermMock.writes[1]).toHaveLength(8 * 1024);

    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('待写积压触及 4 MiB 内存阀时按溢出差额有界同步溢出（不整段倾倒）', () => {
    const sessionId = 'pool-test-public-cap';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    terminalXtermPool.setHostVisible(sessionId, false);

    terminalXtermPool.write(sessionId, 'd'.repeat(3 * 1024 * 1024));
    terminalXtermPool.write(sessionId, 'e'.repeat(2 * 1024 * 1024));
    const maxWrite = Math.max(...xtermMock.writes.map((chunk) => chunk.length));
    // 同步溢出只补队首溢出差额（768 KiB：超出 256 KiB 预算，但远小于 4 MiB 整段积压）。
    expect(maxWrite).toBeGreaterThan(256 * 1024);
    expect(maxWrite).toBeLessThan(2 * 1024 * 1024);

    terminalXtermPool.release(sessionId);
    container.remove();
  });

  it('在途字节计入预算：解析回调未返回时不再交出超过 4 MiB', () => {
    const sessionId = 'pool-test-inflight';
    xtermMock.writes.length = 0;
    xtermMock.callbacks.length = 0;
    xtermMock.deferWriteCallbacks = true;
    const container = document.createElement('div');
    document.body.appendChild(container);
    try {
      terminalXtermPool.acquire(sessionId, container);
      const pacer = pacerInternals();
      terminalXtermPool.write(sessionId, 'a'.repeat(5 * 1024 * 1024));
      for (let i = 0; i < 20; i += 1) {
        pacer.flushScheduled(sessionId);
      }
      expect(xtermMock.writes).toHaveLength(16);
      expect(xtermMock.writes.every((chunk) => chunk.length === 256 * 1024)).toBe(true);
      const snapshot = snapshotTerminalPerf().sessions.find((s) => s.sessionId === sessionId);
      expect(snapshot?.inFlightBytes).toBe(4 * 1024 * 1024);

      // 一个解析回调返回后释放 256 KiB 头寸，下一帧才再交出同样大小的一批。
      xtermMock.callbacks.shift()?.();
      expect(
        snapshotTerminalPerf().sessions.find((s) => s.sessionId === sessionId)?.inFlightBytes,
      ).toBe(4 * 1024 * 1024 - 256 * 1024);
      pacer.flushScheduled(sessionId);
      expect(xtermMock.writes).toHaveLength(17);
    } finally {
      xtermMock.deferWriteCallbacks = false;
      xtermMock.callbacks.length = 0;
      terminalXtermPool.release(sessionId);
      container.remove();
    }
  });

  it('写入抛错时批次回队首并可在下一帧重试落地', () => {
    const sessionId = 'pool-test-write-retry';
    xtermMock.writes.length = 0;
    xtermMock.failNextWrites = 1;
    const container = document.createElement('div');
    document.body.appendChild(container);
    try {
      terminalXtermPool.acquire(sessionId, container);
      const pacer = pacerInternals();
      terminalXtermPool.write(sessionId, 'retry-me');
      expect(xtermMock.writes).toEqual([]);
      expect(pacer.bytes.get(sessionId)).toBe('retry-me'.length);

      pacer.flushScheduled(sessionId);
      expect(xtermMock.writes).toContain('retry-me');
      expect(pacer.bytes.get(sessionId) ?? 0).toBe(0);
    } finally {
      xtermMock.failNextWrites = 0;
      terminalXtermPool.release(sessionId);
      container.remove();
    }
  });

  it('rekey 在途未确认时旧解析回调仍释放新会话头寸', () => {
    const from = 'pool-test-rekey-flight-from';
    const to = 'pool-test-rekey-flight-to';
    xtermMock.writes.length = 0;
    xtermMock.callbacks.length = 0;
    xtermMock.deferWriteCallbacks = true;
    const container = document.createElement('div');
    document.body.appendChild(container);
    try {
      terminalXtermPool.acquire(from, container);
      terminalXtermPool.write(from, 'r'.repeat(256 * 1024));
      expect(
        terminalXtermPool.pacer.snapshot().find((s) => s.sessionId === from)?.inFlightBytes,
      ).toBe(256 * 1024);
      expect(terminalXtermPool.rekey(from, to)).toBe(true);
      expect(
        terminalXtermPool.pacer.snapshot().find((s) => s.sessionId === to)?.inFlightBytes,
      ).toBe(256 * 1024);

      xtermMock.callbacks.shift()?.();
      expect(
        terminalXtermPool.pacer.snapshot().find((s) => s.sessionId === to)?.inFlightBytes ?? 0,
      ).toBe(0);
    } finally {
      xtermMock.deferWriteCallbacks = false;
      xtermMock.callbacks.length = 0;
      terminalXtermPool.release(to);
      container.remove();
    }
  });

  it('在途已满时入队不再同步溢出到 xterm（等待解析回调释放头寸）', () => {
    const sessionId = 'pool-test-headroom-zero';
    xtermMock.writes.length = 0;
    xtermMock.callbacks.length = 0;
    xtermMock.deferWriteCallbacks = true;
    const container = document.createElement('div');
    document.body.appendChild(container);
    try {
      terminalXtermPool.acquire(sessionId, container);
      const pacer = pacerInternals();
      const overflow = vi.spyOn(
        (
          terminalXtermPool.pacer as unknown as {
            hooks: { onOverflow: (...args: unknown[]) => void };
          }
        ).hooks,
        'onOverflow',
      );
      terminalXtermPool.write(sessionId, 'h'.repeat(5 * 1024 * 1024));
      for (let i = 0; i < 20; i += 1) {
        pacer.flushScheduled(sessionId);
      }
      expect(xtermMock.writes).toHaveLength(16);
      const backlogBefore = pacer.bytes.get(sessionId) ?? 0;

      // 5 MiB 在飞后入队 4 MiB：队列 1 MiB + 4 MiB 超过 4 MiB 内存阀，进入溢出分支但头寸为 0。
      pacer.enqueue(sessionId, 'z'.repeat(4 * 1024 * 1024));
      expect(xtermMock.writes).toHaveLength(16);
      expect(pacer.bytes.get(sessionId)).toBe(backlogBefore + 4 * 1024 * 1024);
      expect(overflow).toHaveBeenCalledTimes(1);
      expect(overflow).toHaveBeenCalledWith(sessionId, 0, 4 * 1024 * 1024);

      // 停发期间再次超阀只入队，不重复记录停发遥测也不写出。
      pacer.enqueue(sessionId, 'w');
      expect(xtermMock.writes).toHaveLength(16);
      expect(overflow).toHaveBeenCalledTimes(1);
      overflow.mockRestore();
    } finally {
      xtermMock.deferWriteCallbacks = false;
      xtermMock.callbacks.length = 0;
      terminalXtermPool.release(sessionId);
      container.remove();
    }
  });

  it('flushSync 写入抛错时批次回队首并可在下一帧重试落地', () => {
    const sessionId = 'pool-test-flush-sync-retry';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    try {
      terminalXtermPool.acquire(sessionId, container);
      const pacer = pacerInternals();
      pacer.enqueue(sessionId, 'sync-retry');
      xtermMock.failNextWrites = 1;
      const flushed = terminalXtermPool.pacer.flushSync(sessionId);
      expect(flushed).toBe(0);
      expect(pacer.bytes.get(sessionId)).toBe('sync-retry'.length);

      pacer.flushScheduled(sessionId);
      expect(xtermMock.writes).toContain('sync-retry');
      expect(pacer.bytes.get(sessionId) ?? 0).toBe(0);
    } finally {
      xtermMock.failNextWrites = 0;
      terminalXtermPool.release(sessionId);
      container.remove();
    }
  });

  it('rekey 复用窗格时丢弃旧 sessionId 的计数，不随重启累积', () => {
    const from = 'pool-test-rekey-from';
    const to = 'pool-test-rekey-to';
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(from, container);
    terminalXtermPool.setHostVisible(from, true);
    terminalXtermPool.write(from, 'abc');
    expect(snapshotTerminalPerf().sessions.some((s) => s.sessionId === from)).toBe(true);

    expect(terminalXtermPool.rekey(from, to)).toBe(true);
    expect(snapshotTerminalPerf().sessions.some((s) => s.sessionId === from)).toBe(false);
    expect(terminalXtermPool.getHostVisible(from)).toBe(true);
    expect(terminalXtermPool.getHostVisible(to)).toBe(false);

    terminalXtermPool.release(to);
    container.remove();
  });

  it('rekey 释放旧会话的 WebGL 渲染器，新会话挂载后可重新启用', () => {
    const from = 'pool-test-rekey-webgl-from';
    const to = 'pool-test-rekey-webgl-to';
    const dispose = vi.fn();
    const entry = {
      terminal: { write: vi.fn(), loadAddon: vi.fn() },
      fitAddon: {},
      hostEl: document.createElement('div'),
      sessionId: from,
      hostVisible: true,
      webglAddon: { dispose } as { dispose: () => void } | undefined,
    };
    const internals = terminalXtermPool as unknown as {
      pool: Map<string, typeof entry>;
    };
    internals.pool.set(from, entry);

    expect(terminalXtermPool.rekey(from, to)).toBe(true);
    expect(dispose).toHaveBeenCalledTimes(1);
    expect(entry.webglAddon).toBeUndefined();

    // 新会话挂载后可重新启用 WebGL 渲染器。
    terminalXtermPool.enableWebgl(to);
    expect(entry.webglAddon).toBeTruthy();

    internals.pool.delete(to);
  });

  it('release 后迟到的卸载清理不会写回不可见状态（未知 id 默认可见）', () => {
    const sessionId = 'pool-test-late-hide';
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    terminalXtermPool.setHostVisible(sessionId, false);
    expect(terminalXtermPool.getHostVisible(sessionId)).toBe(false);

    terminalXtermPool.release(sessionId);
    // 模拟卸载晚于 release：未知 id 被忽略，默认可见。
    terminalXtermPool.setHostVisible(sessionId, false);
    expect(terminalXtermPool.getHostVisible(sessionId)).toBe(true);
    container.remove();
  });

  it('宿主脱离文档时按不可见预算落盘（未卸载但已切走）', () => {
    const sessionId = 'pool-test-detached-host';
    xtermMock.writes.length = 0;
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);
    terminalXtermPool.setHostVisible(sessionId, true);
    container.remove();

    terminalXtermPool.write(sessionId, 'x'.repeat(100 * 1024));
    expect(xtermMock.writes[0]).toHaveLength(8 * 1024);

    terminalXtermPool.release(sessionId);
  });

  it('会话计数随写入增长，release 后从快照消失', () => {
    const sessionId = 'pool-test-perf-count';
    const container = document.createElement('div');
    document.body.appendChild(container);
    terminalXtermPool.acquire(sessionId, container);

    terminalXtermPool.write(sessionId, 'hello');
    const before = snapshotTerminalPerf().sessions.find((s) => s.sessionId === sessionId);
    expect(before?.frameCount).toBeGreaterThanOrEqual(1);
    expect(before?.byteCount).toBeGreaterThanOrEqual(5);

    terminalXtermPool.release(sessionId);
    const after = snapshotTerminalPerf().sessions.some((s) => s.sessionId === sessionId);
    expect(after).toBe(false);
    container.remove();
  });

  it('非法/零尺寸直接返回 null，不触碰测量终端', () => {
    expect(terminalXtermPool.measureDimensions(0, 100)).toBeNull();
    expect(terminalXtermPool.measureDimensions(100, 0)).toBeNull();
    expect(terminalXtermPool.measureDimensions(Number.NaN, 100)).toBeNull();
  });
});

/**
 * 网格尺寸上报：网格生效后**立即**通知 PTY。
 *
 * 拖拽期间网格由 `TerminalResizeController` 冻结（停止变化 120ms 后才提交），池里不再
 * 需要额外的上报去抖。延迟上报会留下「emulator 已变宽、shell 仍是旧宽度」的窗口，
 * 紧接着的按键会按旧宽度回显/重绘，表现为提示符错位（用户 2026-12-12 反馈）。
 * 光标行重排由 xterm 补丁负责（见 xtermCursorReflow.ts 与其真实 xterm 用例）。
 */
describe('terminalXtermPool 网格上报即时', () => {
  function installGridEntry(sessionId: string) {
    const callbacks: (() => void)[] = [];
    const terminal = {
      cols: 20,
      rows: 6,
      options: {},
      // 模拟 xterm 的异步解析：write 的回调在解析队列排空后才触发。
      write: vi.fn((_data: string, callback?: () => void) => {
        if (callback) {
          callbacks.push(callback);
        }
      }),
      resize: vi.fn((cols: number, rows: number) => {
        terminal.cols = cols;
        terminal.rows = rows;
      }),
      refresh: vi.fn(),
      element: document.createElement('div'),
      buffer: { active: { type: 'normal' } },
    };
    const entry = {
      sessionId,
      hostEl: document.createElement('div'),
      terminal,
      fitAddon: {},
      onGridApplied: vi.fn(),
    };
    const internals = terminalXtermPool as unknown as {
      pool: Map<string, unknown>;
    };
    const grid = gridInternals();
    internals.pool.set(sessionId, entry);
    grid.pendingGrid.clear();
    grid.gridScheduled.clear();
    pacerInternals().buffers.clear();
    return { callbacks, terminal, entry, internals };
  }

  function cleanup(
    sessionId: string,
    internals: {
      pool: Map<string, unknown>;
    },
  ) {
    internals.pool.delete(sessionId);
    const grid = gridInternals();
    grid.pendingGrid.delete(sessionId);
    grid.gridScheduled.delete(sessionId);
  }

  it('同一解析队列内的连续提交合并为一次 resize，并在网格生效后立即上报', () => {
    const sessionId = 'pool-test-report-immediate';
    const { callbacks, terminal, entry, internals } = installGridEntry(sessionId);

    terminalXtermPool.applyGrid(sessionId, 12, 6);
    terminalXtermPool.applyGrid(sessionId, 14, 6);

    // 解析回调之前不 resize、不 report：网格与 PTY 都还没有生效。
    expect(callbacks).toHaveLength(1);
    expect(terminal.resize).not.toHaveBeenCalled();
    expect(entry.onGridApplied).not.toHaveBeenCalled();

    callbacks.splice(0).forEach((callback) => callback());

    expect(terminal.resize).toHaveBeenCalledTimes(1);
    expect(terminal.resize).toHaveBeenCalledWith(14, 6);
    expect(entry.onGridApplied).toHaveBeenCalledTimes(1);
    expect(entry.onGridApplied).toHaveBeenCalledWith(14, 6);
    cleanup(sessionId, internals);
  });

  it('尺寸未变化也会上报（首次 fit 同步出生尺寸，运行时按 PTY 实际尺寸去重）', () => {
    const sessionId = 'pool-test-report-unchanged';
    const { callbacks, entry, internals } = installGridEntry(sessionId);

    terminalXtermPool.applyGrid(sessionId, 20, 6);
    callbacks.splice(0).forEach((callback) => callback());

    expect(entry.onGridApplied).toHaveBeenCalledTimes(1);
    expect(entry.onGridApplied).toHaveBeenCalledWith(20, 6);
    cleanup(sessionId, internals);
  });
});
