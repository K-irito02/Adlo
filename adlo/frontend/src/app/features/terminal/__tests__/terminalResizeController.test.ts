import { describe, it, expect } from 'vitest';
import {
  TerminalResizeController,
  TERMINAL_RESIZE_SETTLE_MS,
  type TerminalResizeTiming,
} from '../terminalResizeController';

interface HarnessState {
  dims: { cols: number; rows: number };
  canFit: boolean;
  isTui: boolean;
  commitCalls: number;
  applyCalls: { cols: number; rows: number }[];
}

function createHarness(initial: { cols: number; rows: number } = { cols: 80, rows: 24 }) {
  const state: HarnessState = {
    dims: { ...initial },
    canFit: true,
    isTui: false,
    commitCalls: 0,
    applyCalls: [],
  };
  const frames: FrameRequestCallback[] = [];
  const timers: { id: number; at: number; callback: () => void }[] = [];
  let clockMs = 0;
  let nextTimerId = 0;

  const timing: TerminalResizeTiming = {
    requestFrame: (callback) => {
      frames.push(callback);
      return frames.length;
    },
    cancelFrame: () => {},
    setTimer: (callback, delay) => {
      nextTimerId += 1;
      timers.push({ id: nextTimerId, at: clockMs + delay, callback });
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
      clockMs += ms;
      const due = timers.filter((timer) => timer.at <= clockMs).sort((a, b) => a.at - b.at);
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
  it('coalesces multiple requests and commits once after settle (shell)', () => {
    const harness = createHarness();
    harness.controller.requestFit();
    harness.controller.requestFit();
    harness.controller.requestFit();
    expect(harness.state.applyCalls).toEqual([]);
    harness.flushFrame();
    // 冻结：拖拽期间不提交网格（避免提示符逐帧重排抖动）。
    expect(harness.state.applyCalls).toEqual([]);
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([{ cols: 80, rows: 24 }]);
  });

  it('freezes shell during continuous changes and commits the last size after settle', () => {
    const harness = createHarness();
    for (let frame = 1; frame <= 12; frame += 1) {
      harness.state.dims = { cols: 80 + frame, rows: 24 };
      harness.controller.requestFit();
      harness.flushFrame();
      harness.advance(16);
    }
    // 12 帧连续变化都在 settle 窗口内：一次都不提交。
    expect(harness.state.applyCalls).toEqual([]);
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([{ cols: 92, rows: 24 }]);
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

    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([{ cols: 84, rows: 24 }]);
  });

  it('resets the settle window on every size request', () => {
    const harness = createHarness();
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
  });

  it('does not measure or apply while the target is not fit-able', () => {
    const harness = createHarness();
    harness.state.canFit = false;
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(500);
    expect(harness.state.commitCalls).toBe(0);
    expect(harness.state.applyCalls).toEqual([]);
  });

  it('skips apply when the viewport did not change', () => {
    const harness = createHarness();
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toHaveLength(1);

    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(500);
    expect(harness.state.applyCalls).toHaveLength(1);
  });

  it('keeps the deferred size when settle fires while the pane cannot fit', () => {
    const harness = createHarness();
    harness.state.dims = { cols: 90, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(50);

    // 面板隐藏 / 视口坍缩让 settle 到点时 canFit=false：本用例断言目标保留。
    harness.state.canFit = false;
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([]);

    harness.state.canFit = true;
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([{ cols: 90, rows: 24 }]);
  });

  it('does not reuse a frozen TUI size after the buffer switches back to shell', () => {
    const harness = createHarness();
    harness.state.isTui = true;
    harness.state.dims = { cols: 90, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(50);

    // 回到 shell：新请求按 shell 重新测量，settle 提交新尺寸而不是旧的 TUI 尺寸。
    harness.state.isTui = false;
    harness.state.dims = { cols: 100, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([]);
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([{ cols: 100, rows: 24 }]);
  });

  it('drops a frozen target when settle fires after the buffer left the TUI', () => {
    const harness = createHarness();
    harness.state.isTui = true;
    harness.state.dims = { cols: 90, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();

    // 离开 TUI 后 settle 先到点：旧渲染器度量不得提交。
    harness.state.isTui = false;
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([]);

    // 随后的请求按新渲染器重新测量并提交。
    harness.state.dims = { cols: 100, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    harness.advance(TERMINAL_RESIZE_SETTLE_MS);
    expect(harness.state.applyCalls).toEqual([{ cols: 100, rows: 24 }]);
  });

  it('drops pending frame and deferred commit on dispose', () => {
    const harness = createHarness();
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([]);

    // 再挂起一帧（不 flush）后销毁：被取消的帧不得执行。
    harness.controller.requestFit();
    harness.controller.dispose();
    harness.flushFrame();
    harness.advance(500);
    expect(harness.state.applyCalls).toEqual([]);
  });
});
