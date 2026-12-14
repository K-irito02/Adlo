/**
 * 标签宿主归属（panel / center）的单一判定处。
 *
 * 归属是每个标签上的可变字段。这一个 module 同时拥有：
 * - 谓词：`isPanelTab` / `isCenterTab`（这个标签现在住在哪）；
 * - 隐藏判定：`shouldHostHideTab`（面板→中心移动时两处 lifecycle 各自跑隐藏/显示，
 *   谁后跑谁赢；按最新 store 快照判定，与 effect 跑序无关）；
 * - 迁移不变量：`pickActiveId`（活动标签钳制）、`ensureNonEmptyTabs`（中心永不为空）。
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
 * 宿主迁移的不变量助手（与谓词同源）。
 *
 * - `pickActiveId`：活动标签钳制——当前 id 不在候选里时取最后一个（无候选为 ''）。
 * - `ensureNonEmptyTabs`：中心标签永不为空——关闭最后一个后补一个 launcher。
 * 调用方（centerActions / centerTabsSlice）只传自己的候选与工厂，不再各写一条规则。
 */
export function pickActiveId(tabs: { id: string }[], currentId: string): string {
  return tabs.some((tab) => tab.id === currentId) ? currentId : (tabs[tabs.length - 1]?.id ?? '');
}

export function ensureNonEmptyTabs<T>(tabs: T[], createFallback: () => T): T[] {
  return tabs.length === 0 ? [createFallback()] : tabs;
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
