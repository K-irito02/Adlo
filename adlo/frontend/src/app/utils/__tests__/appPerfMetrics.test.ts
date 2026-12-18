import { describe, expect, it, vi } from 'vitest';
import { recordOutputFrame } from '@features/terminal/terminalPerfCounters';
import {
  MAX_PERF_SAMPLES,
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

  it('snapshot 暴露窗口长任务增量与终端速率摘要', () => {
    vi.useFakeTimers();
    try {
      resetPerf();
      const first = snapshotPerf();
      expect(first.longTaskDeltaCount).toBe(0);
      expect(typeof first.maxEventLoopLagMs).toBe('number');
      expect(first.terminalRate).toBeNull();
      recordOutputFrame('pty-1', 120);
      vi.advanceTimersByTime(1000);
      const second = snapshotPerf();
      expect(second.terminalRate).not.toBeNull();
      expect(second.terminalRate?.frameDelta).toBe(1);
      expect(second.terminalRate?.byteDelta).toBe(120);
      expect(second.terminalRate?.framesPerSec).toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it('重复 start 不越过采样上限，非法间隔回落默认值', () => {
    vi.useFakeTimers();
    try {
      resetPerf();
      expect(startPerfSampling(Number.NaN)).toBe(10_000);
      for (let i = 0; i < MAX_PERF_SAMPLES + 5; i += 1) {
        startPerfSampling(1000);
      }
      expect(perfSamples().length).toBeLessThanOrEqual(MAX_PERF_SAMPLES);
    } finally {
      stopPerfSampling();
      vi.useRealTimers();
    }
  });
});
