/**
 * 终端输出节奏策略（可见性与解析预算）。
 *
 * 为什么独立：解析预算此前直接写在 xterm 池里；「什么算可见」由渲染侧作为
 * 显式输入传入（`terminalHostVisibility`），这里只叠加窗口级条件。池与节奏器
 * 都消费结论，不再各自 `closest('[hidden]')` 猜宿主结构。
 */

export const PARSE_BUDGET_VISIBLE = 256 * 1024;
export const PARSE_BUDGET_HIDDEN = 8 * 1024;
export const HIDDEN_BACKLOG_FALLBACK = 2 * 1024 * 1024;
export const MAX_WRITE_QUEUE_BYTES = 4 * 1024 * 1024;
export const MAX_PREMOUNT_OUTPUT_BYTES = 256 * 1024;

/**
 * 会话是否在用户眼前：渲染侧报的宿主可见性 + 窗口级最小化。
 *
 * 宿主可见性来自 `terminalHostVisibility`（右面板工具切换 / 折叠、窗格挂载），
 * 不再读尺寸或祖先属性：每帧路径上不做强制布局。
 */
export function isTerminalSessionVisible(hostVisible: boolean): boolean {
  return hostVisible && !document.hidden;
}

/** 不可见会话允许积压到该上限；超过就回落到可见预算（正确性优先）。 */
export function parseBudgetFor(hidden: boolean, backlogBytes: number): number {
  return hidden && backlogBytes < HIDDEN_BACKLOG_FALLBACK
    ? PARSE_BUDGET_HIDDEN
    : PARSE_BUDGET_VISIBLE;
}
