import { useCallback, useMemo } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { useShallow } from 'zustand/react/shallow';
import { isPanelTab } from '@stores/slices/tabLocation';
import { panelTabSelectors } from '@stores/selectors';
import { removeSiteMetaIfUnreferenced } from './siteMetaCleanup';
import { isUrlBookmarked } from '@utils/browserDisplayUtils';

export type BrowserNavigatorMode = 'open' | 'tree' | 'list' | 'search';

export function useBrowserTabs() {
  const { browserActiveTabId, browserBookmarks, browserCloseTab, browserCloseAllTabs } =
    useAppStore(
      useShallow((state) => ({
        browserActiveTabId: state.browserActiveTabId,
        browserBookmarks: state.browserBookmarks,
        browserCloseTab: state.browserCloseTab,
        browserCloseAllTabs: state.browserCloseAllTabs,
      })),
    );

  // 面板只拥有 location !== 'center' 的标签：转入中心的标签不得在面板列表/树/计数中
  // 重复显示，也不得由面板再次挂载同一 session（排他归属，spec 目标 #5）。
  const panelBrowserTabs = panelTabSelectors.usePanelBrowserTabs();

  const activeTab = useMemo(
    () => panelBrowserTabs.find((tab) => tab.id === browserActiveTabId) ?? panelBrowserTabs[0],
    [browserActiveTabId, panelBrowserTabs],
  );

  const hasActiveTab = activeTab !== null;
  // 收藏状态只由 URL 决定：导入/仅保存的书签标题是快照，与页面标题不同。
  const isBookmarked = isUrlBookmarked(browserBookmarks, activeTab?.url);

  const handleCloseTab = useCallback(
    (tabId: string) => {
      const state = useAppStore.getState();
      const tab = state.browserTabs.find((t) => t.id === tabId);
      browserCloseTab(tabId);
      if (tab?.url) {
        removeSiteMetaIfUnreferenced(tab.url);
      }
    },
    [browserCloseTab],
  );

  const handleCloseAllTabs = useCallback(
    (workspaceId?: string) => {
      const state = useAppStore.getState();
      const closingTabs = (
        workspaceId
          ? state.browserTabs.filter((t) => t.workspaceId === workspaceId)
          : state.browserTabs
      ).filter(isPanelTab);
      const closingUrls = closingTabs.map((t) => t.url).filter((u): u is string => !!u);
      browserCloseAllTabs(workspaceId);
      for (const url of closingUrls) {
        removeSiteMetaIfUnreferenced(url);
      }
    },
    [browserCloseAllTabs],
  );

  return {
    browserTabs: panelBrowserTabs,
    activeTab,
    hasActiveTab,
    isBookmarked,
    handleCloseTab,
    handleCloseAllTabs,
  };
}
