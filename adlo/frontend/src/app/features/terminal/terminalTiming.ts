/**
 * 终端子系统的共享时钟与延迟。
 *
 * 此前延迟散落在各模块：resize 稳定延迟、PTY 容器就绪轮询间隔/上限、
 * 写入与网格提交各自的 rAF。这里集中声明时间常量与帧调度，模块只按语义取用；
 * resize 已改为按 rAF 连续合并提交（Ghostty 式），不再有静默冻结延迟。
 */

/** 等待 PTY 容器可见/完成布局的墙钟上限。 */
export const TERMINAL_READY_TIMEOUT_MS = 1000;

/** 就绪轮询间隔（rAF 被节流时的兜底）。 */
export const TERMINAL_READY_POLL_MS = 100;

/** 就绪轮询的帧数上限（与墙钟上限取先到者）。 */
export const TERMINAL_READY_MAX_FRAMES = 60;

/** 终端的帧调度入口（窗格拖拽、resize 网格提交、PTY 容器就绪轮询共用）。 */
export function scheduleTerminalFrame(callback: FrameRequestCallback): number {
  return window.requestAnimationFrame(callback);
}

export function cancelTerminalFrame(handle: number): void {
  window.cancelAnimationFrame(handle);
}
