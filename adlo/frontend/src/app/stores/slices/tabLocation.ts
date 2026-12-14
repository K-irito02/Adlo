/**
 * 标签宿主归属（panel / center）的单一判定处。
 *
 * 归属是每个标签上的可变字段，消费者只需要回答两个问题：
 * - `isPanelTab` / `isCenterTab`：这个标签现在住在哪；
 * - `shouldHostHideTab`：某个宿主要隐藏自己管理的 WebView 前，这个标签是否仍归它
 *   （面板→中心移动时两处 lifecycle 各自跑隐藏/显示，谁后跑谁赢；按最新 store 快照判定，
 *   与 effect 跑序无关）。
 *
 * 不在各模块里写 `location !== 'center'` 的另一份版本——第三份谓词曾让中心标签
 * 被面板隐藏盖掉，留下空白视图。
 */
export type TabLocation = 'panel' | 'center';
export type TabHostId = TabLocation;

/** 标签是否位于右侧面板（缺省即面板）。中心标签为 `'center'`。 */
export function isPanelTab(tab: { location?: TabLocation }): boolean {
  return tab.location !== 'center';
}

/** 标签是否位于中心。 */
export function isCenterTab(tab: { location?: TabLocation }): boolean {
  return tab.location === 'center';
}

/**
 * 宿主要隐藏某个 WebView 前，标签是否仍归该宿主。
 *
 * @param hostId 发起隐藏的宿主
 * @param tab store 中该标签的最新快照；`undefined`（已删除）返回 true —
 *   残留表面仍需隐藏，不能因查不到归属而留下。
 */
export function shouldHostHideTab(
  hostId: TabHostId,
  tab: { location?: TabLocation } | undefined,
): boolean {
  if (!tab) {
    return true;
  }
  return hostId === 'center' ? isCenterTab(tab) : isPanelTab(tab);
}
