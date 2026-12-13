import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import { WebLinksAddon } from '@xterm/addon-web-links';
import { WebglAddon } from '@xterm/addon-webgl';
import { useAppStore } from '@stores/slicedStore';
import { clampTerminalFontSize } from '@stores/slices/terminalSliceTypes';
import { shouldFitTerminal } from './terminalFitGuard';
import {
  dropSessionCounters,
  recordOutputFlush,
  recordOutputFrame,
  registerPoolPerfProbe,
} from './terminalPerfCounters';
import { installCursorLineReflowPatch } from './xtermCursorReflow';

/**
 * 每会话单帧解析预算（可见会话）：预算路径一次最多交给 xterm 256 KiB。
 *
 * 没有预算时，一帧内攒下的全部字节会塞进一次 `terminal.write`，xterm 的解析与
 * 渲染会把主线程整段占住；有预算后，超出的部分留到下一帧，输入/悬停仍能拿到时间片。
 * 例外：`applyGrid` / `rekey` 前的同步落地（`flushWriteBufferSync`）为保顺序会一次写完
 * 当前积压（受 4 MiB 内存上限约束），不走预算。
 */
const PARSE_BUDGET_VISIBLE = 256 * 1024;
/**
 * 不可见会话（标签已切走 / 宿主已卸载）的单帧预算。
 *
 * 主线程是所有终端共享的：后台标签的刷屏不应抢走可见标签的解析时间。
 * 8 KiB/帧（约 480 KiB/s）足以让普通 TUI 跟得上；积压超过上限时回落到全速，
 * 宁可多花 CPU 也不破坏终端状态（见 `HIDDEN_BACKLOG_FALLBACK`）。
 */
const PARSE_BUDGET_HIDDEN = 8 * 1024;
/** 不可见会话允许积压的上限；超过即回落到可见预算（正确性优先）。 */
const HIDDEN_BACKLOG_FALLBACK = 2 * 1024 * 1024;

/**
 * 会话是否"在用户眼前"。
 *
 * 只看 `isConnected` 不够：右面板各工具页是常驻挂载 + `hidden` 属性切换（切到文件/变更
 * 面板时终端仍在文档里）。
 *
 * 已知边界：右面板折叠（grid 轨道归零 + opacity/transform 过渡，且 `adl:ui.rightCollapsed`
 * 是持久化状态）不会命中 `[hidden]`，折叠期间仍按可见预算解析。这里不补零尺寸测量：
 * `clientWidth` / `getBoundingClientRect` 会强制布局，放在每帧路径上的代价高于它省下的解析。
 */
function isHostVisible(hostEl: HTMLDivElement): boolean {
  return hostEl.isConnected && hostEl.closest('[hidden]') === null;
}

const TERM_LOG_PREFIX = '[adl-terminal]';
const isTermTestEnv = import.meta.env.TEST;

function termDebug(event: string, payload: Record<string, unknown>): void {
  if (isTermTestEnv) {
    return;
  }
  console.debug(TERM_LOG_PREFIX, event, payload);
}

/** 当前生效字号：store 值经统一钳制（与写侧/读侧同口径）。 */
export function readTerminalFontSize(): number {
  return clampTerminalFontSize(useAppStore.getState().terminalFontSize);
}

/** 读取缓冲区类型（实例可能已被释放：异常时按 unknown 处理，仅用于日志）。 */
function bufferTypeOf(terminal: Terminal): string {
  try {
    return terminal.buffer.active.type;
  } catch {
    return 'unknown';
  }
}

/** 实时终端回滚缓冲行数。 */
const TERMINAL_SCROLLBACK_LINES = 5000;

export interface PooledXterm {
  terminal: Terminal;
  fitAddon: FitAddon;
  hostEl: HTMLDivElement;
  sessionId: string;
  /** TUI（备用屏幕）期间启用的 WebGL 渲染器；shell 不加载。 */
  webglAddon?: WebglAddon;
  /**
   * 每次网格提交之后的回调（由挂载侧注册，用于把当前网格尺寸上报 PTY）。
   *
   * 放在池里而不是只让 `TerminalResizeController` 上报：字号调整、重挂补 fit 也经
   * `applyGrid` 改网格，上报由池统一回调（谁改了网格谁负责通知），避免 PTY 与 xterm
   * 网格分叉。回调携带报告尺寸（提交后 xterm 的 cols/rows），尺寸未变时也会触发；
   * 出生尺寸例外：`acquire` 建实例时直接 `resize`，早于回调注册。
   */
  onGridApplied?: (cols: number, rows: number) => void;
}

export class TerminalXtermPool {
  private pool = new Map<string, PooledXterm>();
  private writeBuffers = new Map<string, string[]>();
  /**
   * 每会话待写字节数（与 `writeBuffers` 同步维护）。
   *
   * 此前每次入队都对全部待写 chunk 做一次 `reduce` 求和：一帧内 k 个 chunk 的
   * 总代价是 O(k²)，高吞吐会话（构建输出 / TUI 重绘）在输出洪峰里白烧主线程。
   * 改为入队 O(1)、落地时 O(1) 复位。
   */
  private writeBufferBytes = new Map<string, number>();
  private writeFlushScheduled = new Set<string>();
  /** 待提交的网格尺寸（同一会话只保留最后一帧目标）。 */
  private pendingGrid = new Map<string, { cols: number; rows: number }>();
  /** 已排队「解析队列排空后提交网格」的会话。 */
  private gridScheduled = new Set<string>();
  /**
   * 会话出生尺寸（PTY 创建时刻的实测列/行）：acquire 建实例时同步套用，
   * 保证池几何与 PTY 几何从出生就一致。shell 按 PTY 尺寸排版输出，
   * 采集读池 buffer —— 两边任一时刻不一致，落盘的就是被重排版的错行
   * （曾实测 PTY 226 列而池 25 列，`ls` 被拦腰截断 baked 进历史）。
   * 无记录时（老会话/测试）跳过，沿用原 rAF fit 路径。
   */
  private birthDims = new Map<string, { cols: number; rows: number }>();

  /** 复用式尺寸测量终端：首次建实例，之后只改宿主尺寸再 fit，避免每次建 PTY
   * 都构造/销毁一整个 xterm（见 `measureDimensions`）。 */
  private measureEntry: {
    terminal: Terminal;
    fitAddon: FitAddon;
    hostEl: HTMLDivElement;
    fontSize: number;
    fontFamily: string;
  } | null = null;

  /** 池条目尚未建立时的输出缓冲：shell 首次提示符可能早于 xterm 挂载，先暂存，
   * acquire 时一次性写入，避免丢首屏输出。单条有上限；条目在 release/dropPending 时清理。 */
  private pendingOutput = new Map<string, string>();
  private static MAX_PENDING_OUTPUT = 256 * 1024;
  /**
   * 待写队列的内存上限（每会话）。超过即同步落地一次，避免窗口被最小化、
   * rAF 被节流时队列无限增长；预算调度正常运行时远达不到该值。
   */
  private static MAX_PENDING_WRITE_BYTES = 4 * 1024 * 1024;

  constructor() {
    // 把「池里各会话的积压与可见性」交给性能计数模块（避免两侧反向 import）。
    registerPoolPerfProbe(() => ({
      poolSize: this.pool.size,
      sessions: [...this.writeBufferBytes.entries()].map(([sessionId, backlogBytes]) => {
        const entry = this.pool.get(sessionId);
        return {
          sessionId,
          backlogBytes,
          hidden: entry ? !isHostVisible(entry.hostEl) : true,
        };
      }),
    }));
  }

  /**
   * 记录会话出生尺寸（PTY 创建后、XtermTerminal 挂载前调用，挂载时 acquire 消费）。
   * 若该会话的实例已存在（kill→重新激活的 rekey 复用路径，或挂载早于 PTY 创建），
   * 直接套用到例上，不写待消费表——否则该 key 会留在待消费表，直到 release 清理。
   */
  setBirthDims(sessionId: string, cols: number, rows: number): void {
    if (cols <= 0 || rows <= 0) {
      return;
    }
    const existing = this.get(sessionId);
    if (existing) {
      // 实例已存在：kill→重新激活的 rekey 复用路径会先改名再调用本方法，
      // 必须就地套用；走 applyGrid 才能保证「先落地待写输出、再改网格」的顺序。
      this.applyGrid(sessionId, cols, rows);
      return;
    }
    this.birthDims.set(sessionId, { cols, rows });
  }

  /**
   * 按目标容器尺寸测量终端列/行，供 PTY 出生尺寸使用。
   *
   * 复用同一个离屏终端：首次调用才构造 xterm，后续只改宿主宽高再 fit。
   * 测量宿主与旧实现（容器内临时 div，宽高 100%）同尺寸口径，保持既有
   * 初始 cols/rows 不变。
   */
  measureDimensions(width: number, height: number): { cols: number; rows: number } | null {
    if (!Number.isFinite(width) || !Number.isFinite(height) || width <= 0 || height <= 0) {
      return null;
    }
    const fontSize = readTerminalFontSize();
    const fontFamily = readTerminalFontFamily();
    if (
      !this.measureEntry ||
      this.measureEntry.fontSize !== fontSize ||
      this.measureEntry.fontFamily !== fontFamily
    ) {
      this.measureEntry?.terminal.dispose();
      this.measureEntry?.hostEl.remove();
      const hostEl = document.createElement('div');
      hostEl.setAttribute('aria-hidden', 'true');
      hostEl.style.cssText =
        'position:fixed;left:-10000px;top:0;visibility:hidden;pointer-events:none;overflow:hidden;';
      const terminal = new Terminal({
        fontSize,
        fontFamily,
        rows: 24,
        cols: 80,
        allowProposedApi: true,
      });
      const fitAddon = new FitAddon();
      terminal.loadAddon(fitAddon);
      document.body.appendChild(hostEl);
      terminal.open(hostEl);
      this.measureEntry = { terminal, fitAddon, hostEl, fontSize, fontFamily };
    }
    const entry = this.measureEntry;
    entry.hostEl.style.width = `${width}px`;
    entry.hostEl.style.height = `${height}px`;
    try {
      entry.fitAddon.fit();
      const dims = entry.fitAddon.proposeDimensions();
      if (dims && dims.cols > 0 && dims.rows > 0) {
        return { cols: dims.cols, rows: dims.rows };
      }
    } catch {
      // 隐藏/零尺寸等不可测场景：调用方回退默认 80×24
    }
    return null;
  }

  private flushWriteBufferSync(sessionId: string): number {
    this.writeFlushScheduled.delete(sessionId);
    const pending = this.writeBuffers.get(sessionId);
    if (!pending || pending.length === 0) {
      this.writeBufferBytes.delete(sessionId);
      return 0;
    }
    this.writeBuffers.delete(sessionId);
    this.writeBufferBytes.delete(sessionId);
    const entry = this.get(sessionId);
    if (!entry) {
      return 0;
    }
    const joined = pending.join('');
    const start = performance.now();
    try {
      entry.terminal.write(joined);
    } catch (error) {
      termDebug('output.flush-sync-error', {
        sessionId,
        bytes: joined.length,
        error: error instanceof Error ? error.message : String(error),
      });
      return 0;
    }
    recordOutputFlush(sessionId, joined.length, performance.now() - start);
    return joined.length;
  }

  /**
   * 按字节预算从待写队列取一批（预算外的部分留在队列里，不改写顺序）。
   *
   * 切分点落在代理对中间时多带一个码元：xterm 的解析器能跨 `write` 保持转义序列状态，
   * 但孤立代理会渲染成乱码，必须避免。
   */
  private takeBudgeted(
    sessionId: string,
    budget: number,
  ): { data: string; remaining: number } | null {
    const chunks = this.writeBuffers.get(sessionId);
    if (!chunks || chunks.length === 0) {
      this.writeBufferBytes.delete(sessionId);
      return null;
    }
    const parts: string[] = [];
    let taken = 0;
    while (chunks.length > 0 && taken < budget) {
      const head = chunks[0] ?? '';
      const room = budget - taken;
      if (head.length <= room) {
        parts.push(head);
        taken += head.length;
        chunks.shift();
        continue;
      }
      let cut = Math.max(1, room);
      const code = head.charCodeAt(cut - 1);
      if (code >= 0xd800 && code <= 0xdbff) {
        cut += 1;
      }
      parts.push(head.slice(0, cut));
      chunks[0] = head.slice(cut);
      taken += cut;
      break;
    }
    if (chunks.length === 0) {
      this.writeBuffers.delete(sessionId);
      this.writeBufferBytes.delete(sessionId);
    } else {
      this.writeBufferBytes.set(
        sessionId,
        Math.max(0, (this.writeBufferBytes.get(sessionId) ?? 0) - taken),
      );
    }
    return { data: parts.join(''), remaining: this.writeBufferBytes.get(sessionId) ?? 0 };
  }

  /**
   * rAF 落地：按会话可见性取预算内的一批交给 xterm，积压留到下一帧。
   *
   * 可见会话 256 KiB/帧，不可见会话 8 KiB/帧；积压达到 2 MiB 的不可见会话回落到
   * 可见预算（不允许因为降级把终端状态憋坏）。
   */
  private flushScheduledBatch(sessionId: string): void {
    this.writeFlushScheduled.delete(sessionId);
    const entry = this.get(sessionId);
    if (!entry) {
      this.writeBuffers.delete(sessionId);
      this.writeBufferBytes.delete(sessionId);
      return;
    }
    const backlog = this.writeBufferBytes.get(sessionId) ?? 0;
    const hidden = !isHostVisible(entry.hostEl);
    const budget =
      hidden && backlog < HIDDEN_BACKLOG_FALLBACK ? PARSE_BUDGET_HIDDEN : PARSE_BUDGET_VISIBLE;
    const batch = this.takeBudgeted(sessionId, budget);
    if (!batch) {
      return;
    }
    const start = performance.now();
    try {
      entry.terminal.write(batch.data, () => {
        const flushMs = Math.round(performance.now() - start);
        recordOutputFlush(sessionId, batch.data.length, flushMs);
        if (flushMs >= 16 || batch.data.length >= 32 * 1024) {
          termDebug('output.flush', {
            sessionId,
            bytes: batch.data.length,
            flushMs,
            hidden,
            remaining: batch.remaining,
          });
        }
      });
    } catch (error) {
      termDebug('output.flush-error', {
        sessionId,
        bytes: batch.data.length,
        error: error instanceof Error ? error.message : String(error),
      });
      return;
    }
    if (batch.remaining > 0 && !this.writeFlushScheduled.has(sessionId)) {
      this.writeFlushScheduled.add(sessionId);
      requestAnimationFrame(() => this.flushScheduledBatch(sessionId));
    }
  }

  private enqueueWrite(sessionId: string, data: string): void {
    const bufferedBytes = this.writeBufferBytes.get(sessionId) ?? 0;
    if (
      bufferedBytes > 0 &&
      bufferedBytes + data.length > TerminalXtermPool.MAX_PENDING_WRITE_BYTES
    ) {
      const flushed = this.flushWriteBufferSync(sessionId);
      if (flushed > 0) {
        termDebug('output.flush-cap', {
          sessionId,
          flushedBytes: flushed,
          incomingBytes: data.length,
        });
      }
    }
    const nextChunks = this.writeBuffers.get(sessionId) ?? [];
    nextChunks.push(data);
    this.writeBuffers.set(sessionId, nextChunks);
    this.writeBufferBytes.set(sessionId, (this.writeBufferBytes.get(sessionId) ?? 0) + data.length);
    if (this.writeFlushScheduled.has(sessionId)) {
      return;
    }
    this.writeFlushScheduled.add(sessionId);
    requestAnimationFrame(() => this.flushScheduledBatch(sessionId));
  }

  /**
   * 网格尺寸变更的提交入口：除 `acquire` 的出生尺寸外，改列/行走这里（resize 排在
   * xterm 解析队列之后）。
   *
   * xterm 的 `write()` 是异步解析（WriteBuffer 按 12ms 预算分片，回调在解析完成后触发），
   * 而 `resize()` 是同步的：直接 `resize()` 会插进「上一帧已收但还没解析完」之间，
   * 把旧几何的字节写进新网格，落在应用自己模型之外的单元格上（重影 / 错行 / 右侧残片，
   * 只有整屏清空才能恢复）。
   *
   * 因此这里把两个动作串成一条队列：先落地池内 rAF 合批输出，再用一次空写入把
   * 「提交网格」排到 xterm 解析队列末尾；回调触发时前面的字节已经解析完。
   * 每次提交后调用 `onGridApplied` 并携带提交后的网格尺寸（挂载侧据此上报 PTY——
   * 上报必须在改网格之后，否则应用会在旧网格上重绘）。
   */
  applyGrid(sessionId: string, cols: number, rows: number): void {
    if (cols <= 0 || rows <= 0) {
      return;
    }
    const entry = this.get(sessionId);
    if (!entry) {
      return;
    }
    // 同一会话只保留最后一帧目标尺寸：拖动期间的中间尺寸不需要逐个提交。
    this.pendingGrid.set(sessionId, { cols, rows });
    if (this.gridScheduled.has(sessionId)) {
      return;
    }
    this.gridScheduled.add(sessionId);
    // 先落地自己的合批，避免它们排到空写入之后才解析。
    this.flushWriteBufferSync(sessionId);
    try {
      entry.terminal.write('', () => this.commitGrid(sessionId));
    } catch (error) {
      termDebug('grid.schedule-error', {
        sessionId,
        error: error instanceof Error ? error.message : String(error),
      });
      this.commitGrid(sessionId);
    }
  }

  private commitGrid(sessionId: string): void {
    this.gridScheduled.delete(sessionId);
    const dims = this.pendingGrid.get(sessionId);
    this.pendingGrid.delete(sessionId);
    const entry = this.get(sessionId);
    if (!entry || !dims) {
      return;
    }
    // 解析回调到达前仍可能到达旧几何字节：它们已经在 xterm 解析队列里，本函数
    // 无法改变「它们在 resize 之后解析」这一事实；这类残留通常由应用收到 resize
    // 后的整屏重绘覆盖（TUI 自己会重画）。此处不再 flush，避免留下「把改网格夹在
    // 两段落地之间」的错误暗示。
    const { cols, rows } = dims;
    if (entry.terminal.cols !== cols || entry.terminal.rows !== rows) {
      // WebGL 渲染器 resize 时画布尺寸与纹理会短暂不同步，合成器把旧帧拉伸到新尺寸，
      // 表现为「TUI 瞬间假变大再消失」；先隐藏画布，下一帧渲染完成再显示。
      const element = entry.terminal.element;
      const hideForWebgl = Boolean(entry.webglAddon && element);
      if (hideForWebgl && element) {
        element.style.visibility = 'hidden';
      }
      // xterm 的光标行 reflow 由 `installCursorLineReflowPatch` 在实例创建时补齐：
      // 打开 reflowCursorLine（内容无损），补丁按同一逻辑偏移把光标放回 reflow 后的逻辑行。
      try {
        entry.terminal.resize(cols, rows);
      } catch (error) {
        termDebug('grid.resize-error', {
          sessionId,
          error: error instanceof Error ? error.message : String(error),
        });
      }
      if (hideForWebgl && element) {
        requestAnimationFrame(() => {
          element.style.visibility = '';
        });
      }
      termDebug('grid.applied', {
        sessionId,
        cols,
        rows,
        tui: bufferTypeOf(entry.terminal) === 'alternate',
        webgl: Boolean(entry.webglAddon),
      });
      try {
        entry.terminal.refresh(0, Math.max(0, entry.terminal.rows - 1));
      } catch {
        // refresh 失败不阻塞尺寸传播（实例可能已在回调前被释放）
      }
    }
    // 每次网格提交都上报（尺寸未变也报）：首次 fit 需要把出生尺寸同步给 PTY；
    // 运行时 applySessionSize 会按 PTY 实际尺寸去重，不会产生多余 IPC。
    // 不做延迟去抖：拖拽期网格已由控制器冻结，延迟会留下「emulator 已变宽、
    // shell 仍是旧宽度」的窗口，紧接着的按键会按旧宽度回显（用户 2026-12-12 反馈）。
    entry.onGridApplied?.(entry.terminal.cols, entry.terminal.rows);
  }

  /**
   * 按容器当前尺寸测量并收敛网格（字号变化 / 重挂 / 激活时用）。
   * 测量用当前渲染器与字号的真实字符度量，提交走 `applyGrid` 的排队路径。
   * 返回本次测得的尺寸（测量失败为 `null`），供调用方记录日志而不必重复测量。
   */
  requestFit(sessionId: string): { cols: number; rows: number } | null {
    const entry = this.get(sessionId);
    if (!entry) {
      return null;
    }
    try {
      const dims = entry.fitAddon.proposeDimensions();
      if (dims && dims.cols > 0 && dims.rows > 0) {
        this.applyGrid(sessionId, dims.cols, dims.rows);
        return { cols: dims.cols, rows: dims.rows };
      }
    } catch (error) {
      termDebug('grid.fit-error', {
        sessionId,
        error: error instanceof Error ? error.message : String(error),
      });
    }
    return null;
  }

  /** 向会话写入输出；池条目尚未建立时先缓冲，acquire 时补写。 */
  write(sessionId: string, data: string): void {
    recordOutputFrame(sessionId, data.length);
    const existing = this.get(sessionId);
    if (existing) {
      this.enqueueWrite(sessionId, data);
      if (isTermTestEnv) {
        // 测试环境没有真实帧节奏：入队后立即按同一预算逻辑落地，
        // 既保留「写即可见」的既有语义，也让用例走生产接线（write → enqueueWrite → flush）。
        this.flushScheduledBatch(sessionId);
      }
      return;
    }
    const buffered = (this.pendingOutput.get(sessionId) ?? '') + data;
    if (buffered.length > TerminalXtermPool.MAX_PENDING_OUTPUT) {
      // 首屏补写是尽力而为：超限时整段丢弃，避免按 UTF-16 码元截断切坏转义序列/代理对，
      // 把后半段控制序列补进新终端造成错误状态。条目数由 release/dropPending 清理。
      this.pendingOutput.delete(sessionId);
      termDebug('pending.drop-overflow', { sessionId, buffered: buffered.length });
      return;
    }
    this.pendingOutput.set(sessionId, buffered);
  }

  /** 丢弃某会话的待补写缓冲（退役/终止/复用失败时调用，避免死会话缓冲累积）。 */
  dropPending(sessionId: string): void {
    this.pendingOutput.delete(sessionId);
  }

  /**
   * 把旧会话的 xterm 实例改名给新会话（kill → 重新激活复用同一窗格实例）：
   * 用 RIS（`\x1bc`）排到写队列末尾，让旧会话已排队的字节先落完再清屏；xterm 的
   * `reset()` 不清待处理写队列与 parser（上游 CoreBrowserTerminal 注释明确），
   * 因此不能用它来承诺“旧字节不会落进新会话”。
   * 返回 false 表示没有可复用实例，调用方按正常路径新建。
   */
  rekey(fromSessionId: string, toSessionId: string): boolean {
    if (fromSessionId === toSessionId) {
      return this.pool.has(toSessionId);
    }
    const entry = this.get(fromSessionId);
    if (!entry) {
      this.dropPending(fromSessionId);
      this.writeBuffers.delete(fromSessionId);
      this.writeBufferBytes.delete(fromSessionId);
      this.writeFlushScheduled.delete(fromSessionId);
      this.pendingGrid.delete(fromSessionId);
      this.gridScheduled.delete(fromSessionId);
      dropSessionCounters(fromSessionId);
      return false;
    }
    this.flushWriteBufferSync(fromSessionId);
    dropSessionCounters(fromSessionId);
    this.pendingGrid.delete(fromSessionId);
    this.gridScheduled.delete(fromSessionId);
    this.pool.delete(fromSessionId);
    entry.sessionId = toSessionId;
    // 旧会话的视图（及其尺寸上报回调）已卸载：清掉，等新视图重新注册。
    entry.onGridApplied = undefined;
    this.pool.set(toSessionId, entry);
    try {
      // RIS（`\x1bc`）会重建 Buffer 实例：解析完成后再装一次光标行补丁，
      // 否则复用窗格之后 resize 时光标不再跟随（reset 不保留我们包装的 resize）。
      entry.terminal.write('\x1bc', () => installCursorLineReflowPatch(entry.terminal));
    } catch {
      // 写入失败时放弃该实例，交给正常 acquire 重建；先 dispose 再摘 DOM。
      try {
        entry.terminal.dispose();
      } catch {
        // 实例已不可用，dispose 失败无需再处理
      }
      this.pool.delete(toSessionId);
      entry.hostEl.remove();
      return false;
    }
    return true;
  }

  /** 把池条目建立前缓冲的输出补写到目标条目（新建或已存在；无缓冲则空操作）。 */
  private flushPending(sessionId: string, terminal: Terminal): void {
    const pending = this.pendingOutput.get(sessionId);
    if (!pending) {
      return;
    }
    terminal.write(pending);
    this.pendingOutput.delete(sessionId);
  }

  /**
   * TUI（备用屏幕）启用 WebGL 渲染器；shell 保持默认 DOM 渲染器。
   *
   * shell 与 TUI 都在拖拽期间冻结、停止变化后一次提交；DOM 渲染器用于 shell
   * （resize 不会像 WebGL 那样清空画布产生黑帧），TUI 用 WebGL 并在冻结后全量重绘。
   * 切换渲染器会改变字符宽度度量，调用方需在切换后重新 fit 一次。
   */
  enableWebgl(sessionId: string): void {
    const entry = this.get(sessionId);
    if (!entry || entry.webglAddon) {
      return;
    }
    const addon = this.tryLoadWebglAddon(entry.terminal, sessionId);
    if (!addon) {
      return;
    }
    entry.webglAddon = addon;
    termDebug('renderer.webgl-enabled', { sessionId });
  }

  /** 离开备用屏幕时恢复 DOM 渲染器（shell 使用 DOM 渲染器；拖拽期由控制器冻结）。 */
  disableWebgl(sessionId: string): void {
    const entry = this.get(sessionId);
    if (!entry?.webglAddon) {
      return;
    }
    try {
      entry.webglAddon.dispose();
    } catch {
      // dispose 失败时由渲染器自身回退
    }
    entry.webglAddon = undefined;
    termDebug('renderer.webgl-disabled', { sessionId });
  }

  private tryLoadWebglAddon(terminal: Terminal, sessionId: string): WebglAddon | undefined {
    try {
      const addon = new WebglAddon();
      addon.onContextLoss(() => {
        termDebug('renderer.webgl-context-lost', { sessionId });
        try {
          addon.dispose();
        } catch {
          // ignore dispose failure; xterm falls back to DOM renderer
        }
        const entry = this.get(sessionId);
        if (entry?.webglAddon === addon) {
          entry.webglAddon = undefined;
        }
      });
      terminal.loadAddon(addon);
      return addon;
    } catch (error) {
      termDebug('renderer.webgl-fallback', {
        sessionId,
        error: error instanceof Error ? error.message : String(error),
      });
      return undefined;
    }
  }

  acquire(sessionId: string, container: HTMLDivElement): PooledXterm {
    // 同一容器只允许挂一个 hostEl。会话 id 变化（重启恢复时旧会话被新会话替换）会让
    // 新 entry 被 append 到同一个容器，若不摘掉旧 entry 就会上下堆叠、互相遮挡。
    // 只从 DOM 摘除（detach），entry 仍保留在池中，切回该会话时可直接复用其 buffer。
    for (const entry of this.pool.values()) {
      if (entry.sessionId !== sessionId && entry.hostEl.parentElement === container) {
        entry.hostEl.remove();
      }
    }

    const existing = this.get(sessionId);
    if (existing) {
      this.flushPending(sessionId, existing.terminal);
      if (existing.hostEl.parentElement !== container) {
        container.appendChild(existing.hostEl);
        if (shouldFitTerminal(existing.hostEl)) {
          // 重挂时容器几何可能变了：按当前字/渲染器度量收敛网格，并上报 PTY。
          const dims = this.requestFit(sessionId);
          termDebug('reattach.fit', {
            sessionId,
            cols: dims?.cols,
            rows: dims?.rows,
          });
        } else {
          termDebug('reattach.skip-fit', {
            sessionId,
            hidden: document.hidden,
            width: existing.hostEl.clientWidth,
            height: existing.hostEl.clientHeight,
          });
        }
      }
      return existing;
    }

    const hostEl = document.createElement('div');
    // 内缩一个间距：绝对定位子元素相对 padding 盒布局，
    // 必须显式内缩才能让终端内容与区域边缘保持 var(--space-2) 间距。
    // 右侧不内缩：xterm 自绘滚动条需贴住区域右边缘（事项 5）。各边距须与容器
    // padding 同值，容器见 terminal-panel.css `.adl-terminal-canvas`（改一边必须改另一边）。
    hostEl.style.cssText =
      'position:absolute;top:var(--space-2, 8px);left:var(--space-2, 8px);right:0;bottom:var(--space-2, 8px);overflow:hidden;';

    const terminal = new Terminal({
      cursorBlink: true,
      fontSize: readTerminalFontSize(),
      fontFamily: readTerminalFontFamily(),
      theme: readTerminalTheme(),
      allowProposedApi: true,
      scrollback: TERMINAL_SCROLLBACK_LINES,
      scrollSensitivity: 1,
      disableStdin: false,
      cursorStyle: 'bar',
      cursorWidth: 1,
      // 光标行必须由模拟器自己重排：Windows 上 shell 走 OpenConsole 透传，
      // PowerShell/PSReadLine 收到 SIGWINCH 不会重绘当前提示符（见 xtermCursorReflow.ts）。
      reflowCursorLine: true,
    });

    // 在首次 resize 之前安装补丁：xterm 只重排光标行内容、不移动光标列，
    // 补丁按逻辑偏移把光标放回正确行列。
    installCursorLineReflowPatch(terminal);

    const fitAddon = new FitAddon();
    terminal.loadAddon(fitAddon);
    terminal.loadAddon(new WebLinksAddon());
    terminal.open(hostEl);

    // 出生尺寸同步套用（见 setBirthDims）：新建实例默认 80×24，
    // 若容器此时尚未布局，rAF fit 会量出极小值并粘住；
    // 先按 PTY 出生尺寸立住，再让 fit 按实际容器精调。
    const birth = this.birthDims.get(sessionId);
    if (birth) {
      try {
        terminal.resize(birth.cols, birth.rows);
      } catch {
        // 尺寸非法时退回 fit 路径
      }
      // 消费即删：会话出生尺寸只用于首次建实例，留着只会随会话数累积
      // （未挂载就被关闭的会话由 release 清理）。
      this.birthDims.delete(sessionId);
    }

    container.appendChild(hostEl);

    const entry: PooledXterm = {
      terminal,
      fitAddon,
      hostEl,
      sessionId,
    };
    this.pool.set(sessionId, entry);
    termDebug('acquire.create', {
      sessionId,
      fontSize: terminal.options.fontSize,
      fontFamily: terminal.options.fontFamily,
      devicePixelRatio: window.devicePixelRatio,
    });

    this.flushPending(sessionId, terminal);

    requestAnimationFrame(() => {
      if (!shouldFitTerminal(hostEl)) {
        return;
      }
      // 出生尺寸与容器实测可能差 1 列/行（离屏测量终端的宿主不含内缩）：
      // 这里按实际容器收敛并上报 PTY，避免 PTY 与网格长期差一列（右侧整条不刷新）。
      const dims = this.requestFit(sessionId);
      termDebug('acquire.initial-fit', {
        sessionId,
        cols: dims?.cols,
        rows: dims?.rows,
      });
    });

    return entry;
  }

  release(sessionId: string): void {
    this.dropPending(sessionId);
    this.writeBuffers.delete(sessionId);
    this.writeBufferBytes.delete(sessionId);
    this.writeFlushScheduled.delete(sessionId);
    this.pendingGrid.delete(sessionId);
    this.gridScheduled.delete(sessionId);
    dropSessionCounters(sessionId);
    const entry = this.get(sessionId);
    if (!entry) {
      this.birthDims.delete(sessionId);
      return;
    }
    entry.onGridApplied = undefined;

    try {
      entry.webglAddon?.dispose();
    } catch {
      // ignore addon dispose failures during teardown
    }
    try {
      entry.terminal.dispose();
    } catch {
      // ignore terminal dispose failures during teardown
    }
    entry.hostEl.remove();
    this.pool.delete(sessionId);
    this.birthDims.delete(sessionId);
  }

  get(sessionId: string): PooledXterm | undefined {
    return this.pool.get(sessionId);
  }

  /**
   * 全量套用新字号（菜单增大/减小字号）：逐实例设值；可见且已布局时按新字/渲染器
   * 度量重新收敛网格并上报 PTY（字号改了但不上报会让 PTY 与网格长期差若干列），
   * 否则交由挂载侧 ResizeObserver / 回焦补 fit 收敛。
   * 入口即钳制取整，与读侧 `readTerminalFontSize` 同口径（非法回退默认）。
   */
  setFontSize(size: number): void {
    const effective = clampTerminalFontSize(size);
    for (const entry of this.pool.values()) {
      // 赋值在 try 之外：options 写入失败是真缺陷，应直接抛出而不是吞掉；
      // 只有测量失败（实例已释放 / 尺寸不可测）才静默。
      if (entry.terminal.options) {
        entry.terminal.options.fontSize = effective;
      }
      if (shouldFitTerminal(entry.hostEl)) {
        this.requestFit(entry.sessionId);
      }
    }
    if (this.measureEntry) {
      this.measureEntry.terminal.options.fontSize = effective;
      this.measureEntry.fontSize = effective;
    }
  }

  syncTheme(): void {
    const theme = readTerminalTheme();
    for (const entry of this.pool.values()) {
      entry.terminal.options.theme = theme;
    }
  }
}

export function readTerminalFontFamily(): string {
  return (
    getComputedStyle(document.documentElement).getPropertyValue('--font-mono').trim() ||
    'Cascadia Code, Fira Code, Consolas, monospace'
  );
}

export function readTerminalTheme() {
  const style = getComputedStyle(document.documentElement);
  return {
    background: style.getPropertyValue('--bg-terminal').trim() || '#0c0c0c',
    foreground: style.getPropertyValue('--text-primary').trim() || '#d4d4d4',
    cursor: style.getPropertyValue('--text-primary').trim() || '#d4d4d4',
    selectionBackground: style.getPropertyValue('--selection').trim() || '#264f78',
    selectionInactiveBackground: style.getPropertyValue('--selection').trim() || '#264f78',
  };
}

/** Singleton pool instance */
export const terminalXtermPool = new TerminalXtermPool();
