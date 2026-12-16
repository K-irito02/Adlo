/**
 * 终端 fit 的前置门控：
 * - 文档隐藏（窗口最小化 / WebView 不可见）时不 fit：最小化时容器被 CSS 最小
 *   尺寸托到约 200×120，直接 fit 会得到 23×6 的极小网格（实测），恢复后 xterm
 *   重排可能丢失历史；
 * - WebView2 最小化时实测 `document.hidden` 仍为 false（inner 144×19，
 *   但布局最小尺寸仍把容器托到 200×120），因此额外把「视口已坍缩到极小」视为
 *   不可 fit；当前阈值 320×240 低于应用最小窗口 640×480；
 * - 容器尺寸为 0（面板隐藏 / 未布局）时不 fit。
 *
 * 不依赖窗口 focus/blur：WebView2 是独立子窗口，DOM 的 window focus/blur 在拖拽
 * 标题栏、系统最大化、点击 devtools/输入法等场景会抖动甚至缺成对事件（失焦状态
 * 一旦卡住，ResizeObserver 触发的 fit 会被永久跳过，TUI 停在旧尺寸）。
 *
 * 恢复可见/回位后由 ResizeObserver、`visibilitychange` 与窗口 `resize` 监听重新
 * fit 到真实尺寸。
 */

/** 正常应用窗口最小 640×480；小于该值的视口视为系统最小化/无布局坍缩。 */
const COLLAPSED_VIEWPORT_MAX_WIDTH = 320;
const COLLAPSED_VIEWPORT_MAX_HEIGHT = 240;

function isViewportCollapsed(): boolean {
  return (
    window.innerWidth <= COLLAPSED_VIEWPORT_MAX_WIDTH ||
    window.innerHeight <= COLLAPSED_VIEWPORT_MAX_HEIGHT
  );
}

/** 当前容器是否适合 fit：文档可见、视口未坍缩、宽高均大于 0。 */
export function shouldFitTerminal(el: HTMLElement): boolean {
  return !document.hidden && !isViewportCollapsed() && el.clientWidth > 0 && el.clientHeight > 0;
}
