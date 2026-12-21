/**
 * 终端输出/输入/渲染性能计数（生产构建保留）。
 *
 * 常态开销：每次输出块/每次落地/每次输入/每次尺寸变化各一次 Map 查找与整数自增，
 * 不做采样、不写盘。采样与导出见 `appPerfMetrics`（`window.__adlPerf`）。
 *
 * 为什么要留在生产：`Adlo` 长时运行变慢只有在真实使用里才能复现，
 * 发布版必须能在不挂调试端口的情况下留下可核对的计数。
 * 诊断字段用于本地长测后由 Agent 读取 `perf-logs-*.jsonl` 定位输入/IME/尺寸/
 * 渲染/协议异常：详情见 `docs/performance/terminal-libghostty-vt-perf.md`。
 */

type TerminalPerfRendererKind = 'webgl2' | 'canvas2d' | 'none';

export interface SessionPerfCounters {
  /** 收到的输出块数（WS 帧）。 */
  frameCount: number;
  /** 收到的输出字节数（渲染帧可见单元格文本长度）。 */
  byteCount: number;
  /** 实际绘制次数。 */
  flushCount: number;
  /** 实际绘制的字节数。 */
  flushByteCount: number;
  /** 单次落地的最大耗时（ms，含解析排队前的同步部分）。 */
  maxFlushMs: number;
  /** 最近一次落地时间（epoch ms）。 */
  lastFlushAt: number;
  /** 发送给 PTY 的按键事件数（按下）。 */
  inputKeyCount: number;
  /** 按键事件携带的可打印字符数（UTF-16 码元）。 */
  inputKeyChars: number;
  /** 经文本通道发送的次数（输入法提交/输入事件/失焦补发）。 */
  inputTextCount: number;
  /** 经文本通道发送的字符数（UTF-16 码元）。 */
  inputTextChars: number;
  /** 粘贴次数。 */
  inputPasteCount: number;
  /** 粘贴字符数（UTF-16 码元）。 */
  inputPasteChars: number;
  /** 因输入法组字中/229 键码被跳过的按键数（持续增长但无 compositionEnd 说明组字状态可能卡住）。 */
  inputComposingSkipCount: number;
  /** 终端获得键盘焦点次数。 */
  focusGainCount: number;
  /** 终端失去键盘焦点次数。 */
  focusLostCount: number;
  /** 输入法组字开始/更新/结束次数。 */
  compositionStartCount: number;
  compositionUpdateCount: number;
  compositionEndCount: number;
  /** 提交给后端的网格 resize 次数。 */
  resizeRequestCount: number;
  /** 画布 backing store 实际重设尺寸次数（含拖拽冻结期间的即时重设）。 */
  rendererResizeCount: number;
  /** 最近一次绘制使用的渲染器类型。 */
  rendererKind: TerminalPerfRendererKind;
  /** 最近一次绘制时屏幕网格列数/行数。 */
  cols: number;
  rows: number;
  /** 最近一次绘制时宿主视口 CSS 尺寸与设备像素比。 */
  viewportWidth: number;
  viewportHeight: number;
  dpr: number;
  /** 最近一次绘制时的单元格尺寸（CSS px）。 */
  cellWidth: number;
  cellHeight: number;
  /** 最近一次输入 / 网格提交 / 绘制时间（epoch ms）。 */
  lastInputAt: number;
  lastResizeAt: number;
  lastRenderAt: number;
}

/** 全局累计（会话释放后仍保留，用于观察长期速率）。 */
export interface TerminalPerfTotals {
  frameCount: number;
  byteCount: number;
  flushCount: number;
  flushByteCount: number;
  maxFlushMs: number;
  inputKeyCount: number;
  inputKeyChars: number;
  inputTextCount: number;
  inputTextChars: number;
  inputPasteCount: number;
  inputPasteChars: number;
  inputComposingSkipCount: number;
  focusGainCount: number;
  focusLostCount: number;
  compositionStartCount: number;
  compositionUpdateCount: number;
  compositionEndCount: number;
  resizeRequestCount: number;
  rendererResizeCount: number;
  rendererFallbackCount: number;
  protocolErrorCount: number;
  wsErrorCount: number;
  wsReconnectCount: number;
  errorFrameCount: number;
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

interface TerminalRenderStateSample {
  rendererKind: TerminalPerfRendererKind;
  cols: number;
  rows: number;
  viewportWidth: number;
  viewportHeight: number;
  dpr: number;
  cellWidth: number;
  cellHeight: number;
}

const sessions = new Map<string, SessionPerfCounters>();
const totals: TerminalPerfTotals = {
  frameCount: 0,
  byteCount: 0,
  flushCount: 0,
  flushByteCount: 0,
  maxFlushMs: 0,
  inputKeyCount: 0,
  inputKeyChars: 0,
  inputTextCount: 0,
  inputTextChars: 0,
  inputPasteCount: 0,
  inputPasteChars: 0,
  inputComposingSkipCount: 0,
  focusGainCount: 0,
  focusLostCount: 0,
  compositionStartCount: 0,
  compositionUpdateCount: 0,
  compositionEndCount: 0,
  resizeRequestCount: 0,
  rendererResizeCount: 0,
  rendererFallbackCount: 0,
  protocolErrorCount: 0,
  wsErrorCount: 0,
  wsReconnectCount: 0,
  errorFrameCount: 0,
};

const sessionVisibility = new Map<string, boolean>();

let poolProbe: (() => PoolPerfProbe) | null = null;

function emptySessionCounters(): SessionPerfCounters {
  return {
    frameCount: 0,
    byteCount: 0,
    flushCount: 0,
    flushByteCount: 0,
    maxFlushMs: 0,
    lastFlushAt: 0,
    inputKeyCount: 0,
    inputKeyChars: 0,
    inputTextCount: 0,
    inputTextChars: 0,
    inputPasteCount: 0,
    inputPasteChars: 0,
    inputComposingSkipCount: 0,
    focusGainCount: 0,
    focusLostCount: 0,
    compositionStartCount: 0,
    compositionUpdateCount: 0,
    compositionEndCount: 0,
    resizeRequestCount: 0,
    rendererResizeCount: 0,
    rendererKind: 'none',
    cols: 0,
    rows: 0,
    viewportWidth: 0,
    viewportHeight: 0,
    dpr: 0,
    cellWidth: 0,
    cellHeight: 0,
    lastInputAt: 0,
    lastResizeAt: 0,
    lastRenderAt: 0,
  };
}

function entryOf(sessionId: string): SessionPerfCounters {
  let entry = sessions.get(sessionId);
  if (!entry) {
    entry = emptySessionCounters();
    sessions.set(sessionId, entry);
  }
  return entry;
}

function existingEntry(sessionId: string): SessionPerfCounters | undefined {
  return sessions.get(sessionId);
}

/** 记录一次进入前端的输出块。 */
export function recordOutputFrame(sessionId: string, bytes: number): void {
  const entry = entryOf(sessionId);
  entry.frameCount += 1;
  entry.byteCount += bytes;
  totals.frameCount += 1;
  totals.byteCount += bytes;
}

/** 记录一次渲染绘制落地（会话已释放时只更新全局累计，不复活会话条目）。 */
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

/** 记录发送给 PTY 的一次按键（`chars` 为随按键发送的可打印字符数）。 */
export function recordTerminalInputKey(sessionId: string, chars: number): void {
  const safeChars = Math.max(0, Math.trunc(chars));
  const entry = existingEntry(sessionId);
  totals.inputKeyCount += 1;
  totals.inputKeyChars += safeChars;
  if (entry) {
    entry.inputKeyCount += 1;
    entry.inputKeyChars += safeChars;
    entry.lastInputAt = Date.now();
  }
}

/** 记录经文本通道发送的一次输入（输入法提交/输入事件/失焦补发）。 */
export function recordTerminalInputText(sessionId: string, chars: number): void {
  const safeChars = Math.max(0, Math.trunc(chars));
  const entry = existingEntry(sessionId);
  totals.inputTextCount += 1;
  totals.inputTextChars += safeChars;
  if (entry) {
    entry.inputTextCount += 1;
    entry.inputTextChars += safeChars;
    entry.lastInputAt = Date.now();
  }
}

/** 记录一次粘贴。 */
export function recordTerminalPaste(sessionId: string, chars: number): void {
  const safeChars = Math.max(0, Math.trunc(chars));
  const entry = existingEntry(sessionId);
  totals.inputPasteCount += 1;
  totals.inputPasteChars += safeChars;
  if (entry) {
    entry.inputPasteCount += 1;
    entry.inputPasteChars += safeChars;
    entry.lastInputAt = Date.now();
  }
}

/** 记录因输入法组字中/229 键码被跳过的按键。 */
export function recordTerminalComposingSkip(sessionId: string): void {
  const entry = existingEntry(sessionId);
  totals.inputComposingSkipCount += 1;
  if (entry) {
    entry.inputComposingSkipCount += 1;
  }
}

/** 记录终端获得/失去焦点。 */
export function recordTerminalFocus(sessionId: string, gained: boolean): void {
  const entry = existingEntry(sessionId);
  if (gained) {
    totals.focusGainCount += 1;
    if (entry) {
      entry.focusGainCount += 1;
    }
  } else {
    totals.focusLostCount += 1;
    if (entry) {
      entry.focusLostCount += 1;
    }
  }
}

/** 记录输入法组字阶段。 */
export function recordTerminalComposition(
  sessionId: string,
  phase: 'start' | 'update' | 'end',
): void {
  const entry = existingEntry(sessionId);
  if (phase === 'start') {
    totals.compositionStartCount += 1;
    if (entry) {
      entry.compositionStartCount += 1;
    }
  } else if (phase === 'update') {
    totals.compositionUpdateCount += 1;
    if (entry) {
      entry.compositionUpdateCount += 1;
    }
  } else {
    totals.compositionEndCount += 1;
    if (entry) {
      entry.compositionEndCount += 1;
    }
  }
}

/** 记录向 PTY 提交一次网格 resize（节流器 settle 后的真实提交）。 */
export function recordTerminalResizeRequest(sessionId: string): void {
  const entry = existingEntry(sessionId);
  totals.resizeRequestCount += 1;
  if (entry) {
    entry.resizeRequestCount += 1;
    entry.lastResizeAt = Date.now();
  }
}

/** 记录画布 backing store 实际重设尺寸。 */
export function recordTerminalRendererResize(sessionId: string): void {
  const entry = existingEntry(sessionId);
  totals.rendererResizeCount += 1;
  if (entry) {
    entry.rendererResizeCount += 1;
  }
}

/** 记录最近一次绘制使用的渲染器。 */
export function setTerminalSessionRendererKind(
  sessionId: string,
  kind: TerminalPerfRendererKind,
): void {
  if (!sessionId) {
    return;
  }
  entryOf(sessionId).rendererKind = kind;
}

/** 记录最近一次绘制的网格/视口/字体度量快照。 */
export function recordTerminalRenderState(
  sessionId: string,
  state: TerminalRenderStateSample,
): void {
  const entry = existingEntry(sessionId);
  if (!entry) {
    return;
  }
  entry.rendererKind = state.rendererKind;
  entry.cols = state.cols;
  entry.rows = state.rows;
  entry.viewportWidth = state.viewportWidth;
  entry.viewportHeight = state.viewportHeight;
  entry.dpr = state.dpr;
  entry.cellWidth = state.cellWidth;
  entry.cellHeight = state.cellHeight;
  entry.lastRenderAt = Date.now();
}

/** 记录渲染器降级（WebGL2 创建失败或上下文丢失后回退 Canvas2D）。 */
export function recordTerminalRendererFallback(): void {
  totals.rendererFallbackCount += 1;
}

/** 记录渲染/图片二进制帧解码失败。 */
export function recordTerminalProtocolError(): void {
  totals.protocolErrorCount += 1;
}

/** 记录 PTY WebSocket 错误。 */
export function recordPtyWsError(): void {
  totals.wsErrorCount += 1;
}

/** 记录 PTY WebSocket 计划重连。 */
export function recordPtyWsReconnect(): void {
  totals.wsReconnectCount += 1;
}

/** 记录后端返回的 error 控制帧。 */
export function recordTerminalErrorFrame(): void {
  totals.errorFrameCount += 1;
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
  totals.inputKeyCount = 0;
  totals.inputKeyChars = 0;
  totals.inputTextCount = 0;
  totals.inputTextChars = 0;
  totals.inputPasteCount = 0;
  totals.inputPasteChars = 0;
  totals.inputComposingSkipCount = 0;
  totals.focusGainCount = 0;
  totals.focusLostCount = 0;
  totals.compositionStartCount = 0;
  totals.compositionUpdateCount = 0;
  totals.compositionEndCount = 0;
  totals.resizeRequestCount = 0;
  totals.rendererResizeCount = 0;
  totals.rendererFallbackCount = 0;
  totals.protocolErrorCount = 0;
  totals.wsErrorCount = 0;
  totals.wsReconnectCount = 0;
  totals.errorFrameCount = 0;
}
