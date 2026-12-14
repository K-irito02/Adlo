/**
 * 终端输出节奏策略（可见性与解析预算）。
 *
 * 为什么独立：解析预算此前直接写在 xterm 池里，可见性靠 `closest('[hidden]')`
 * 猜宿主结构；右面板折叠（grid 轨道归零 + aria-hidden）不命中 `[hidden]`，
 * 折叠期间仍按可见预算解析——池的注释里记着这个洞。把「什么算可见」和
 * 「可见/不可见各给多少预算」放到一个模块，池只消费结论，测试可以直接
 * 打策略而不必构造整个 xterm 池。
 */

export const PARSE_BUDGET_VISIBLE = 256 * 1024;
export const PARSE_BUDGET_HIDDEN = 8 * 1024;
export const HIDDEN_BACKLOG_FALLBACK = 2 * 1024 * 1024;
export const MAX_PENDING_WRITE_BYTES = 4 * 1024 * 1024;
export const MAX_PENDING_OUTPUT_BYTES = 256 * 1024;

/**
 * 会话是否在用户眼前。
 *
 * 覆盖三种「看不见」：
 * - 已从文档卸载；
 * - 工具页切换（RightPanel 用 `hidden` 属性）；
 * - 右面板折叠（`aria-hidden="true"`，grid 轨道归零）。
 *
 * 仍属尽力而为的判定：不读尺寸（`clientWidth`/`getBoundingClientRect` 会强制布局，
 * 放在每帧路径上代价高于省下的解析）。显式 `data-terminal-hidden="true"` 留给
 * 以后需要精确隐藏而不改 DOM 语义的场景。
 */
export function isTerminalHostVisible(hostEl: HTMLElement): boolean {
  if (!hostEl.isConnected) {
    return false;
  }
  if (hostEl.closest('[hidden]') !== null) {
    return false;
  }
  if (hostEl.closest('[aria-hidden="true"]') !== null) {
    return false;
  }
  return hostEl.closest('[data-terminal-hidden="true"]') === null;
}

/** 不可见会话允许积压到该上限；超过就回落到可见预算（正确性优先）。 */
export function parseBudgetFor(hidden: boolean, backlogBytes: number): number {
  return hidden && backlogBytes < HIDDEN_BACKLOG_FALLBACK
    ? PARSE_BUDGET_HIDDEN
    : PARSE_BUDGET_VISIBLE;
}
