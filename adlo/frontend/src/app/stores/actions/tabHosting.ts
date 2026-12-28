import type { StoreApi } from 'zustand';
import type { StoreState } from '../StoreState';
import { isPanelTab, pickActiveId } from '../slices/tabLocation';

export function createTabHostingActions(
  set: StoreApi<StoreState>['setState'],
  get: () => StoreState,
) {
  const clampPanelActiveTab = () => {
    const s = get();
    const nextBrowserActiveId = pickActiveId(
      s.browserTabs.filter(isPanelTab),
      s.browserActiveTabId,
    );
    if (nextBrowserActiveId !== s.browserActiveTabId) {
      set({ browserActiveTabId: nextBrowserActiveId });
    }
    const nextTerminalActiveId = pickActiveId(
      s.terminalTabs.filter(isPanelTab),
      s.terminalActiveTabId,
    );
    if (nextTerminalActiveId !== s.terminalActiveTabId) {
      set({ terminalActiveTabId: nextTerminalActiveId });
    }
  };

  return {
    clampPanelActiveTab,

    ensureCenterLauncher: () => {
      if (get().centerTabs.length === 0) {
        get().centerAddTab('launcher', null);
      }
    },

    centerBindTabToLauncher: (centerTabId: string, browserTabId: string) => {
      const target = get().centerTabs.find((tab) => tab.id === centerTabId);
      if (!target || target.kind !== 'launcher' || !get().browserTabsById[browserTabId]) {
        return false;
      }
      get().browserSetLocation(browserTabId, 'center');
      get().centerUpdateTab(centerTabId, { kind: 'browser', refId: browserTabId });
      get().centerSelectTab(centerTabId);
      clampPanelActiveTab();
      return true;
    },

    centerShowBrowserTab: (browserTabId: string) => {
      if (!get().browserTabsById[browserTabId]) {
        return;
      }
      get().browserSetLocation(browserTabId, 'center');
      get().centerAddTab('browser', browserTabId);
      clampPanelActiveTab();
    },

    centerShowTerminalTab: (terminalTabId: string) => {
      if (!get().terminalTabsById[terminalTabId]) {
        return;
      }
      get().terminalSetLocation(terminalTabId, 'center');
      get().centerAddTab('terminal', terminalTabId);
      clampPanelActiveTab();
    },

    centerReturnToPanel: (centerTabId: string) => {
      const tab = get().centerTabs.find((t) => t.id === centerTabId);
      if (!tab) {
        return;
      }
      if (tab.kind === 'browser' && tab.refId) {
        if (!get().browserTabsById[tab.refId]) {
          // 底层标签已不存在：跳过 setLocation+select，只摘除中心标签并重夹面板活动标签。
          get().centerRemoveTab(centerTabId);
          clampPanelActiveTab();
          return;
        }
        get().browserSetLocation(tab.refId, 'panel');
        get().browserSelectTab(tab.refId);
      } else if (tab.kind === 'terminal' && tab.refId) {
        if (!get().terminalTabsById[tab.refId]) {
          get().centerRemoveTab(centerTabId);
          clampPanelActiveTab();
          return;
        }
        get().terminalSetLocation(tab.refId, 'panel');
        get().terminalSelectTab(tab.refId);
      }
      get().centerRemoveTab(centerTabId);
    },

    centerReturnToEntry: (centerTabId: string) => {
      const tab = get().centerTabs.find((t) => t.id === centerTabId);
      if (!tab) {
        return { closedBrowserTabId: null };
      }
      if (tab.kind === 'launcher') {
        return { closedBrowserTabId: null };
      }
      if (tab.kind === 'terminal') {
        // 仅终端选择器（refId=null）可退回入口页；已创建的终端会话标签不在此列。
        if (tab.refId !== null) {
          return { closedBrowserTabId: null };
        }
        get().centerUpdateTab(centerTabId, { kind: 'launcher', refId: null });
        get().centerSelectTab(centerTabId);
        return { closedBrowserTabId: null };
      }

      // 浏览器中心标签：仅空白新建标签页可退回；已导航页面不处理。
      if (tab.refId) {
        const browserTabId = tab.refId;
        const browserTab = get().browserTabsById[browserTabId];
        if (browserTab) {
          const trimmedUrl = browserTab.url.trim();
          const isEmptyUrl = trimmedUrl === '' || trimmedUrl === 'about:blank';
          if (!isEmptyUrl) {
            return { closedBrowserTabId: null };
          }
        }
        // 先就地转回 launcher，再关闭浏览器标签：browserCloseTab 会触发标签剪枝，
        // 若此时中心标签仍引用已删浏览器标签，会被 pruneCenterTabs 删掉并另建 launcher。
        get().centerUpdateTab(centerTabId, { kind: 'launcher', refId: null });
        if (browserTab) {
          get().browserCloseTab(browserTabId);
        }
        get().centerSelectTab(centerTabId);
        return { closedBrowserTabId: browserTab ? browserTabId : null };
      }

      // 损坏态（browser 但 refId 为空）：没有可回收的浏览器标签，直接恢复成入口页。
      get().centerUpdateTab(centerTabId, { kind: 'launcher', refId: null });
      get().centerSelectTab(centerTabId);
      return { closedBrowserTabId: null };
    },
  };
}
