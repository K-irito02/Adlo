/**
 * 应用级性能采样入口（生产构建保留，默认只计数、不采样）。
 *
 * 为什么放在生产：`Adlo` 连续使用数小时才变慢的问题只能在真实使用中复现，
 * 发布版需要能留下可核对的计数，而不是让用户凭感觉描述。
 *
 * 开启方式（发布版同样适用）：
 *   1) 以调试端口重启应用（仅本次进程生效）：
 *        $env:ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1
 *        $env:ADL_WEBVIEW_DEBUG_PORT=9522
 *        & "D:\Adlo\adlo.exe"
 *   2) 用仓库脚本驱动页面：
 *        node adlo/scripts/cdp-eval.mjs --port 9522 --file <脚本.js>
 *      脚本里调用 `window.__adlPerf.start()` / `window.__adlPerf.snapshot()`。
 *
 * 默认路径（未调用 `snapshot()` / `start()` 时）：只有计数器自增，
 * 不建定时器、不挂 observer、不写日志、不落盘。
 * 首次调用 `snapshot()` 或 `start()` 才挂 longtask observer 与 1 s 事件循环滞后采样。
 */

import { resetTerminalPerf, snapshotTerminalPerf } from '@features/terminal/terminalPerfCounters';

export interface PerfSample {
  /** epoch ms */
  at: number;
  /** 页面运行时长（ms） */
  uptimeMs: number;
  heapUsedMb: number | null;
  heapTotalMb: number | null;
  domNodes: number | null;
  longTaskCount: number;
  longTaskTotalMs: number;
  longTaskMaxMs: number;
  eventLoopLagMs: number;
  terminals: ReturnType<typeof snapshotTerminalPerf>;
}

export const MAX_PERF_SAMPLES = 720;

const longTasks = { count: 0, totalMs: 0, maxMs: 0 };
let longTaskObserver: PerformanceObserver | null = null;
let lagTimer: ReturnType<typeof setInterval> | null = null;
let lastLagMs = 0;
let sampleTimer: ReturnType<typeof setInterval> | null = null;
const samples: PerfSample[] = [];

function ensureObservers(): void {
  if (longTaskObserver === null && typeof PerformanceObserver !== 'undefined') {
    try {
      longTaskObserver = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          longTasks.count += 1;
          longTasks.totalMs += entry.duration;
          if (entry.duration > longTasks.maxMs) {
            longTasks.maxMs = entry.duration;
          }
        }
      });
      longTaskObserver.observe({ entryTypes: ['longtask'] });
    } catch {
      // 浏览器不支持 longtask（如非 Chromium）：保持计数为 0，不影响其它指标。
      longTaskObserver = null;
    }
  }
  if (lagTimer === null) {
    // 事件循环滞后：1 s 定时器的实际触发延迟，采样序列里可直接读到它的变化。
    let expected = Date.now() + 1000;
    lagTimer = setInterval(() => {
      const now = Date.now();
      lastLagMs = Math.max(0, now - expected);
      expected = now + 1000;
    }, 1000);
  }
}

function readHeap(): { usedMb: number; totalMb: number } | null {
  const memory = (
    performance as unknown as {
      memory?: { usedJSHeapSize: number; totalJSHeapSize: number };
    }
  ).memory;
  if (!memory) {
    return null;
  }
  return {
    usedMb: Math.round((memory.usedJSHeapSize / 1024 / 1024) * 10) / 10,
    totalMb: Math.round((memory.totalJSHeapSize / 1024 / 1024) * 10) / 10,
  };
}

/** 当前快照（同步返回；首次调用会挂 longtask observer 与滞后采样定时器）。 */
export function snapshotPerf(): PerfSample {
  ensureObservers();
  const heap = readHeap();
  return {
    at: Date.now(),
    uptimeMs: Math.round(performance.now()),
    heapUsedMb: heap?.usedMb ?? null,
    heapTotalMb: heap?.totalMb ?? null,
    domNodes: typeof document === 'undefined' ? null : document.getElementsByTagName('*').length,
    longTaskCount: longTasks.count,
    longTaskTotalMs: Math.round(longTasks.totalMs),
    longTaskMaxMs: Math.round(longTasks.maxMs),
    eventLoopLagMs: lastLagMs,
    terminals: snapshotTerminalPerf(),
  };
}

/** 开始按间隔采样（环形缓冲保留 `MAX_PERF_SAMPLES` 条；10 s 间隔约覆盖 2 小时）。 */
export function startPerfSampling(intervalMs = 10_000): number {
  stopPerfSampling();
  const interval = Number.isFinite(intervalMs)
    ? Math.min(Math.max(intervalMs, 1000), 60_000)
    : 10_000;
  samples.push(snapshotPerf());
  while (samples.length > MAX_PERF_SAMPLES) {
    samples.shift();
  }
  sampleTimer = setInterval(() => {
    samples.push(snapshotPerf());
    if (samples.length > MAX_PERF_SAMPLES) {
      samples.shift();
    }
  }, interval);
  return interval;
}

export function stopPerfSampling(): void {
  if (sampleTimer !== null) {
    clearInterval(sampleTimer);
    sampleTimer = null;
  }
}

export function perfSamples(): PerfSample[] {
  return samples.slice();
}

/** 重置计数器与采样（不影响已注册的 observer）。 */
export function resetPerf(): void {
  longTasks.count = 0;
  longTasks.totalMs = 0;
  longTasks.maxMs = 0;
  samples.length = 0;
  resetTerminalPerf();
}

function installGlobalPerfApi(): void {
  const global = window as unknown as Record<string, unknown>;
  global.__adlPerf = {
    snapshot: snapshotPerf,
    start: startPerfSampling,
    stop: stopPerfSampling,
    samples: perfSamples,
    reset: resetPerf,
    help: {
      usage: [
        'window.__adlPerf.snapshot()  - current metrics (sync)',
        'window.__adlPerf.start(ms)   - sample every ms (default 10000), ring buffer',
        'window.__adlPerf.stop()      - stop sampling',
        'window.__adlPerf.samples()   - sampled series (JSON friendly)',
        'window.__adlPerf.reset()     - clear counters and samples',
      ],
      enableInRelease: [
        '$env:ADL_WEBVIEW_DEBUG_ALLOW_RELEASE=1',
        '$env:ADL_WEBVIEW_DEBUG_PORT=9522',
        '& "D:\\Adlo\\adlo.exe"',
        'node adlo/scripts/cdp-eval.mjs --port 9522 --file <script.js>',
      ],
    },
  };
}

if (typeof window !== 'undefined') {
  installGlobalPerfApi();
}
