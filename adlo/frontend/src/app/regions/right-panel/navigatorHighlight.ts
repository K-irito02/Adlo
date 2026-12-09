/**
 * 导航树「工作区标题高亮」的解析入口（文件面板 / 变更面板共用）。
 *
 * 三态约定（来源见 `stores/slices/editorSlice.ts` 的两个导航选中工作区字段）：
 * - `undefined`：用户点击树内空白处显式清除选中；该值是会话态，不落盘。
 * - `null`：登记表水合值——键从未写过，或上次显式清除后落盘为 `null`（重启后同值）；
 *   按设计允许回退到后端当前激活工作区。
 * - `string`：用户显式选中的工作区；陈旧 id 已由面板上游按可见列表派生回退。
 *
 * 显式清除时不再回退高亮：否则点空白后高亮会立刻落回后端当前激活工作区，
 * 看起来像是「点空白反而选中了某个工作区」。功能目标（新建文件、检索绑定、
 * 变更预览等）仍使用面板既有的 `activeWorkspaceId`，本函数只决定是否画高亮。
 */
export function resolveNavigatorHighlightWorkspaceId(
  navigatorActiveWorkspaceId: string | null | undefined,
  activeWorkspaceId: string | undefined,
): string | undefined {
  return navigatorActiveWorkspaceId === undefined ? undefined : activeWorkspaceId;
}
