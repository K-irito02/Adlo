import { useMemo } from 'react';
import type { Dispatch, RefObject, SetStateAction } from 'react';
import type { TerminalPane, TerminalTabState } from '@stores/slices/terminalSlice';
import { useTerminalPaneController } from '@features/terminal/useTerminalPaneController';
import { useTerminalPaneLayout, type FreeDragEdge } from '@features/terminal/useTerminalPaneLayout';
import type { PaneLayoutMode, TerminalPaneLayout } from '@features/terminal/terminalPaneLayout';
import type { TerminalMenuItem } from '@features/terminal/useTerminalPanel';

export interface UseTerminalViewReturn {
  terminalMenuOpen: boolean;
  setTerminalMenuOpen: Dispatch<SetStateAction<boolean>>;
  terminalMenuRef: RefObject<HTMLDivElement | null>;
  terminalMenuItems: TerminalMenuItem[];
  panes: TerminalPane[];
  activePane?: TerminalPane;
  handleAddPane: () => void;
  handleClosePane: (paneId: string) => void;
  handleSelectPane: (paneId: string) => void;
  /** 自定义布局卡片：按索引移动窗格（复用 `terminalReorderPanes`） */
  handleReorderPanes: (fromIndex: number, toIndex: number) => void;
  /** 自定义布局卡片：交换两个窗格（复用 `terminalSwapPanes`） */
  handleSwapPanes: (a: string, b: string) => void;
  /** 自定义布局卡片：写入窗格标注（限 1 码点，复用 `terminalUpdatePane`） */
  handlePaneLabelChange: (paneId: string, label: string) => void;
  handleTerminalData: (paneId: string, data: string) => void;
  handleTerminalResize: (paneId: string, cols: number, rows: number) => void;
  layout: TerminalPaneLayout;
  setMode: (mode: PaneLayoutMode) => void;
  resetAuto: () => void;
  handleColDividerPointerDown: (colIndex: number, e: React.PointerEvent) => void;
  handleRowDividerPointerDown: (rowIndex: number, e: React.PointerEvent) => void;
  handleFreeDragPointerDown: (paneId: string, edge: FreeDragEdge, e: React.PointerEvent) => void;
}

/**
 * 中心终端视图的叶子 Hook（Task 11）。
 *
 * 窗格集合、标签动作、窗格动作与终端菜单来自 `useTerminalPaneController`（与右面板
 * `useTerminalPanel` 共用同一份组合）；这里只叠加中心专有的窗格布局（分割线 / 自由拖拽），
 * 不包含面板导航、拖拽排序、批量关闭等面板专有逻辑。
 *
 * PTY 归属：`tab.location` 是排他的（同一时刻只由面板或中心之一渲染），
 * 同一 session 的 TerminalView 只挂在一处；真实帧订阅由 TerminalView 经 bridge 负责。
 */
export function useTerminalView(
  tab: TerminalTabState | undefined,
  containerRef: RefObject<HTMLDivElement | null>,
): UseTerminalViewReturn {
  const { panes, activePane, tabActions, paneActions, shell } = useTerminalPaneController(tab);
  const paneIds = useMemo(() => panes.map((pane) => pane.id), [panes]);

  const {
    layout,
    setMode,
    resetAuto,
    handleColDividerPointerDown,
    handleRowDividerPointerDown,
    handleFreeDragPointerDown,
  } = useTerminalPaneLayout({
    containerRef,
    activeTabId: tab?.id,
    paneCount: panes.length,
    paneIds,
  });

  const { handleTerminalData, handleTerminalResize } = tabActions;
  const {
    handleAddPane,
    handleClosePane,
    handleSelectPane,
    handleReorderPanes,
    handleSwapPanes,
    handlePaneLabelChange,
  } = paneActions;
  const { terminalMenuOpen, setTerminalMenuOpen, terminalMenuRef, terminalMenuItems } = shell;

  return {
    terminalMenuOpen,
    setTerminalMenuOpen,
    terminalMenuRef,
    terminalMenuItems,
    panes,
    activePane,
    handleAddPane,
    handleClosePane,
    handleSelectPane,
    handleReorderPanes,
    handleSwapPanes,
    handlePaneLabelChange,
    handleTerminalData,
    handleTerminalResize,
    layout,
    setMode,
    resetAuto,
    handleColDividerPointerDown,
    handleRowDividerPointerDown,
    handleFreeDragPointerDown,
  };
}
