import { describe, expect, it, vi } from 'vitest';
import {
  perfSamples,
  resetPerf,
  snapshotPerf,
  startPerfSampling,
  stopPerfSampling,
} from '../appPerfMetrics';

type PerfGlobal = Record<string, unknown>;

describe('appPerfMetrics', () => {
  it('snapshot 暴露终端计数与应用指标，且不抛错', () => {
    resetPerf();
    const sample = snapshotPerf();
    expect(sample.terminals.totals.frameCount).toBe(0);
    expect(sample.terminals.pool.size).toBeGreaterThanOrEqual(0);
    expect(typeof sample.eventLoopLagMs).toBe('number');
    expect(Array.isArray(sample.terminals.sessions)).toBe(true);
  });

  it('安装 window.__adlPerf 调试入口', () => {
    const api = (window as unknown as PerfGlobal).__adlPerf as
      | { snapshot?: unknown; start?: unknown; samples?: unknown }
      | undefined;
    expect(typeof api?.snapshot).toBe('function');
    expect(typeof api?.start).toBe('function');
    expect(typeof api?.samples).toBe('function');
  });

  it('startPerfSampling 按间隔累积采样，stop 后停止', () => {
    vi.useFakeTimers();
    try {
      resetPerf();
      startPerfSampling(1000);
      expect(perfSamples()).toHaveLength(1);
      vi.advanceTimersByTime(3000);
      expect(perfSamples()).toHaveLength(4);
      stopPerfSampling();
      vi.advanceTimersByTime(3000);
      expect(perfSamples()).toHaveLength(4);
    } finally {
      vi.useRealTimers();
    }
  });
});
