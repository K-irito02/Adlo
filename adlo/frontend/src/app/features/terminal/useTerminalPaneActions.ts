import { useCallback } from 'react';
import { useAppStore } from '@stores/slicedStore';
import { useShallow } from 'zustand/react/shallow';
import type { TerminalTabState } from '@stores/slices/terminalSliceTypes';
import { terminalPtyRuntime } from './terminalPtyRuntime';
import { paneLabelPatch } from './terminalPaneActions';

interface TerminalPaneActions {
  handleClosePane: (paneId: string) => void;
  handleSelectPane: (paneId: string) => void;
  handleSwapPanes: (a: string, b: string) => void;
  handlePaneLabelChange: (paneId: string, label: string) => void;
}

interface Params {
  activeTab: TerminalTabState | undefined;
  /** 来自 `useTerminalTabActions` 的窗格关闭入口（已含关最后一个时关标签）。 */
  closePane: (tabId: string, paneId: string) => void;
}

/**
 * 单个终端标签的窗格动作（右面板与中心共用）。
 *
 * 两侧各自视图 Hook 基于本 Hook 再叠加布局相关动作（四向分屏先切布局树再建窗格、
 * 交换位置同时换布局树叶子与窗格顺序），避免任一侧漏接线。
 */
export function useTerminalPaneActions({ activeTab, closePane }: Params): TerminalPaneActions {
  const { terminalSwapPanes, terminalUpdatePane } = useAppStore(
    useShallow((state) => ({
      terminalSwapPanes: state.terminalSwapPanes,
      terminalUpdatePane: state.terminalUpdatePane,
    })),
  );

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
    handleClosePane,
    handleSelectPane,
    handleSwapPanes,
    handlePaneLabelChange,
  };
}
