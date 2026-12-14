import type { Terminal } from '@xterm/xterm';
import type { WebglAddon } from '@xterm/addon-webgl';

/**
 * 网格提交的单一 owner。
 *
 * xterm 的 `write()` 是异步解析（WriteBuffer 按预算分片，回调在解析完成后触发），
 * 而 `resize()` 是同步的：直接 resize 会插进「上一帧已收但还没解析完」之间，把旧几何
 * 的字节写进新网格（重影 / 错行 / 右侧残片）。因此提交走一条队列：
 * 1. 先让写入节奏器同步落地自己的合批；
 * 2. 用一次空写入把「提交网格」排到 xterm 解析队列末尾；
 * 3. 解析回调里 resize + refresh，并立即上报 PTY（不做二次去抖）。
 *
 * 本 module 只拥有「待提交尺寸 / 已排队会话 / 回调动作」；实例查找、写入排空与
 * 观测日志由池通过 hooks 提供。此前的 pendingGrid / gridScheduled / commitGrid
 * 三个状态与两段逻辑分散在 700 行池里。
 */

export interface GridCommitEntry {
  terminal: Terminal;
  webglAddon?: WebglAddon;
  onGridApplied?: (cols: number, rows: number) => void;
}

export interface TerminalGridCommitterHooks {
  /** 该会话当前的池条目；已释放时返回 undefined。 */
  getEntry: (sessionId: string) => GridCommitEntry | undefined;
  /** 在排空解析队列之前，先同步落地该会话待写输出。 */
  flushWrites: (sessionId: string) => void;
  /** 观测：排队 / resize / 提交失败。 */
  onError: (sessionId: string, phase: 'schedule' | 'resize', error: unknown) => void;
  /** 观测：网格已应用（尺寸变化后）。 */
  onApplied: (sessionId: string, cols: number, rows: number, webgl: boolean, tui: boolean) => void;
  /** 帧调度（生产为 requestAnimationFrame）。 */
  scheduleFrame: (callback: () => void) => void;
}

export class TerminalGridCommitter {
  /** 待提交的网格尺寸（同一会话只保留最后一帧目标）。 */
  private pendingGrid = new Map<string, { cols: number; rows: number }>();
  /** 已排队「解析队列排空后提交网格」的会话。 */
  private gridScheduled = new Set<string>();

  constructor(private readonly hooks: TerminalGridCommitterHooks) {}

  /**
   * 网格尺寸变更的提交入口。
   * 同一会话只保留最后一帧目标：拖动期间的中间尺寸不需要逐个提交。
   */
  apply(sessionId: string, cols: number, rows: number): void {
    if (cols <= 0 || rows <= 0) {
      return;
    }
    const entry = this.hooks.getEntry(sessionId);
    if (!entry) {
      return;
    }
    this.pendingGrid.set(sessionId, { cols, rows });
    if (this.gridScheduled.has(sessionId)) {
      return;
    }
    this.gridScheduled.add(sessionId);
    // 先落地自己的合批，避免它们排到空写入之后才解析。
    this.hooks.flushWrites(sessionId);
    try {
      entry.terminal.write('', () => this.commit(sessionId));
    } catch (error) {
      this.hooks.onError(sessionId, 'schedule', error);
      this.commit(sessionId);
    }
  }

  /** 丢弃会话的待提交状态（release / rekey / 重建实例）。 */
  drop(sessionId: string): void {
    this.pendingGrid.delete(sessionId);
    this.gridScheduled.delete(sessionId);
  }

  private commit(sessionId: string): void {
    this.gridScheduled.delete(sessionId);
    const dims = this.pendingGrid.get(sessionId);
    this.pendingGrid.delete(sessionId);
    const entry = this.hooks.getEntry(sessionId);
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
        this.hooks.onError(sessionId, 'resize', error);
      }
      if (hideForWebgl && element) {
        this.hooks.scheduleFrame(() => {
          element.style.visibility = '';
        });
      }
      this.hooks.onApplied(
        sessionId,
        cols,
        rows,
        Boolean(entry.webglAddon),
        bufferTypeOf(entry.terminal) === 'alternate',
      );
      try {
        entry.terminal.refresh(0, Math.max(0, entry.terminal.rows - 1));
      } catch {
        // refresh 失败不阻塞尺寸传播（实例可能已在回调前被释放）
      }
    }
    // 每次网格提交都上报（尺寸未变也报）：首次 fit 需要把出生尺寸同步给 PTY；
    // 运行时 applySessionSize 按 PTY 实际尺寸去重。
    // 不做延迟去抖：拖拽期网格已由控制器冻结，延迟会留下「emulator 已变宽、
    // shell 仍是旧宽度」的窗口，紧接着的按键会按旧宽度回显（用户 2026-12-12 反馈）。
    entry.onGridApplied?.(entry.terminal.cols, entry.terminal.rows);
  }
}

/** 读取缓冲区类型（实例可能已被释放：异常时按 unknown 处理，仅用于日志）。 */
function bufferTypeOf(terminal: Terminal): string {
  try {
    return terminal.buffer.active.type;
  } catch {
    return 'unknown';
  }
}
