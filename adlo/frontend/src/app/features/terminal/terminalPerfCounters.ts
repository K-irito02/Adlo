/**
 * 终端输出性能计数（生产构建保留）。
 *
 * 常态开销：每次输出块/每次落地各一次 Map 加法与自增，不做采样、不写盘。
 * 采样与导出见 `appPerfMetrics`（`window.__adlPerf`）。
 *
 * 为什么要留在生产：`Adlo` 长时运行变慢只有在真实使用里才能复现，
 * 发布版必须能在不挂调试端口的情况下留下可核对的计数。
 */

export interface SessionPerfCounters {
  /** 收到的输出块数（WS 帧）。 */
  frameCount: number;
  /** 收到的输出字节数（UTF-16 码元，与 xterm.write 同口径）。 */
  byteCount: number;
  /** 交给 xterm 的次数。 */
  flushCount: number;
  /** 交给 xterm 的字节数。 */
  flushByteCount: number;
  /** 单次落地的最大耗时（ms，含解析排队前的同步部分）。 */
  maxFlushMs: number;
  /** 最近一次落地时间（epoch ms）。 */
  lastFlushAt: number;
}

/** 全局累计（会话释放后仍保留，用于观察长期速率）。 */
export interface TerminalPerfTotals {
  frameCount: number;
  byteCount: number;
  flushCount: number;
  flushByteCount: number;
  maxFlushMs: number;
}

/** 池侧探针：积压与可见性由池提供（避免这里反向依赖池）。 */
export interface PoolPerfProbe {
  poolSize: number;
  sessions: {
    sessionId: string;
    backlogBytes: number;
    inFlightBytes: number;
    hidden: boolean;
  }[];
}

const sessions = new Map<string, SessionPerfCounters>();
const totals: TerminalPerfTotals = {
  frameCount: 0,
  byteCount: 0,
  flushCount: 0,
  flushByteCount: 0,
  maxFlushMs: 0,
};

const sessionVisibility = new Map<string, boolean>();

let poolProbe: (() => PoolPerfProbe) | null = null;

function entryOf(sessionId: string): SessionPerfCounters {
  let entry = sessions.get(sessionId);
  if (!entry) {
    entry = {
      frameCount: 0,
      byteCount: 0,
      flushCount: 0,
      flushByteCount: 0,
      maxFlushMs: 0,
      lastFlushAt: 0,
    };
    sessions.set(sessionId, entry);
  }
  return entry;
}

/** 记录一次进入前端的输出块。 */
export function recordOutputFrame(sessionId: string, bytes: number): void {
  const entry = entryOf(sessionId);
  entry.frameCount += 1;
  entry.byteCount += bytes;
  totals.frameCount += 1;
  totals.byteCount += bytes;
}

/** 记录一次交给 xterm 的落地（会话已释放时只更新全局累计，不复活会话条目）。 */
export function recordOutputFlush(sessionId: string, bytes: number, elapsedMs: number): void {
  const entry = sessions.get(sessionId);
  if (entry) {
    entry.flushCount += 1;
    entry.flushByteCount += bytes;
    entry.lastFlushAt = Date.now();
    if (elapsedMs > entry.maxFlushMs) {
      entry.maxFlushMs = elapsedMs;
    }
  }
  totals.flushCount += 1;
  totals.flushByteCount += bytes;
  if (elapsedMs > totals.maxFlushMs) {
    totals.maxFlushMs = elapsedMs;
  }
}

/** 会话释放/退役时丢弃其计数（避免长时使用按会话数累积）。 */
export function dropSessionCounters(sessionId: string): void {
  sessions.delete(sessionId);
  sessionVisibility.delete(sessionId);
}

/** 记录新终端视图的可见性（隐藏窗格不绘制但会话条目仍可在快照中观察）。 */
export function setTerminalSessionHidden(sessionId: string, hidden: boolean): void {
  entryOf(sessionId);
  sessionVisibility.set(sessionId, hidden);
}

/** 池在模块加载时注册探针（不反向 import，避免循环依赖）。 */
export function registerPoolPerfProbe(probe: () => PoolPerfProbe): void {
  poolProbe = probe;
}

export function snapshotTerminalPerf(): {
  totals: TerminalPerfTotals;
  sessions: (SessionPerfCounters & {
    sessionId: string;
    backlogBytes: number;
    inFlightBytes: number;
    hidden: boolean;
  })[];
  pool: { size: number };
} {
  const pool = poolProbe ? poolProbe() : { poolSize: 0, sessions: [] };
  const bySession = new Map(pool.sessions.map((item) => [item.sessionId, item]));
  return {
    totals: { ...totals },
    sessions: [...sessions.entries()].map(([sessionId, counters]) => ({
      sessionId,
      ...counters,
      backlogBytes: bySession.get(sessionId)?.backlogBytes ?? 0,
      inFlightBytes: bySession.get(sessionId)?.inFlightBytes ?? 0,
      hidden: sessionVisibility.get(sessionId) ?? bySession.get(sessionId)?.hidden ?? false,
    })),
    pool: { size: pool.poolSize },
  };
}

export function resetTerminalPerf(): void {
  sessions.clear();
  sessionVisibility.clear();
  totals.frameCount = 0;
  totals.byteCount = 0;
  totals.flushCount = 0;
  totals.flushByteCount = 0;
  totals.maxFlushMs = 0;
}
