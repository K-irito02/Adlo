/**
 * 终端尺寸控制器：按显示帧合并测量并向终端内核提交最新网格（Ghostty 式连续 resize）。
 *
 * 与 Ghostty 的 `Surface.sizeCallback` + GTK `scheduleResize`（首次立即、同一布局周期
 * 内后续分配合并到每帧一次）对应：拖动期间每个 rAF 最多测量/提交一次最新尺寸，不设
 * 静默冻结窗口，网格随拖动连续重排；是否重新排布由终端内核决定（alt screen 不 reflow）。
 *
 * 控制器不依赖 React / DOM 全局，调度可注入，便于单测。
 */

export interface TerminalGridViewport {
  cols: number;
  rows: number;
}

import { cancelTerminalFrame, scheduleTerminalFrame } from './terminalTiming';

export interface TerminalResizeTarget {
  /** 当前是否允许测量/提交（文档可见、视口未坍缩、容器与宿主非零且已挂载）。 */
  canFit: () => boolean;
  /** 按容器当前尺寸测量列/行（不改变渲染器网格）。 */
  measure: () => TerminalGridViewport | null;
  /** 把最新网格提交给终端内核（上报 PTY 由挂载侧负责）。 */
  apply: (dims: TerminalGridViewport) => void;
}

export interface TerminalResizeTiming {
  requestFrame: (callback: FrameRequestCallback) => number;
  cancelFrame: (handle: number) => void;
}

export interface TerminalResizeControllerOptions {
  /** 测试注入调度；缺省使用 rAF。 */
  timing?: Partial<TerminalResizeTiming>;
  /** 网格尺寸实际变化并提交时回调（用于日志）。 */
  onMeasure?: (dims: TerminalGridViewport) => void;
}

const defaultTiming: TerminalResizeTiming = {
  requestFrame: (callback) => scheduleTerminalFrame(callback),
  cancelFrame: (handle) => cancelTerminalFrame(handle),
};

function sameViewport(a: TerminalGridViewport, b: TerminalGridViewport): boolean {
  return a.cols === b.cols && a.rows === b.rows;
}

export class TerminalResizeController {
  private readonly timing: TerminalResizeTiming;
  private frameHandle: number | null = null;
  private pending = false;
  /** 最近一次提交的网格尺寸（用于跳过与上次相同的尺寸）。 */
  private lastGrid: TerminalGridViewport | null = null;
  private disposed = false;

  constructor(
    private readonly target: TerminalResizeTarget,
    private readonly options: TerminalResizeControllerOptions = {},
  ) {
    this.timing = { ...defaultTiming, ...options.timing };
  }

  /** 请求一次尺寸更新（rAF 合并；同帧多次请求只提交最新尺寸一次）。 */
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
    if (this.frameHandle !== null) {
      this.timing.cancelFrame(this.frameHandle);
      this.frameHandle = null;
    }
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
    if (this.lastGrid !== null && sameViewport(this.lastGrid, dims)) {
      return;
    }
    this.lastGrid = { cols: dims.cols, rows: dims.rows };
    this.options.onMeasure?.(this.lastGrid);
    this.target.apply(this.lastGrid);
  };
}
