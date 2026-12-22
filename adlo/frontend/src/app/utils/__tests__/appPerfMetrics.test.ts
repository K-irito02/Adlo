import { describe, expect, it, vi } from 'vitest';
import {
  recordOutputFrame,
  recordTerminalInputKey,
  recordTerminalResizeRequest,
} from '@features/terminal/terminalPerfCounters';
import { createPtyWsClient } from '@shared/ipc/pty-ws';
import {
  MAX_PERF_SAMPLES,
  perfSamples,
  resetPerf,
  resolveAutoPerfTelemetryEnabled,
  snapshotPerf,
  startAutoPerfTelemetry,
  startPerfSampling,
  stopPerfSampling,
} from '../appPerfMetrics';

type PerfGlobal = Record<string, unknown>;

describe('appPerfMetrics', () => {
  it('snapshot 暴露终端计数与应用指标，且不抛错', () => {
    resetPerf();
    const sample = snapshotPerf();
    expect(sample.terminals.totals.frameCount).toBe(0);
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
      recordTerminalInputKey('pty-1', 1);
      recordTerminalResizeRequest('pty-1');
      vi.advanceTimersByTime(1000);
      const second = snapshotPerf();
      expect(second.terminalRate).not.toBeNull();
      expect(second.terminalRate?.frameDelta).toBe(1);
      expect(second.terminalRate?.byteDelta).toBe(120);
      expect(second.terminalRate?.framesPerSec).toBe(1);
      expect(second.terminalRate?.inputKeyDelta).toBe(1);
      expect(second.terminalRate?.inputTextCharsDelta).toBe(0);
      expect(second.terminalRate?.resizeDelta).toBe(1);
      expect(second.terminalRate?.rendererResizeDelta).toBe(0);
      expect(second.terminalRate?.composingSkipDelta).toBe(0);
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

  it('自动遥测决策：测试环境恒关、正式构建无能力恒关、本地测试构建默认开、dev 仍需显式请求', () => {
    const env = (
      overrides: Partial<{
        dev: boolean;
        test: boolean;
        buildAllowed: boolean;
        autoDefault: boolean;
      }> = {},
    ) => ({
      dev: false,
      test: false,
      buildAllowed: false,
      autoDefault: false,
      ...overrides,
    });
    expect(resolveAutoPerfTelemetryEnabled(false, env({ dev: true, buildAllowed: true }))).toBe(
      false,
    );
    expect(
      resolveAutoPerfTelemetryEnabled(true, env({ dev: true, test: true, buildAllowed: true })),
    ).toBe(false);
    expect(resolveAutoPerfTelemetryEnabled(true, env())).toBe(false);
    expect(resolveAutoPerfTelemetryEnabled(true, env({ buildAllowed: true }))).toBe(true);
    expect(resolveAutoPerfTelemetryEnabled(true, env({ dev: true }))).toBe(true);
    // 能力允许本身不自动启动：还要求本地构建默认开关开启或本次显式请求。
    expect(resolveAutoPerfTelemetryEnabled(false, env({ buildAllowed: true }))).toBe(false);
    // 本用例覆盖：构建能力允许且默认开关开启时，本次未显式请求也启动。
    expect(
      resolveAutoPerfTelemetryEnabled(false, env({ buildAllowed: true, autoDefault: true })),
    ).toBe(true);
    // 正式发布构建 fail-closed：即使误传 default 开关也不启动。
    expect(
      resolveAutoPerfTelemetryEnabled(false, env({ buildAllowed: false, autoDefault: true })),
    ).toBe(false);
    // dev 预览仍保持每次启动显式请求，不被本地构建默认开关影响。
    expect(resolveAutoPerfTelemetryEnabled(false, env({ dev: true, autoDefault: true }))).toBe(
      false,
    );
    expect(
      resolveAutoPerfTelemetryEnabled(
        true,
        env({ test: true, buildAllowed: true, autoDefault: true }),
      ),
    ).toBe(false);
  });

  it('startAutoPerfTelemetry 按能力与请求启动，本地测试构建默认开启也按同一入口启动', () => {
    vi.useFakeTimers();
    try {
      resetPerf();
      stopPerfSampling();
      expect(
        startAutoPerfTelemetry(true, {
          dev: false,
          test: false,
          buildAllowed: false,
          autoDefault: false,
        }),
      ).toBe(false);
      expect(perfSamples()).toHaveLength(0);
      expect(vi.getTimerCount()).toBe(0);

      expect(
        startAutoPerfTelemetry(true, {
          dev: false,
          test: false,
          buildAllowed: true,
          autoDefault: false,
        }),
      ).toBe(true);
      expect(perfSamples()).toHaveLength(1);
      vi.advanceTimersByTime(10_000);
      expect(perfSamples()).toHaveLength(2);
      const timerCountWhileSampling = vi.getTimerCount();
      // 幂等：重复调用不重置已有采样（删掉 sampleTimer === null 守卫会立即多采一条）。
      expect(
        startAutoPerfTelemetry(true, {
          dev: false,
          test: false,
          buildAllowed: true,
          autoDefault: false,
        }),
      ).toBe(true);
      expect(perfSamples()).toHaveLength(2);
      expect(vi.getTimerCount()).toBe(timerCountWhileSampling);
      vi.advanceTimersByTime(10_000);
      expect(perfSamples()).toHaveLength(3);
      stopPerfSampling();
      expect(vi.getTimerCount()).toBe(0);

      // 本地测试构建：没有本次显式请求也默认启动（快捷方式 / 任意方式启动均生效）。
      resetPerf();
      expect(
        startAutoPerfTelemetry(false, {
          dev: false,
          test: false,
          buildAllowed: true,
          autoDefault: true,
        }),
      ).toBe(true);
      expect(perfSamples()).toHaveLength(1);
      stopPerfSampling();
      expect(vi.getTimerCount()).toBe(0);
    } finally {
      stopPerfSampling();
      vi.useRealTimers();
    }
  });

  it('把 pty-ws 诊断回调汇总进 snapshot 的 terminal totals', () => {
    resetPerf();
    class FakeSocket {
      readyState = 1;
      onopen: ((event: unknown) => void) | null = null;
      onmessage: ((event: { data: string }) => void) | null = null;
      onclose: (() => void) | null = null;
      onerror: ((event: unknown) => void) | null = null;
      send() {}
      close() {
        this.readyState = 3;
        this.onclose?.();
      }
    }
    const socket = new FakeSocket();
    const client = createPtyWsClient('http://127.0.0.1:1', {
      wsFactory: () => socket as unknown as WebSocket,
    });
    client.pty.subscribeFrames(() => {});
    socket.onmessage?.({ data: '{bad-json' });
    socket.onmessage?.({
      data: JSON.stringify({ kind: 'error', sessionId: 's1', message: 'bad' }),
    });
    socket.onerror?.({});
    socket.close();
    const totals = snapshotPerf().terminals.totals;
    expect(totals.protocolErrorCount).toBeGreaterThanOrEqual(1);
    expect(totals.errorFrameCount).toBeGreaterThanOrEqual(1);
    expect(totals.wsErrorCount).toBeGreaterThanOrEqual(1);
    expect(totals.wsReconnectCount).toBeGreaterThanOrEqual(1);
    client.close();
  });

  it('stopPerfSampling 释放采样与 lag 定时器，snapshotPerf 不创建定时器', () => {
    vi.useFakeTimers();
    try {
      resetPerf();
      stopPerfSampling();
      expect(vi.getTimerCount()).toBe(0);
      snapshotPerf();
      expect(vi.getTimerCount()).toBe(0);

      startPerfSampling(1000);
      expect(vi.getTimerCount()).toBeGreaterThan(0);
      stopPerfSampling();
      expect(vi.getTimerCount()).toBe(0);
      const before = perfSamples().length;
      vi.advanceTimersByTime(5000);
      expect(perfSamples()).toHaveLength(before);
    } finally {
      stopPerfSampling();
      vi.useRealTimers();
    }
  });
});
