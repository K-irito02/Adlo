/**
 * 终端尺寸控制器：shell 限频实时重排；TUI 拖动期间冻结、停止后一次提交。
 *
 * 两种缓冲区策略不同：
 * - 普通 shell：按 `SHELL_COMMIT_INTERVAL_MS` 合并（默认 60ms）逐次 `terminal.resize()` 并
 *   同步上报 PTY。不冻结（内容持续跟随窗口重排），但把重排频率限制在 ~16Hz：
 *   逐帧重排会让长行换行点每帧变化，加上拖动时手部/指针的微小来回移动，画面表现为
 *   持续左右抖动；限频后重排次数显著减少，主线程也有余量稳定出帧。
 * - TUI（备用屏幕）：拖动期间不改网格、不通知 PTY（冻结），停止变化后一次提交。
 *   TUI 使用 WebGL 渲染器时逐帧 resize 会持续黑屏（resize 清空画布、重绘排到下一帧），
 *   且 TUI 收到 SIGWINCH 会清整屏重绘；冻结可同时避开这两个问题。
 *
 * 控制器不依赖 React / DOM 全局，时钟与调度可注入，便于单测。
 */

export interface TerminalGridViewport {
  cols: number;
  rows: number;
}

export interface TerminalResizeTarget {
  /** 当前是否允许测量/提交（窗口聚焦、文档可见、容器与宿主非零且已挂载）。 */
  canFit: () => boolean;
  /** 当前是否 TUI（xterm 备用屏幕缓冲区）。 */
  isTui: () => boolean;
  /** 按容器当前尺寸测量列/行（不改变 xterm 网格）。 */
  measure: () => TerminalGridViewport | null;
  /** 把 xterm 网格调整到给定尺寸。 */
  apply: (dims: TerminalGridViewport) => void;
  /** 把尺寸上报给 PTY。 */
  report: (cols: number, rows: number) => void;
  /** 尺寸停止变化后的全量重绘（可选）。 */
  refresh?: () => void;
}

export interface TerminalResizeTiming {
  now: () => number;
  requestFrame: (callback: FrameRequestCallback) => number;
  cancelFrame: (handle: number) => void;
  setTimer: (callback: () => void, delay: number) => ReturnType<typeof setTimeout>;
  clearTimer: (handle: ReturnType<typeof setTimeout>) => void;
}

export interface TerminalResizeControllerOptions {
  /** shell 两次提交之间的最小间隔（毫秒）。默认 60ms。 */
  shellCommitIntervalMs?: number;
  /** TUI 停止变化后多久提交最终尺寸并做一次全量重绘（毫秒）。默认 100ms。 */
  settleRefreshMs?: number;
  /** 测试注入时钟与调度；缺省使用 performance.now / rAF / setTimeout。 */
  timing?: Partial<TerminalResizeTiming>;
  /** 网格尺寸实际变化并提交时回调（用于日志）。 */
  onMeasure?: (dims: TerminalGridViewport) => void;
}

export const SHELL_RESIZE_COMMIT_INTERVAL_MS = 60;
export const TERMINAL_RESIZE_SETTLE_MS = 100;

const defaultTiming: TerminalResizeTiming = {
  now: () => performance.now(),
  requestFrame: (callback) => window.requestAnimationFrame(callback),
  cancelFrame: (handle) => window.cancelAnimationFrame(handle),
  setTimer: (callback, delay) => setTimeout(callback, delay),
  clearTimer: (handle) => clearTimeout(handle),
};

function sameViewport(a: TerminalGridViewport, b: TerminalGridViewport): boolean {
  return a.cols === b.cols && a.rows === b.rows;
}

export class TerminalResizeController {
  private readonly timing: TerminalResizeTiming;
  private readonly shellIntervalMs: number;
  private readonly settleMs: number;
  private frameHandle: number | null = null;
  private throttleTimer: ReturnType<typeof setTimeout> | null = null;
  private settleTimer: ReturnType<typeof setTimeout> | null = null;
  private pending = false;
  private lastApplyAt: number | null = null;
  /** 已套用到 xterm 网格的尺寸。 */
  private lastGrid: TerminalGridViewport | null = null;
  /** 最近一次上报给 PTY 的尺寸。 */
  private lastReported: TerminalGridViewport | null = null;
  /** TUI 冻结期间的目标尺寸：停止变化后同时改网格与 PTY。 */
  private deferred: TerminalGridViewport | null = null;
  private disposed = false;

  constructor(
    private readonly target: TerminalResizeTarget,
    private readonly options: TerminalResizeControllerOptions = {},
  ) {
    this.timing = { ...defaultTiming, ...options.timing };
    this.shellIntervalMs = Math.max(
      0,
      options.shellCommitIntervalMs ?? SHELL_RESIZE_COMMIT_INTERVAL_MS,
    );
    this.settleMs = Math.max(0, options.settleRefreshMs ?? TERMINAL_RESIZE_SETTLE_MS);
  }

  /** 请求一次尺寸更新（rAF 合并）。 */
  requestFit = (): void => {
    if (this.disposed) {
      return;
    }
    this.pending = true;
    if (this.frameHandle !== null) {
      return;
    }
    this.frameHandle = this.timing.requestFrame(() => {
      this.frameHandle = null;
      this.pump();
    });
  };

  /** 取消挂起的帧/定时器并失效（卸载或实例释放时调用）。 */
  dispose = (): void => {
    if (this.disposed) {
      return;
    }
    this.disposed = true;
    this.pending = false;
    this.deferred = null;
    if (this.frameHandle !== null) {
      this.timing.cancelFrame(this.frameHandle);
      this.frameHandle = null;
    }
    this.clearThrottleTimer();
    this.clearSettleTimer();
  };

  private pump = (): void => {
    if (this.disposed || !this.pending) {
      return;
    }
    if (!this.target.canFit()) {
      return;
    }
    const dims = this.target.measure();
    if (dims === null || dims.cols <= 0 || dims.rows <= 0) {
      return;
    }
    if (this.target.isTui()) {
      this.pending = false;
      // 目标未变化：只重置停止计时，避免拖动中的重复测量拖长冻结窗口。
      if (this.deferred !== null && sameViewport(this.deferred, dims)) {
        this.scheduleSettle();
        return;
      }
      // 与已提交网格一致且没有待提交目标：无需重排。
      if (this.deferred === null && this.lastGrid !== null && sameViewport(this.lastGrid, dims)) {
        return;
      }
      this.deferred = dims;
      this.scheduleSettle();
      return;
    }
    // 回到 shell：TUI 遗留的冻结目标与 settle 定时器必须失效，否则到点会用
    // 另一套渲染器测得的旧尺寸反向覆盖当前网格。
    this.clearSettleTimer();
    this.deferred = null;
    if (this.lastGrid !== null && sameViewport(this.lastGrid, dims)) {
      this.pending = false;
      return;
    }
    const elapsed =
      this.lastApplyAt === null
        ? Number.POSITIVE_INFINITY
        : Math.max(0, this.timing.now() - this.lastApplyAt);
    if (elapsed >= this.shellIntervalMs) {
      this.pending = false;
      this.commit(dims);
      return;
    }
    this.scheduleThrottle(this.shellIntervalMs - elapsed);
  };

  private scheduleThrottle = (delay: number): void => {
    if (this.throttleTimer !== null) {
      return;
    }
    this.throttleTimer = this.timing.setTimer(
      () => {
        this.throttleTimer = null;
        if (this.pending) {
          this.pump();
        }
      },
      Math.max(0, delay),
    );
  };

  /** TUI 拖动停止判定：每次尺寸请求都重置，安静满 `settleMs` 后才提交一次。 */
  private scheduleSettle = (): void => {
    this.clearSettleTimer();
    this.settleTimer = this.timing.setTimer(() => {
      this.settleTimer = null;
      if (this.disposed || this.deferred === null) {
        return;
      }
      // 提交时机不可用（失焦 / 面板隐藏 / 容器零尺寸）：保留目标尺寸，
      // 恢复可见后的 requestFit 会重新进入 settle，最终尺寸不会被丢弃。
      if (!this.target.canFit()) {
        this.pending = true;
        return;
      }
      // 缓冲区已切回 shell：目标来自另一套渲染器的字符度量，必须丢弃，
      // 由 shell 分支按当前渲染器重新测量提交。
      if (!this.target.isTui()) {
        this.deferred = null;
        return;
      }
      const deferred = this.deferred;
      this.deferred = null;
      this.commit(deferred);
      this.target.refresh?.();
    }, this.settleMs);
  };

  private clearThrottleTimer = (): void => {
    if (this.throttleTimer === null) {
      return;
    }
    this.timing.clearTimer(this.throttleTimer);
    this.throttleTimer = null;
  };

  private clearSettleTimer = (): void => {
    if (this.settleTimer === null) {
      return;
    }
    this.timing.clearTimer(this.settleTimer);
    this.settleTimer = null;
  };

  private commit = (dims: TerminalGridViewport): void => {
    this.lastGrid = dims;
    this.lastApplyAt = this.timing.now();
    this.options.onMeasure?.(dims);
    this.target.apply(dims);
    if (this.lastReported !== null && sameViewport(this.lastReported, dims)) {
      return;
    }
    this.lastReported = dims;
    this.target.report(dims.cols, dims.rows);
  };
}
