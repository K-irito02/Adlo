/**
 * 终端子系统的共享时钟与延迟。
 *
 * 此前四个延迟散落在各模块：resize 稳定 120ms、PTY 容器就绪轮询 100ms / 1000ms 上限、
 * 写入与网格提交各自的 rAF。这里集中声明时间常量与帧调度，模块只按语义取用；
 * 测试仍可注入自己的 timing（resize controller 保留 timing 参数）。
 */

/** 尺寸停止变化多久后提交一次网格。 */
export const TERMINAL_RESIZE_SETTLE_MS = 120;

/** 渲染器切换后补一次 fit（字符宽度度量不同）。 */
export const TERMINAL_RENDERER_REFIT_MS = 80;

/** 等待 PTY 容器可见/完成布局的墙钟上限。 */
export const TERMINAL_READY_TIMEOUT_MS = 1000;

/** 就绪轮询间隔（rAF 被节流时的兜底）。 */
export const TERMINAL_READY_POLL_MS = 100;

/** 就绪轮询的帧数上限（与墙钟上限取先到者）。 */
export const TERMINAL_READY_MAX_FRAMES = 60;

/** 终端的帧调度入口（写入合批、网格提交、WebGL 隐藏帧共用）。 */
export function scheduleTerminalFrame(callback: FrameRequestCallback): number {
  return window.requestAnimationFrame(callback);
}

export function cancelTerminalFrame(handle: number): void {
  window.cancelAnimationFrame(handle);
}
