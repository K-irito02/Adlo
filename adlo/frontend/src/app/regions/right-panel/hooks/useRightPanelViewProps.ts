import { useCallback, useMemo, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { DIFF_LAYOUT_STORAGE_KEY } from '@utils/constants';

import { countVisibleChanges } from '../types';
import { useAppStore } from '@stores/slicedStore';
import { panelTabSelectors } from '@stores/selectors';

function readDiffSideBySidePreference(): boolean {
  try {
    return window.localStorage.getItem(DIFF_LAYOUT_STORAGE_KEY) === '1';
  } catch {
    return false;
  }
}

export function useRightPanelViewProps() {
  const { activeRightTool, setActiveRightTool } = useAppStore(
    useShallow((state) => ({
      activeRightTool: state.activeRightTool,
      setActiveRightTool: state.setActiveRightTool,
    })),
  );
  const dirtyEditorPaths = useAppStore(useShallow((s) => s.dirtyEditorPaths));
  const gitSnapshot = useAppStore(useShallow((s) => s.gitSnapshot));
  // 徽章与变更面板同源：可见工作区 × gitSnapshots（事项 10）。
  const recentWorkspaces = useAppStore(useShallow((s) => s.recentWorkspaces));
  const gitSnapshots = useAppStore(useShallow((s) => s.gitSnapshots));
  const appInfoForBadges = useAppStore(useShallow((s) => s.appInfo));

  const [diffSideBySide, setDiffSideBySide] = useState(readDiffSideBySidePreference);

  const persistDiffLayout = useCallback((sideBySide: boolean) => {
    setDiffSideBySide(sideBySide);
    try {
      window.localStorage.setItem(DIFF_LAYOUT_STORAGE_KEY, sideBySide ? '1' : '0');
    } catch {
      /* ignore */
    }
  }, []);

  // 徽章只统计右侧面板归属的标签：中心（location === 'center'）的标签由中心标签本体拥有，
  // 面板列表/树/计数均不重复计入（与 useBrowserTabs / useTerminalPanel 同一口径）。
  const panelBrowserTabCount = panelTabSelectors.usePanelBrowserTabCount();
  const panelTerminalTabCount = panelTabSelectors.usePanelTerminalTabCount();
  // 待处置插件数：未完成授权确认的插件（导入即 consented，故通常为 0）；
  // 运行态 error 待票 06 落地后并入此口径。
  const pluginsNeedingAction = useAppStore((s) => s.plugins.filter((p) => !p.consented).length);

  const badges = useMemo(
    () => ({
      files: dirtyEditorPaths.length,
      changes: countVisibleChanges(
        recentWorkspaces,
        gitSnapshots,
        gitSnapshot ?? appInfoForBadges?.currentWorkspace?.gitSnapshot,
      ),
      browser: panelBrowserTabCount,
      terminal: panelTerminalTabCount,
      plugins: pluginsNeedingAction,
      settings: 0,
    }),
    [
      dirtyEditorPaths.length,
      recentWorkspaces,
      gitSnapshots,
      gitSnapshot,
      appInfoForBadges?.currentWorkspace?.gitSnapshot,
      panelBrowserTabCount,
      panelTerminalTabCount,
      pluginsNeedingAction,
    ],
  );

  return {
    activeRightTool,
    setActiveRightTool,
    badges,
    diffSideBySide,
    onSetDiffLayout: persistDiffLayout,
  };
}
