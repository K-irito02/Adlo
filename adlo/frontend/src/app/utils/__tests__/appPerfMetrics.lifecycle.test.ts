import { afterEach, describe, expect, it, vi } from 'vitest';

class FakePerformanceObserver {
  static instances: FakePerformanceObserver[] = [];
  observed: unknown[] = [];
  disconnectCount = 0;

  constructor(_callback: unknown) {
    FakePerformanceObserver.instances.push(this);
  }

  observe(options: unknown) {
    this.observed.push(options);
  }

  disconnect() {
    this.disconnectCount += 1;
  }
}

describe('appPerfMetrics observer lifecycle', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
    vi.resetModules();
  });

  it('stopPerfSampling 释放定时器与观察器，snapshotPerf 不留下常驻副作用', async () => {
    vi.useFakeTimers();
    vi.resetModules();
    FakePerformanceObserver.instances = [];
    vi.stubGlobal('PerformanceObserver', FakePerformanceObserver);
    const mod = await import('../appPerfMetrics');
    expect(vi.getTimerCount()).toBe(0);
    expect(FakePerformanceObserver.instances).toHaveLength(0);

    mod.snapshotPerf();
    expect(vi.getTimerCount()).toBe(0);
    expect(FakePerformanceObserver.instances).toHaveLength(0);

    mod.startPerfSampling(1000);
    expect(vi.getTimerCount()).toBeGreaterThan(0);
    expect(FakePerformanceObserver.instances).toHaveLength(1);
    expect(FakePerformanceObserver.instances[0].observed).toEqual([{ entryTypes: ['longtask'] }]);

    mod.stopPerfSampling();
    expect(vi.getTimerCount()).toBe(0);
    expect(FakePerformanceObserver.instances[0].disconnectCount).toBe(1);
    mod.stopPerfSampling();
    expect(FakePerformanceObserver.instances[0].disconnectCount).toBe(1);

    const before = mod.perfSamples().length;
    vi.advanceTimersByTime(5000);
    expect(mod.perfSamples()).toHaveLength(before);
  });
});
