import { useCallback } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { useShallow } from 'zustand/react/shallow';
import type { TerminalTabState } from '@stores/slices/terminalSliceTypes';
import type { TerminalProfile } from '@stores/types';
import { terminalPtyRuntime } from './terminalPtyRuntime';
import { paneLabelPatch, reorderPaneIds } from './terminalPaneActions';

export interface TerminalPaneActions {
  handleAddPane: () => void;
  handleClosePane: (paneId: string) => void;
  handleSelectPane: (paneId: string) => void;
  handleReorderPanes: (fromIndex: number, toIndex: number) => void;
  handleSwapPanes: (a: string, b: string) => void;
  handlePaneLabelChange: (paneId: string, label: string) => void;
}

interface Params {
  activeTab: TerminalTabState | undefined;
  /** 来自 `useTerminalTabActions` 的窗格创建入口。 */
  handleCreatePane: (tabId: string, profile?: TerminalProfile) => Promise<void>;
  /** 来自 `useTerminalTabActions` 的窗格关闭入口（已含关最后一个时关标签）。 */
  closePane: (tabId: string, paneId: string) => void;
}

/**
 * 单个终端标签的窗格动作（右面板与中心共用）。
 *
 * 两边此前各写一份 `handleAddPane` / `handleClosePane` / `handleSelectPane` /
 * `handleReorderPanes` / `handleSwapPanes` / `handlePaneLabelChange`，差别只有
 * 变量名是 `tab` 还是 `activeTab`；修一侧忘另一侧就会出现「面板能拖、中心拖不动」。
 * 现在两个视图只渲染，动作从这里来。
 */
export function useTerminalPaneActions({
  activeTab,
  handleCreatePane,
  closePane,
}: Params): TerminalPaneActions {
  const { terminalReorderPanes, terminalSwapPanes, terminalUpdatePane } = useAppStore(
    useShallow((state) => ({
      terminalReorderPanes: state.terminalReorderPanes,
      terminalSwapPanes: state.terminalSwapPanes,
      terminalUpdatePane: state.terminalUpdatePane,
    })),
  );

  const handleAddPane = useCallback(() => {
    if (activeTab) {
      void handleCreatePane(activeTab.id);
    }
  }, [activeTab, handleCreatePane]);

  const handleClosePane = useCallback(
    (paneId: string) => {
      if (activeTab) {
        closePane(activeTab.id, paneId);
      }
    },
    [activeTab, closePane],
  );

  const handleSelectPane = useCallback(
    (paneId: string) => {
      if (activeTab) {
        // 交给运行时处理：切换活动窗格，并在该窗格无存活会话时重建 shell。
        terminalPtyRuntime.handleSelectPane(activeTab.id, paneId);
      }
    },
    [activeTab],
  );

  const handleReorderPanes = useCallback(
    (fromIndex: number, toIndex: number) => {
      if (!activeTab) {
        return;
      }
      const next = reorderPaneIds(
        activeTab.panes.map((pane) => pane.id),
        fromIndex,
        toIndex,
      );
      if (next) {
        terminalReorderPanes(activeTab.id, next);
      }
    },
    [activeTab, terminalReorderPanes],
  );

  const handleSwapPanes = useCallback(
    (a: string, b: string) => {
      if (activeTab) {
        terminalSwapPanes(activeTab.id, a, b);
      }
    },
    [activeTab, terminalSwapPanes],
  );

  const handlePaneLabelChange = useCallback(
    (paneId: string, label: string) => {
      if (activeTab) {
        terminalUpdatePane(activeTab.id, paneId, paneLabelPatch(label));
      }
    },
    [activeTab, terminalUpdatePane],
  );

  return {
    handleAddPane,
    handleClosePane,
    handleSelectPane,
    handleReorderPanes,
    handleSwapPanes,
    handlePaneLabelChange,
  };
}
