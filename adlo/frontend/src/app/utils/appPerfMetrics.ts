/**
 * 应用级性能采样入口（手动入口；本地测试构建默认自动遥测，dev 按需显式 opt-in）。
 *
 * 为什么放在生产：`Adlo` 连续使用数小时才变慢的问题只能在真实使用中复现，
 * 手动 `window.__adlPerf` 入口在任何构建都保留，需要时可显式采样。
 *
 * 自动遥测（正式发布编译期关闭；本地测试构建默认开启；dev 按需显式 opt-in）：
 *   - 正式发布构建在编译期关闭能力（`VITE_ADL_PERF_TELEMETRY_ALLOWED=0` 与默认开关 `=0`）；
 *   - 本地测试构建（`release:build:local`）编译期写入 `VITE_ADL_PERF_TELEMETRY_DEFAULT=1`，
 *     每次启动自动开启，无需启动参数（显式 `ADL_PERF_TELEMETRY=1` / `--perf-telemetry` 仍兼容）；
 *   - dev 预览仍默认关闭，需每次启动显式请求（`ADL_PERF_TELEMETRY=1` 或 `--perf-telemetry`），
 *     由后端 `RuntimeInfo.perfTelemetryEnabled` 上报；
 *   - 启用后每 10 秒采样一条，内存环形缓冲保留最近 720 条（约 2 小时），并异步追加
 *     到文件（桌面：`write_perf_telemetry` Tauri 命令；浏览器预览：
 *     `/__adl_preview_api__/workspace/write-perf-log`）；文件按 2 小时时间窗滚动，
 *     由写入端按 PERF_MAX_FILES 保留最近文件，单文件超限提前分片；
 *   - 写入失败不影响采样/界面（仅记录一次警告）。
 *
 * 手动入口（调试/导出，任何构建可用）：
 *   - `window.__adlPerf.snapshot()` / `start(ms)` / `stop()` / `samples()` / `reset()`；
 *     `start()` 会重新开始采样与落盘，`stop()` 停止并释放定时器/观察器。
 */

import {
  recordPtyWsError,
  recordPtyWsReconnect,
  recordTerminalErrorFrame,
  recordTerminalProtocolError,
  resetTerminalPerf,
  snapshotTerminalPerf,
} from '@features/terminal/terminalPerfCounters';
import { setPtyWsDiagnosticsHook } from '@shared/ipc/pty-ws';

interface TerminalRateSample {
  frameDelta: number;
  byteDelta: number;
  flushDelta: number;
  inputKeyDelta: number;
  inputTextCharsDelta: number;
  inputPasteDelta: number;
  resizeDelta: number;
  rendererResizeDelta: number;
  composingSkipDelta: number;
  intervalMs: number;
  framesPerSec: number;
  bytesPerSec: number;
  flushesPerSec: number;
}

export interface PerfSample {
  /** epoch ms */
  at: number;
  /** 页面运行时长（ms） */
  uptimeMs: number;
  heapUsedMb: number | null;
  heapTotalMb: number | null;
  domNodes: number | null;
  /** 累计值（自页面启动/上次 reset 起） */
  longTaskCount: number;
  longTaskTotalMs: number;
  longTaskMaxMs: number;
  /** 本采样窗口（两次 sample 之间）的长任务增量，用来观察 10s 间隔里的瞬时卡顿 */
  longTaskDeltaCount: number;
  longTaskDeltaTotalMs: number;
  longTaskDeltaMaxMs: number;
  /** 1 秒定时器最近一次实际延迟（ms） */
  eventLoopLagMs: number;
  /** 本采样窗口内 1 秒定时器观测到的最大延迟（ms） */
  maxEventLoopLagMs: number;
  /** 终端帧/字节/落地速率摘要（首次采样无前值时为 null） */
  terminalRate: TerminalRateSample | null;
  terminals: ReturnType<typeof snapshotTerminalPerf>;
}

export const MAX_PERF_SAMPLES = 720;
const DEFAULT_PERF_SAMPLE_INTERVAL_MS = 10_000;

const longTasks = { count: 0, totalMs: 0, maxMs: 0 };
const windowLongTasks = { count: 0, totalMs: 0, maxMs: 0 };
let longTaskObserver: PerformanceObserver | null = null;
let lagTimer: ReturnType<typeof setInterval> | null = null;
let lastLagMs = 0;
let windowMaxLagMs = 0;
let sampleTimer: ReturnType<typeof setInterval> | null = null;
const samples: PerfSample[] = [];
let previousTerminalTotals: {
  frameCount: number;
  byteCount: number;
  flushCount: number;
  inputKeyCount: number;
  inputTextChars: number;
  inputPasteCount: number;
  resizeRequestCount: number;
  rendererResizeCount: number;
  inputComposingSkipCount: number;
} | null = null;
let previousSampleAt: number | null = null;
let persistErrorReported = false;
let persistChain: Promise<void> = Promise.resolve();

/** 仅在 `startPerfSampling` 先 `stopPerfSampling()` 之后调用，观察器/定时器槽位已为空。 */
function createObservers(): void {
  if (typeof PerformanceObserver !== 'undefined') {
    try {
      longTaskObserver = new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) {
          longTasks.count += 1;
          longTasks.totalMs += entry.duration;
          if (entry.duration > longTasks.maxMs) {
            longTasks.maxMs = entry.duration;
          }
          windowLongTasks.count += 1;
          windowLongTasks.totalMs += entry.duration;
          if (entry.duration > windowLongTasks.maxMs) {
            windowLongTasks.maxMs = entry.duration;
          }
        }
      });
      longTaskObserver.observe({ entryTypes: ['longtask'] });
    } catch {
      // 浏览器不支持 longtask（如非 Chromium）：保持计数为 0，不影响其它指标。
      longTaskObserver = null;
    }
  }
  // 事件循环滞后：1 s 定时器的实际触发延迟，采样序列里可直接读到它的变化。
  let expected = Date.now() + 1000;
  lagTimer = setInterval(() => {
    const now = Date.now();
    lastLagMs = Math.max(0, now - expected);
    if (lastLagMs > windowMaxLagMs) {
      windowMaxLagMs = lastLagMs;
    }
    expected = now + 1000;
  }, 1000);
}

/** 停止采样时同步释放观察器与滞后定时器，避免手动 stop 后仍有后台开销（B-12）。 */
function teardownObservers(): void {
  if (longTaskObserver !== null) {
    longTaskObserver.disconnect();
    longTaskObserver = null;
  }
  if (lagTimer !== null) {
    clearInterval(lagTimer);
    lagTimer = null;
  }
  lastLagMs = 0;
  windowMaxLagMs = 0;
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

/** 浏览器预览模式写入 `<app dir>/.adl-logs/perf-logs-*.jsonl`（与桌面同口径）。 */
let previewAppDir: string | null = null;
let previewAppDirAttempt = 0;

async function resolvePreviewAppDir(): Promise<string | null> {
  const now = Date.now();
  if (previewAppDirAttempt !== 0 && now - previewAppDirAttempt < 30_000) {
    return previewAppDir;
  }
  previewAppDirAttempt = now;
  try {
    const response = await fetch('/__adl_preview_api__/workspace/app-directory');
    if (!response.ok) {
      previewAppDir = null;
      return null;
    }
    const body = (await response.json()) as { data?: string | null };
    previewAppDir = body.data ?? null;
  } catch {
    previewAppDir = null;
  }
  return previewAppDir;
}

async function writeBrowserPerfTelemetry(line: string): Promise<void> {
  const rootPath = await resolvePreviewAppDir();
  if (!rootPath) {
    throw new Error('perf log app directory unavailable');
  }
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 3000);
  try {
    const response = await fetch('/__adl_preview_api__/workspace/write-perf-log', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ rootPath, line }),
      signal: controller.signal,
    });
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
  } finally {
    clearTimeout(timer);
  }
}

export function persistPerfSample(sample: PerfSample): void {
  const line = JSON.stringify(sample);
  // 单写者串行链：即使写入慢也不叠加并发 IPC；失败只告警一次，不打断采样。
  persistChain = persistChain
    .then(async () => {
      const { isTauriShell } = await import('../../tauri-bridge');
      if (isTauriShell()) {
        const { invoke } = await import('@tauri-apps/api/core');
        await invoke('write_perf_telemetry', { line });
        return;
      }
      await writeBrowserPerfTelemetry(line);
    })
    .catch((error) => {
      if (!persistErrorReported) {
        persistErrorReported = true;
        console.warn('[perf-telemetry] write failed:', error);
      }
    });
}

/** 当前快照（同步返回；本函数只读取当前计数与已收集的观察数据，采样由 `startPerfSampling` 启动）。 */
export function snapshotPerf(): PerfSample {
  const heap = readHeap();
  const at = Date.now();
  const terminals = snapshotTerminalPerf();
  const totals = terminals.totals;
  let terminalRate: TerminalRateSample | null = null;
  if (previousTerminalTotals !== null && previousSampleAt !== null && at > previousSampleAt) {
    const intervalMs = at - previousSampleAt;
    const seconds = intervalMs / 1000;
    const frameDelta = Math.max(0, totals.frameCount - previousTerminalTotals.frameCount);
    const byteDelta = Math.max(0, totals.byteCount - previousTerminalTotals.byteCount);
    const flushDelta = Math.max(0, totals.flushCount - previousTerminalTotals.flushCount);
    terminalRate = {
      frameDelta,
      byteDelta,
      flushDelta,
      inputKeyDelta: Math.max(0, totals.inputKeyCount - previousTerminalTotals.inputKeyCount),
      inputTextCharsDelta: Math.max(
        0,
        totals.inputTextChars - previousTerminalTotals.inputTextChars,
      ),
      inputPasteDelta: Math.max(0, totals.inputPasteCount - previousTerminalTotals.inputPasteCount),
      resizeDelta: Math.max(
        0,
        totals.resizeRequestCount - previousTerminalTotals.resizeRequestCount,
      ),
      rendererResizeDelta: Math.max(
        0,
        totals.rendererResizeCount - previousTerminalTotals.rendererResizeCount,
      ),
      composingSkipDelta: Math.max(
        0,
        totals.inputComposingSkipCount - previousTerminalTotals.inputComposingSkipCount,
      ),
      intervalMs,
      framesPerSec: Math.round((frameDelta / seconds) * 10) / 10,
      bytesPerSec: Math.round((byteDelta / seconds) * 10) / 10,
      flushesPerSec: Math.round((flushDelta / seconds) * 10) / 10,
    };
  }
  previousTerminalTotals = {
    frameCount: totals.frameCount,
    byteCount: totals.byteCount,
    flushCount: totals.flushCount,
    inputKeyCount: totals.inputKeyCount,
    inputTextChars: totals.inputTextChars,
    inputPasteCount: totals.inputPasteCount,
    resizeRequestCount: totals.resizeRequestCount,
    rendererResizeCount: totals.rendererResizeCount,
    inputComposingSkipCount: totals.inputComposingSkipCount,
  };
  previousSampleAt = at;

  const sample: PerfSample = {
    at,
    uptimeMs: Math.round(performance.now()),
    heapUsedMb: heap?.usedMb ?? null,
    heapTotalMb: heap?.totalMb ?? null,
    domNodes: typeof document === 'undefined' ? null : document.getElementsByTagName('*').length,
    longTaskCount: longTasks.count,
    longTaskTotalMs: Math.round(longTasks.totalMs),
    longTaskMaxMs: Math.round(longTasks.maxMs),
    longTaskDeltaCount: windowLongTasks.count,
    longTaskDeltaTotalMs: Math.round(windowLongTasks.totalMs),
    longTaskDeltaMaxMs: Math.round(windowLongTasks.maxMs),
    eventLoopLagMs: lastLagMs,
    maxEventLoopLagMs: windowMaxLagMs,
    terminalRate,
    terminals,
  };
  windowLongTasks.count = 0;
  windowLongTasks.totalMs = 0;
  windowLongTasks.maxMs = 0;
  windowMaxLagMs = 0;
  return sample;
}

function captureSample(): void {
  const sample = snapshotPerf();
  samples.push(sample);
  while (samples.length > MAX_PERF_SAMPLES) {
    samples.shift();
  }
  if (!import.meta.env.TEST) {
    persistPerfSample(sample);
  }
}

/** 开始按间隔采样（环形缓冲保留 `MAX_PERF_SAMPLES` 条；10 s 间隔约覆盖 2 小时）。 */
export function startPerfSampling(intervalMs = DEFAULT_PERF_SAMPLE_INTERVAL_MS): number {
  stopPerfSampling();
  createObservers();
  const interval = Number.isFinite(intervalMs)
    ? Math.min(Math.max(intervalMs, 1000), 60_000)
    : DEFAULT_PERF_SAMPLE_INTERVAL_MS;
  captureSample();
  sampleTimer = setInterval(() => {
    captureSample();
  }, interval);
  return interval;
}

export function stopPerfSampling(): void {
  if (sampleTimer !== null) {
    clearInterval(sampleTimer);
    sampleTimer = null;
  }
  teardownObservers();
}

interface PerfTelemetryEnv {
  /** 开发服务器模式（Vite `DEV`）。 */
  dev: boolean;
  /** 测试环境永不自动启动。 */
  test: boolean;
  /** 构建通道允许自动遥测（正式发布强制 0，本地构建强制 1）。 */
  buildAllowed: boolean;
  /** 本地测试构建默认自动开启（正式发布强制 0；dev 不读取该开关）。 */
  autoDefault: boolean;
}

function readPerfTelemetryEnv(): PerfTelemetryEnv {
  return {
    dev: import.meta.env.DEV === true,
    test: import.meta.env.TEST === true,
    buildAllowed: import.meta.env.VITE_ADL_PERF_TELEMETRY_ALLOWED === '1',
    autoDefault: import.meta.env.VITE_ADL_PERF_TELEMETRY_DEFAULT === '1',
  };
}

/**
 * 自动遥测启动决策（独立真源）：测试环境恒关；正式发布无能力恒关；
 * dev 需本次显式请求；非 dev 且能力允许时按本次显式请求或构建期默认开关（autoDefault）启动。
 */
export function resolveAutoPerfTelemetryEnabled(
  runtimeRequested: boolean,
  env: PerfTelemetryEnv,
): boolean {
  if (env.test) {
    return false;
  }
  if (env.dev) {
    return runtimeRequested;
  }
  if (!env.buildAllowed) {
    return false;
  }
  return runtimeRequested || env.autoDefault;
}

/**
 * 应用启动后决定是否启动自动采样（本地测试构建默认开启，dev 看后端上报的显式请求）；
 * 重复调用不重置已有采样。返回值表示当前是否允许并已启动。
 */
export function startAutoPerfTelemetry(
  runtimeRequested: boolean,
  env: PerfTelemetryEnv = readPerfTelemetryEnv(),
): boolean {
  if (!resolveAutoPerfTelemetryEnabled(runtimeRequested, env)) {
    return false;
  }
  if (sampleTimer === null) {
    startPerfSampling(DEFAULT_PERF_SAMPLE_INTERVAL_MS);
  }
  return true;
}

export function perfSamples(): PerfSample[] {
  return samples.slice();
}

/** 重置计数器与采样（不影响已注册的 observer）。 */
export function resetPerf(): void {
  longTasks.count = 0;
  longTasks.totalMs = 0;
  longTasks.maxMs = 0;
  windowLongTasks.count = 0;
  windowLongTasks.totalMs = 0;
  windowLongTasks.maxMs = 0;
  windowMaxLagMs = 0;
  previousTerminalTotals = null;
  previousSampleAt = null;
  samples.length = 0;
  resetTerminalPerf();
}

function installGlobalPerfApi(): void {
  // pty-ws 协议/连接诊断经回调汇总进终端遥测（shared 层只暴露 setPtyWsDiagnosticsHook，app 层注册）。
  setPtyWsDiagnosticsHook({
    onDecodeError: () => recordTerminalProtocolError(),
    onWsError: () => recordPtyWsError(),
    onReconnectScheduled: () => recordPtyWsReconnect(),
    onErrorFrame: () => recordTerminalErrorFrame(),
  });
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
        'window.__adlPerf.start(ms)   - sample every ms (default 10000), ring buffer + rolling log',
        'window.__adlPerf.stop()      - stop sampling and release timers/observers',
        'window.__adlPerf.samples()   - sampled series (JSON friendly)',
        'window.__adlPerf.reset()     - clear counters and samples',
        'terminalRate.* includes frame/byte/flush rates + input/resize/renderer-resize/composing-skip deltas',
        'terminals.* includes cumulative frame/byte/flush/input/focus/IME/resize/renderer/diagnostic counters',
        'auto telemetry: local test builds on by default; official releases disabled; dev explicit opt-in per launch',
        'auto telemetry when enabled: 10s samples -> perf-logs-*.jsonl (2h windows, keep 12 files)',
      ],
      enableAuto: [
        'local test packages (release:build:local) auto-start telemetry on every launch; stop via window.__adlPerf.stop()',
        'dev/preview: launch with ADL_PERF_TELEMETRY=1 or --perf-telemetry when needed',
        'official release builds have auto telemetry capability disabled at build time',
        'desktop log dir: <data root>/logs (e.g. D:/Adlo-data/logs)',
        'browser preview log dir: <app dir>/.adl-logs',
      ],
    },
  };
}

if (typeof window !== 'undefined') {
  installGlobalPerfApi();
}
