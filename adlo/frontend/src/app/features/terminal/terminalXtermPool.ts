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
import { isTerminalSessionVisible } from './terminalOutputPacing';
import {
  getTerminalHostVisibility,
  setTerminalHostVisibility,
  clearTerminalHostVisibility,
} from './terminalHostVisibility';
import { scheduleTerminalFrame } from './terminalTiming';
import { TerminalWritePacer } from './terminalWritePacer';
import { TerminalGridCommitter } from './terminalGridCommitter';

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
  /**
   * 输出写入与首屏补写全部由节奏器负责（见 `terminalWritePacer.ts`）；
   * 池只提供实例查找、可见性与落地观测。
   */
  readonly pacer = new TerminalWritePacer(
    {
      hasTerminal: (sessionId) => this.get(sessionId) !== undefined,
      writeToTerminal: (sessionId, data, onParsed) => {
        const entry = this.get(sessionId);
        if (!entry) {
          return false;
        }
        entry.terminal.write(data, onParsed);
        return true;
      },
      isHostVisible: (sessionId) => this.isSessionVisible(sessionId),
      scheduleFrame: scheduleTerminalFrame,
      onFlush: (event) => {
        if (event.error) {
          termDebug('output.flush-error', {
            sessionId: event.sessionId,
            bytes: event.bytes,
            sync: event.sync,
            error: event.error instanceof Error ? event.error.message : String(event.error),
          });
          return;
        }
        recordOutputFlush(event.sessionId, event.bytes, event.elapsedMs);
        if (event.sync) {
          return;
        }
        // 高频 flush 诊断只在 dev 逐帧记录；发布版只在明显慢落地（>=50ms）时记一行，
        // 否则大输出 + 隐藏终端会持续刷 console.debug 并触发 debugLogCollector 收集/落盘。
        const slowFlush = import.meta.env.DEV
          ? event.elapsedMs >= 16 || event.bytes >= 32 * 1024
          : event.elapsedMs >= 50;
        if (slowFlush) {
          termDebug('output.flush', {
            sessionId: event.sessionId,
            bytes: event.bytes,
            flushMs: event.elapsedMs,
            hidden: event.hidden,
            remaining: event.remaining,
          });
        }
      },
      onOverflow: (sessionId, flushedBytes, incomingBytes) => {
        termDebug('output.flush-cap', { sessionId, flushedBytes, incomingBytes });
      },
      onPendingOverflow: (sessionId, bufferedBytes) => {
        termDebug('pending.drop-overflow', { sessionId, buffered: bufferedBytes });
      },
    },
    isTermTestEnv,
  );
  /** 待提交的网格尺寸与排队状态由 `TerminalGridCommitter` 拥有。 */
  readonly grid = new TerminalGridCommitter({
    getEntry: (sessionId) => this.get(sessionId),
    flushWrites: (sessionId) => this.pacer.flushSync(sessionId),
    onError: (sessionId, phase, error) => {
      termDebug(phase === 'schedule' ? 'grid.schedule-error' : 'grid.resize-error', {
        sessionId,
        error: error instanceof Error ? error.message : String(error),
      });
    },
    onApplied: (sessionId, cols, rows, webgl, tui) => {
      termDebug('grid.applied', { sessionId, cols, rows, tui, webgl });
    },
    scheduleFrame: scheduleTerminalFrame,
  });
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

  constructor() {
    // 把「池里各会话的积压 / 在途与可见性」交给性能计数模块（避免两侧反向 import）。
    registerPoolPerfProbe(() => ({
      poolSize: this.pool.size,
      sessions: this.pacer.snapshot().map(({ sessionId, backlogBytes, inFlightBytes }) => {
        return {
          sessionId,
          backlogBytes,
          inFlightBytes,
          hidden: !this.isSessionVisible(sessionId),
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

  /**
   * 网格尺寸变更的提交入口（实现见 `TerminalGridCommitter`）。
   *
   * 保持这个薄委托是因为挂载侧（出生尺寸）与测试用它作为公共入口；排队、解析队列
   * 顺序与上报全部在 committer 里，池不再持有 pendingGrid / gridScheduled。
   */
  applyGrid(sessionId: string, cols: number, rows: number): void {
    this.grid.apply(sessionId, cols, rows);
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
    this.pacer.write(sessionId, data);
  }

  /** 丢弃某会话的待补写缓冲（退役/终止/复用失败时调用，避免死会话缓冲累积）。 */
  dropPending(sessionId: string): void {
    this.pacer.dropPending(sessionId);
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
      this.pacer.drop(fromSessionId);
      this.pacer.dropPending(fromSessionId);
      this.grid.drop(fromSessionId);
      clearTerminalHostVisibility(fromSessionId);
      dropSessionCounters(fromSessionId);
      return false;
    }
    this.pacer.flushSync(fromSessionId);
    this.pacer.rekeySession(fromSessionId, toSessionId);
    dropSessionCounters(fromSessionId);
    this.grid.drop(fromSessionId);
    clearTerminalHostVisibility(fromSessionId);
    this.disableWebgl(fromSessionId);
    this.pool.delete(fromSessionId);
    entry.sessionId = toSessionId;
    // 旧会话的视图（及其尺寸上报回调）已卸载：清掉，等新视图重新注册。
    entry.onGridApplied = undefined;
    this.pool.set(toSessionId, entry);
    setTerminalHostVisibility(toSessionId, false);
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
    const pending = this.pacer.takePending(sessionId);
    if (pending === undefined) {
      return;
    }
    terminal.write(pending);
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

  /**
   * 挂载侧上报宿主可见性。仅对池内仍存在的会话写入登记表：关闭 / 改名后的迟到
   * 卸载清理落入「未知 id 直接返回」分支。
   */
  setHostVisible(sessionId: string, visible: boolean): void {
    if (!this.get(sessionId)) {
      return;
    }
    setTerminalHostVisibility(sessionId, visible);
  }

  /**
   * 按当前缓冲区类型与宿主 / 文档可见性对齐渲染器；返回是否发生了切换（调用方补 fit）。
   * 条件来源：备用屏幕 + 宿主可见 + 窗口未隐藏（与挂载侧共用）。
   */
  syncRenderer(sessionId: string, hostVisible: boolean): boolean {
    const entry = this.get(sessionId);
    if (!entry) {
      return false;
    }
    const hadWebgl = Boolean(entry.webglAddon);
    let bufferType = 'normal';
    try {
      bufferType = entry.terminal.buffer?.active?.type ?? 'normal';
    } catch {
      // 无法读取缓冲区类型时按普通 shell 处理
    }
    if (bufferType === 'alternate' && isTerminalSessionVisible(hostVisible)) {
      this.enableWebgl(sessionId);
    } else {
      this.disableWebgl(sessionId);
    }
    return Boolean(this.get(sessionId)?.webglAddon) !== hadWebgl;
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

    scheduleTerminalFrame(() => {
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
    clearTerminalHostVisibility(sessionId);
    this.pacer.drop(sessionId);
    this.grid.drop(sessionId);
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

  /** 可见性 = 渲染侧登记 + 宿主仍挂在文档上 + 窗口未最小化。 */
  private isSessionVisible(sessionId: string): boolean {
    const entry = this.get(sessionId);
    if (!entry || !entry.hostEl.isConnected) {
      return false;
    }
    return isTerminalSessionVisible(getTerminalHostVisibility(sessionId));
  }

  /**
   * 全量套用新字号（菜单增大/减小字号）：逐实例设值；可见且已布局时按新字/渲染器
   * 度量重新收敛网格并上报 PTY（字号改了但不上报会让 PTY 与网格长期差若干列），
   * 否则交由挂载侧 ResizeObserver / 窗口 resize 补 fit 收敛。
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
