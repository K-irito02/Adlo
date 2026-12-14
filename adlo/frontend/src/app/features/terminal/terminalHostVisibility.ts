/**
 * 终端宿主可见性（显式输入）。
 *
 * 渲染侧最清楚自己是否在屏幕上：右面板按 `activeRightTool` / `collapsed` 传
 * `hostVisible`，窗格挂载时登记。写入节奏器只消费这个结论，不再 `closest('[hidden]')`
 * 猜宿主结构。未登记的会话按可见处理（测试 / 尚未挂载），窗口最小化由
 * `document.hidden` 在策略层叠加。
 */

const hostVisibility = new Map<string, boolean>();

export function setTerminalHostVisibility(sessionId: string, visible: boolean): void {
  hostVisibility.set(sessionId, visible);
}

export function getTerminalHostVisibility(sessionId: string): boolean {
  return hostVisibility.get(sessionId) ?? true;
}

export function clearTerminalHostVisibility(sessionId: string): void {
  hostVisibility.delete(sessionId);
}
