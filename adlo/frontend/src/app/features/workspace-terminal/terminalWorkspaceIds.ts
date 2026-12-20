/** 终端面板「默认终端目录」的合成工作区 id（标签自身的 workspaceId 用 '' 表示）。 */
export const TERMINAL_INDEPENDENT_WORKSPACE_ID = '__independent__';

/** DOM 顶层文件夹 id → 终端标签 workspaceId（独立目录映射为空串）。 */
export function toTerminalTabWorkspaceId(domWorkspaceId: string): string {
  return domWorkspaceId === TERMINAL_INDEPENDENT_WORKSPACE_ID ? '' : domWorkspaceId;
}
