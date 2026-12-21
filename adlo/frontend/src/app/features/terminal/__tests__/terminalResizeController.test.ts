import { describe, it, expect } from 'vitest';
import { TerminalResizeController, type TerminalResizeTiming } from '../terminalResizeController';

interface HarnessState {
  dims: { cols: number; rows: number };
  canFit: boolean;
  commitCalls: number;
  applyCalls: { cols: number; rows: number }[];
  frames: FrameRequestCallback[];
  cancelled: number[];
}

function createHarness(initial: { cols: number; rows: number } = { cols: 80, rows: 24 }) {
  const state: HarnessState = {
    dims: { ...initial },
    canFit: true,
    commitCalls: 0,
    applyCalls: [],
    frames: [],
    cancelled: [],
  };
  let nextFrameId = 0;
  const frameIds = new Map<FrameRequestCallback, number>();
  const timing: TerminalResizeTiming = {
    requestFrame: (callback) => {
      nextFrameId += 1;
      frameIds.set(callback, nextFrameId);
      state.frames.push(callback);
      return nextFrameId;
    },
    cancelFrame: (handle) => {
      state.cancelled.push(handle);
    },
  };
  const controller = new TerminalResizeController(
    {
      canFit: () => state.canFit,
      measure: () => ({ ...state.dims }),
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
      const batch = state.frames.splice(0);
      batch.forEach((callback) => callback(0));
    },
  };
}

describe('TerminalResizeController', () => {
  it('coalesces multiple requests within one frame and applies latest size immediately', () => {
    const harness = createHarness();
    harness.controller.requestFit();
    harness.controller.requestFit();
    harness.controller.requestFit();
    expect(harness.state.frames).toHaveLength(1);
    expect(harness.state.applyCalls).toEqual([]);

    harness.state.dims = { cols: 92, rows: 24 };
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([{ cols: 92, rows: 24 }]);
    expect(harness.state.commitCalls).toBe(1);
  });

  it('commits the latest size on every frame during continuous resize (no settle freeze)', () => {
    const harness = createHarness();
    for (let frame = 1; frame <= 6; frame += 1) {
      harness.state.dims = { cols: 80 + frame, rows: 24 };
      harness.controller.requestFit();
      harness.flushFrame();
    }
    expect(harness.state.applyCalls).toEqual([
      { cols: 81, rows: 24 },
      { cols: 82, rows: 24 },
      { cols: 83, rows: 24 },
      { cols: 84, rows: 24 },
      { cols: 85, rows: 24 },
      { cols: 86, rows: 24 },
    ]);
  });

  it('skips apply when the measured viewport did not change', () => {
    const harness = createHarness();
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toHaveLength(1);

    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toHaveLength(1);
    expect(harness.state.commitCalls).toBe(1);
  });

  it('does not measure or apply while the target is not fit-able and retries on next request', () => {
    const harness = createHarness();
    harness.state.canFit = false;
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.commitCalls).toBe(0);
    expect(harness.state.applyCalls).toEqual([]);

    harness.state.canFit = true;
    harness.state.dims = { cols: 90, rows: 24 };
    harness.controller.requestFit();
    harness.flushFrame();
    expect(harness.state.applyCalls).toEqual([{ cols: 90, rows: 24 }]);
  });

  it('cancels pending frame on dispose', () => {
    const harness = createHarness();
    harness.controller.requestFit();
    harness.controller.dispose();
    harness.flushFrame();
    expect(harness.state.cancelled).toHaveLength(1);
    expect(harness.state.applyCalls).toEqual([]);

    harness.controller.requestFit();
    expect(harness.state.frames).toHaveLength(0);
  });
});
