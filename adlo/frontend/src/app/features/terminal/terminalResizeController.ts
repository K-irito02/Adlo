/**
 * 终端尺寸控制器：拖拽期间冻结网格，尺寸稳定后一次提交。
 *
 * shell 与 TUI 采用同一策略（`TERMINAL_RESIZE_SETTLE_MS` 静默后提交一次）：
 * - shell：逐帧/逐 60ms 重排会让长行换行点在折行点之间反复变化，拖动时表现为
 *   命令提示符持续左右抖动（用户 2026-12-12 反馈，限频 60ms 仍可感知）。冻结后
 *   拖拽过程中内容不重排，松手（或停顿）后按最终尺寸重排一次。
 * - TUI：WebGL 渲染器逐帧 resize 会持续黑屏（resize 清空画布、重绘排到下一帧），
 *   且 TUI 收到 SIGWINCH 会清整屏重绘；冻结同时避开这两个问题。
 *
 * 控制器不依赖 React / DOM 全局，调度可注入，便于单测。
 */

export interface TerminalGridViewport {
  cols: number;
  rows: number;
}

import {
  cancelTerminalFrame,
  scheduleTerminalFrame,
  TERMINAL_RESIZE_SETTLE_MS as SETTLE_MS,
} from './terminalTiming';

export interface TerminalResizeTarget {
  /** 当前是否允许测量/提交（文档可见、视口未坍缩、容器与宿主非零且已挂载）。 */
  canFit: () => boolean;
  /** 当前是否 TUI（xterm 备用屏幕缓冲区）。 */
  isTui: () => boolean;
  /** 按容器当前尺寸测量列/行（不改变 xterm 网格）。 */
  measure: () => TerminalGridViewport | null;
  /**
   * 把 xterm 网格调整到给定尺寸。
   *
   * 尺寸上报 PTY 不在这里做：网格变更统一由 `terminalXtermPool.applyGrid` 排队提交，
   * 池在网格**真的生效之后**回调挂载侧上报（先上报后改网格会让应用在旧网格上重绘）。
   */
  apply: (dims: TerminalGridViewport) => void;
}

export interface TerminalResizeTiming {
  requestFrame: (callback: FrameRequestCallback) => number;
  cancelFrame: (handle: number) => void;
  setTimer: (callback: () => void, delay: number) => ReturnType<typeof setTimeout>;
  clearTimer: (handle: ReturnType<typeof setTimeout>) => void;
}

export interface TerminalResizeControllerOptions {
  /** 测试注入调度；缺省使用 rAF / setTimeout。 */
  timing?: Partial<TerminalResizeTiming>;
  /** 网格尺寸实际变化并提交时回调（用于日志）。 */
  onMeasure?: (dims: TerminalGridViewport) => void;
}

/** 尺寸停止变化多久后提交一次网格。 */
export { TERMINAL_RESIZE_SETTLE_MS } from './terminalTiming';

const defaultTiming: TerminalResizeTiming = {
  requestFrame: (callback) => scheduleTerminalFrame(callback),
  cancelFrame: (handle) => cancelTerminalFrame(handle),
  setTimer: (callback, delay) => setTimeout(callback, delay),
  clearTimer: (handle) => clearTimeout(handle),
};

function sameViewport(a: TerminalGridViewport, b: TerminalGridViewport): boolean {
  return a.cols === b.cols && a.rows === b.rows;
}

export class TerminalResizeController {
  private readonly timing: TerminalResizeTiming;
  private readonly settleMs: number;
  private frameHandle: number | null = null;
  private settleTimer: ReturnType<typeof setTimeout> | null = null;
  private pending = false;
  /** 最近一次提交请求的网格尺寸（提交是排队的，可能尚未在 xterm 生效；仅用于去重）。 */
  private lastGrid: TerminalGridViewport | null = null;
  /** 冻结期间的目标尺寸：停止变化后提交网格（PTY 上报由池的回调负责）。 */
  private deferred: TerminalGridViewport | null = null;
  /** 冻结目标的缓冲区类型：settle 时若已切换（渲染器度量不同）则丢弃重测。 */
  private deferredIsTui: boolean | null = null;
  private disposed = false;

  constructor(
    private readonly target: TerminalResizeTarget,
    private readonly options: TerminalResizeControllerOptions = {},
  ) {
    this.timing = { ...defaultTiming, ...options.timing };
    this.settleMs = SETTLE_MS;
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
    this.deferredIsTui = null;
    if (this.frameHandle !== null) {
      this.timing.cancelFrame(this.frameHandle);
      this.frameHandle = null;
    }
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
    this.deferredIsTui = this.target.isTui();
    this.scheduleSettle();
  };

  /** 拖动停止判定：每次尺寸请求都重置，安静满 `settleMs` 后才提交一次。 */
  private scheduleSettle = (): void => {
    this.clearSettleTimer();
    this.settleTimer = this.timing.setTimer(() => {
      this.settleTimer = null;
      if (this.disposed || this.deferred === null) {
        return;
      }
      // 提交时机不可用（文档隐藏 / 视口坍缩 / 容器零尺寸）：保留目标尺寸，
      // 恢复可见后的 requestFit 会重新进入 settle，最终尺寸不会被丢弃。
      if (!this.target.canFit()) {
        this.pending = true;
        return;
      }
      // 缓冲区类型变了（shell↔TUI）：冻结目标来自另一套渲染器的字符度量，
      // 丢弃并重新测量，避免用旧渲染器的读数覆盖当前网格。
      if (this.target.isTui() !== this.deferredIsTui) {
        this.deferred = null;
        this.deferredIsTui = null;
        this.pending = true;
        return;
      }
      const deferred = this.deferred;
      this.deferred = null;
      this.deferredIsTui = null;
      this.commit(deferred);
    }, this.settleMs);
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
    this.options.onMeasure?.(dims);
    // 网格提交（含 PTY 上报与 TUI 重绘）由 target.apply 内部排队完成：
    // xterm 的输出解析是异步的，这里不能假定 resize 已同步生效。
    this.target.apply(dims);
  };
}
