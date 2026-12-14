import { useMemo } from 'react';
import type { TerminalPane, TerminalTabState } from '@stores/slices/terminalSlice';
import { activePaneOf } from '@stores/slices/terminalSliceTypes';
import { useTerminalTabActions } from './useTerminalTabActions';
import { useTerminalPaneActions } from './useTerminalPaneActions';
import { useTerminalShellManagement } from './useTerminalShellManagement';

/**
 * 面板与中心共用的终端「窗格 + 动作」控制器。
 *
 * 右侧面板（`useTerminalPanel`）与中心视图（`useTerminalView`）此前各自逐个调用
 * `useTerminalTabActions` → `useTerminalPaneActions` → `useTerminalShellManagement` 并
 * 转出同一批字段；新增一个动作要同时改两处。这里只做一次组合，两个视图按需取字段，
 * 面板继续叠加自己专有的拖拽、视口与导航逻辑。
 */
export function useTerminalPaneController(activeTab: TerminalTabState | undefined) {
  const panes = useMemo(() => activeTab?.panes ?? [], [activeTab]);
  const activePane = useMemo(() => (activeTab ? activePaneOf(activeTab) : undefined), [activeTab]);

  const tabActions = useTerminalTabActions({ activeTab });
  const paneActions = useTerminalPaneActions({
    activeTab,
    handleCreatePane: tabActions.handleCreatePane,
    closePane: tabActions.handleClosePane,
  });
  const shell = useTerminalShellManagement({
    handleCloseTab: tabActions.handleCloseTab,
    handleDoubleClick: tabActions.handleDoubleClick,
  });

  return {
    panes: panes as TerminalPane[],
    activePane,
    tabActions,
    paneActions,
    shell,
  };
}
