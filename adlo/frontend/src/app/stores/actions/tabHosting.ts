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
  };
}
