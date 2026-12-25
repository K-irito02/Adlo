import { useCallback, useMemo } from 'react';
import type { Dispatch, RefObject, SetStateAction } from 'react';
import type { TerminalPane, TerminalTabState } from '@stores/slices/terminalSlice';
import { createUiId } from '@stores/storageHelpers';
import { useAppStore } from '@stores/slicedStore';
import { useTCopy } from '@i18n/useTCopy';
import type { TerminalSplitDirection } from '@shared/terminalSplit';
import { useTerminalPaneController } from '@features/terminal/useTerminalPaneController';
import { useTerminalPaneLayout, type FreeDragEdge } from '@features/terminal/useTerminalPaneLayout';
import type {
  PaneLayoutMode,
  TerminalPaneLayout,
  TreeDividerSegment,
} from '@features/terminal/terminalPaneLayout';
import type { TerminalMenuItem } from '@features/terminal/useTerminalPanel';

interface UseTerminalViewReturn {
  terminalMenuOpen: boolean;
  setTerminalMenuOpen: Dispatch<SetStateAction<boolean>>;
  terminalMenuRef: RefObject<HTMLDivElement | null>;
  terminalMenuItems: TerminalMenuItem[];
  activePane?: TerminalPane;
  /** 四向新建：先按方向切分布局树并预分配 paneId（自由模式同步切 freeRects），再建窗格与 PTY。 */
  handleAddPane: (direction: TerminalSplitDirection) => void;
  handleClosePane: (paneId: string) => void;
  handleSelectPane: (paneId: string) => void;
  /** 自定义布局卡片：交换两个窗格（交换布局树中的位置与窗格顺序）。 */
  handleSwapPanes: (a: string, b: string) => void;
  /** 自定义布局卡片：写入窗格标注（限 1 码点，复用 `terminalUpdatePane`）。 */
  handlePaneLabelChange: (paneId: string, label: string) => void;
  handleTerminalResize: (
    paneId: string,
    cols: number,
    rows: number,
    cellWidth?: number,
    cellHeight?: number,
  ) => void;
  layout: TerminalPaneLayout;
  setMode: (mode: PaneLayoutMode) => void;
  resetAuto: () => void;
  handleDividerPointerDown: (segment: TreeDividerSegment, e: React.PointerEvent) => void;
  handleFreeDragPointerDown: (paneId: string, edge: FreeDragEdge, e: React.PointerEvent) => void;
}

/**
 * 中心终端视图的叶子 Hook（与右面板共用 `useTerminalPaneController` 的窗格集合与动作）。
 *
 * 职责：布局 Hook 的接线 + 四向分屏（先由布局 Hook 按方向切分 tree 并预分配 paneId，
 * 自由模式同步切 freeRects，再经 PTY 生命周期创建窗格与 shell）+
 * 交换位置（store 顺序与布局 tree/freeRects 同步交换）。
 */
export function useTerminalView(
  tab: TerminalTabState | undefined,
  containerRef: RefObject<HTMLDivElement | null>,
): UseTerminalViewReturn {
  const { t } = useTCopy();
  const showToast = useAppStore((s) => s.showToast);
  const { activePane, tabActions, paneActions, shell } = useTerminalPaneController(tab);
  const panes = useMemo(() => tab?.panes ?? [], [tab]);
  const paneIds = useMemo(() => panes.map((pane) => pane.id), [panes]);

  const {
    layout,
    setMode,
    resetAuto,
    handleDividerPointerDown,
    handleFreeDragPointerDown,
    splitPane,
    swapPaneRects,
  } = useTerminalPaneLayout({
    containerRef,
    activeTabId: tab?.id,
    paneIds,
  });

  const { handleTerminalResize, handleCreatePane } = tabActions;
  const {
    handleClosePane,
    handleSelectPane,
    handleSwapPanes: swapPaneOrder,
    handlePaneLabelChange,
  } = paneActions;
  const { terminalMenuOpen, setTerminalMenuOpen, terminalMenuRef, terminalMenuItems } = shell;

  const handleAddPane = useCallback(
    (direction: TerminalSplitDirection) => {
      if (!tab || !activePane) {
        return;
      }
      const newPaneId = createUiId('pane');
      if (!splitPane(activePane.id, direction, newPaneId)) {
        showToast(t.terminalSplitTooSmall, 'warning');
        return;
      }
      void handleCreatePane(tab.id, undefined, newPaneId);
    },
    [activePane, handleCreatePane, showToast, splitPane, t, tab],
  );

  const handleSwapPanes = useCallback(
    (a: string, b: string) => {
      if (!tab) {
        return;
      }
      swapPaneOrder(a, b);
      swapPaneRects(a, b);
    },
    [swapPaneOrder, swapPaneRects, tab],
  );

  return {
    terminalMenuOpen,
    setTerminalMenuOpen,
    terminalMenuRef,
    terminalMenuItems,
    activePane,
    handleAddPane,
    handleClosePane,
    handleSelectPane,
    handleSwapPanes,
    handlePaneLabelChange,
    handleTerminalResize,
    layout,
    setMode,
    resetAuto,
    handleDividerPointerDown,
    handleFreeDragPointerDown,
  };
}
