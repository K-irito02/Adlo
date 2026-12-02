import { describe, it, expect } from 'vitest';
import {
  TerminalResizeController,
  SHELL_RESIZE_COMMIT_INTERVAL_MS,
  TERMINAL_RESIZE_SETTLE_MS,
  type TerminalResizeTiming,
} from '../terminalResizeController';

interface HarnessState {
  dims: { cols: number; rows: number };
  canFit: boolean;
  isTui: boolean;
  commitCalls: number;
  applyCalls: { cols: number; rows: number }[];
  reports: [number, number][];
}

function createHarness(initial: { cols: number; rows: number } = { cols: 80, rows: 24 }) {
  const state: HarnessState = {
    dims: { ...initial },
    canFit: true,
    isTui: false,
    commitCalls: 0,
    applyCalls: [],
    reports: [],
  };
  const frames: FrameRequestCallback[] = [];
  const timers: { id: number; at: number; callback: () => void }[] = [];
  let nowMs = 0;
  let nextTimerId = 0;

  const timing: TerminalResizeTiming = {
    now: () => nowMs,
    requestFrame: (callback) => {
      frames.push(callback);
      return frames.length;
    },
    cancelFrame: () => {},
    setTimer: (callback, delay) => {
      nextTimerId += 1;
      timers.push({ id: nextTimerId, at: nowMs + delay, callback });
      return nextTimerId as unknown as ReturnType<typeof setTimeout>;
    },
    clearTimer: (handle) => {
      const index = timers.findIndex((timer) => timer.id === (handle as unknown as number));
      if (index !== -1) {
        timers.splice(index, 1);
      }
    },
  };

  const controller = new TerminalResizeController(
    {
      canFit: () => state.canFit,
      isTui: () => state.isTui,
      measure: () => state.dims,
      apply: (dims) => {
        state.applyCalls.push({ ...dims });
      },
      report: (cols, rows) => {
        state.reports.push([cols, rows]);
      },
    },
    {
      timing,
      onMeasure: () => {
        state.commitCalls += 1;
      },
    },
  );

  return {
    state,
    controller,
    flushFrame: () => {
      const batch = frames.splice(0);
      batch.forEach((callback) => callback(0));
    },
    advance: (ms: number) => {
      nowMs += ms;
      const due = timers.filter((timer) => timer.at <= nowMs).sort((a, b) => a.at - b.at);
      due.forEach((timer) => {
        const index = timers.indexOf(timer);
        if (index !== -1) {
          timers.splice(index, 1);
        }
        timer.callback();
      });
    },
  };
}

describe('TerminalResizeController', () => {
  it('coalesces multiple requests into one apply and one report (shell)', () => {
    const harness = createHarness();
    harness.controller.requestFit();
    harness.controller.requestFit();
    harness.controller.requestFit();
    expect(harness.state.applyCalls).toEqual([]);
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([{ cols: 80, rows: 24 }]);
    expect(harness.state.reports).toEqual([[80, 24]]);
  });

  it('keeps shell reflow live but coalesced to the commit interval', () => {
    const harness = createHarness();
    for (let frame = 1; frame <= 12; frame += 1) {
      harness.state.dims = { cols: 80 + frame, rows: 24 };
      harness.controller.requestFit();
      harness.flushFrame();
      harness.advance(16);
    }
    // 12 帧 × 16ms 覆盖约 192ms：按 60ms 间隔提交约 3~4 次，而不是逐帧 12 次。
    expect(harness.state.applyCalls.length).toBeGreaterThanOrEqual(2);
    expect(harness.state.applyCalls.length).toBeLessThanOrEqual(5);
    expect(harness.state.reports.length).toBe(harness.state.applyCalls.length);

    // 尾帧补提交最终尺寸。
    harness.advance(SHELL_RESIZE_COMMIT_INTERVAL_MS * 2);
    expect(harness.state.applyCalls.at(-1)).toEqual({ cols: 92, rows: 24 });
    expect(harness.state.reports.at(-1)).toEqual([92, 24]);
  });

  it('freezes the TUI grid during the drag and commits once after settle', () => {
    const harness = createHarness({ cols: 90, rows: 24 });
    harness.state.isTui = true;
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([]);

    for (const cols of [86, 92, 84]) {
      harness.state.dims = { cols, rows: 24 };
      harness.controller.requestFit();
      harness.flushFrame();
      harness.advance(16);
    }
    expect(harness.state.applyCalls).toEqual([]);
    expect(harness.state.reports).toEqual([]);

    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([{ cols: 84, rows: 24 }]);
    expect(harness.state.reports).toEqual([[84, 24]]);
  });

  it('resets the TUI settle window on every size request', () => {
    const harness = createHarness();
    harness.state.isTui = true;
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(TERMINAL_RESIZE_SETTLE_MS - 10);
    expect(harness.state.applyCalls).toEqual([]);

    harness.state.dims = { cols: 90, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(TERMINAL_RESIZE_SETTLE_MS - 10);
    expect(harness.state.applyCalls).toEqual([]);

    harness.advance(10);
    expect(harness.state.applyCalls).toEqual([{ cols: 90, rows: 24 }]);
    expect(harness.state.reports).toEqual([[90, 24]]);
  });

  it('does not measure, apply, or report while the target is not fit-able', () => {
    const harness = createHarness();
    harness.state.canFit = false;
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(500);
    expect(harness.state.commitCalls).toBe(0);
    expect(harness.state.applyCalls).toEqual([]);
    expect(harness.state.reports).toEqual([]);
  });

  it('skips apply and report when the viewport did not change', () => {
    const harness = createHarness();
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toHaveLength(1);

    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(500);
    expect(harness.state.applyCalls).toHaveLength(1);
    expect(harness.state.reports).toHaveLength(1);
  });

  it('keeps the deferred TUI size when settle fires while the pane cannot fit', () => {
    const harness = createHarness();
    harness.state.isTui = true;
    harness.state.dims = { cols: 90, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(50);

    // 面板隐藏 / 失焦让 settle 到点时不可提交：目标必须保留。
    harness.state.canFit = false;
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([]);

    harness.state.canFit = true;
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([{ cols: 90, rows: 24 }]);
    expect(harness.state.reports).toEqual([[90, 24]]);
  });

  it('drops the frozen TUI target when the buffer switches back to shell', () => {
    const harness = createHarness();
    harness.state.isTui = true;
    harness.state.dims = { cols: 90, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(50);

    // 回到 shell：旧渲染器测得的冻结目标不能再覆盖新网格。
    harness.state.isTui = false;
    harness.state.dims = { cols: 100, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([{ cols: 100, rows: 24 }]);

    harness.advance(TERMINAL_RESIZE_SETTLE_MS * 2);
    expect(harness.state.applyCalls).toEqual([{ cols: 100, rows: 24 }]);
    expect(harness.state.reports).toEqual([[100, 24]]);
  });

  it('drops a frozen TUI target when settle fires after the buffer left the TUI', () => {
    const harness = createHarness();
    harness.state.isTui = true;
    harness.state.dims = { cols: 90, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();

    // 离开 TUI 后 settle 先到点：旧渲染器度量不得提交。
    harness.state.isTui = false;
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([]);
    expect(harness.state.reports).toEqual([]);

    // shell 分支随后按新渲染器重新测量提交。
    harness.state.dims = { cols: 100, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([{ cols: 100, rows: 24 }]);
  });

  it('drops pending frame and deferred TUI commit on dispose', () => {
    const harness = createHarness();
    harness.state.isTui = true;
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([]);

    // 再挂起一帧（不 flush）后销毁：被取消的帧不得执行。
    harness.controller.requestFit();
    harness.controller.dispose();
    harness.flushFrame();
    harness.advance(500);
    expect(harness.state.applyCalls).toEqual([]);
    expect(harness.state.reports).toEqual([]);
  });
});
