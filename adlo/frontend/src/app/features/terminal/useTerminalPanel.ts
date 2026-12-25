import { useCallback, useMemo } from 'react';
import type { RefObject } from 'react';
import { terminalSelectors, panelTabSelectors } from '@stores/selectors';
import type { TerminalPane } from '@stores/slices/terminalSliceTypes';
import { createUiId } from '@stores/storageHelpers';
import { useAppStore } from '@stores/slicedStore';
import { useTCopy } from '@i18n/useTCopy';
import type { TerminalSplitDirection } from '@shared/terminalSplit';
import { useTerminalPaneController } from './useTerminalPaneController';
import { useTerminalPaneLayout, type FreeDragEdge } from './useTerminalPaneLayout';
import type { PaneLayoutMode, TerminalPaneLayout, TreeDividerSegment } from './terminalPaneLayout';
import { useTerminalViewport } from './useTerminalViewport';
import type { TerminalProfile } from '@stores/types';

export type TerminalMenuItem =
  | { id: string; separator: true }
  | {
      id: string;
      label: string;
      disabled?: boolean;
      /** 开关型菜单项（仿文件面板行号）：传 boolean 即渲染为 menuitemcheckbox + 打勾 */
      checked?: boolean;
      /** 最右侧感叹号提示（仿浏览器面板菜单）：悬停出提示卡 */
      hint?: string;
      /** 提示标记的无障碍名称（hint 标题）；传了 hint 就该传 */
      hintLabel?: string;
      /** 有 action 的项默认执行后关闭菜单；传 true 则保持展开（开关/步进类） */
      keepOpen?: boolean;
      action?: () => void;
    };

export interface WorkspaceMenuItem {
  id: string;
  label: string;
  workspaceId: string;
}

export type TerminalShellMenuItem =
  | { id: string; separator: true }
  | { id: string; label: string; profile?: TerminalProfile; action: () => void }
  | {
      id: string;
      label: string;
      hasSubMenu: true;
      subMenu: WorkspaceMenuItem[];
      action?: () => void;
    };

interface UseTerminalPanelReturn {
  terminalState: {
    editInputRef: React.RefObject<HTMLInputElement | null>;
    shellMenuRef: React.RefObject<HTMLDivElement | null>;
    terminalMenuRef: React.RefObject<HTMLDivElement | null>;
    shellMenuOpen: boolean;
    terminalMenuOpen: boolean;
    editingTabId: string | null;
    editValue: string;
    terminalTabs: ReturnType<typeof terminalSelectors.useTerminalTabs>;
    terminalActiveTabId: string;
    terminalNavigatorWidth: number;
    navigatorCollapsed: boolean;
    activeTab?: ReturnType<typeof terminalSelectors.useActiveTerminalTab>;
    hasActiveTab: boolean;
    activePane?: TerminalPane;
    currentProfile: TerminalProfile;
    currentProfileLabel: string;
    shellMenuItems: TerminalShellMenuItem[];
    terminalMenuItems: TerminalMenuItem[];
    layout: TerminalPaneLayout;
  };
  terminalActions: {
    handleCreateTab: (profile?: TerminalProfile, workspaceId?: string) => Promise<void>;
    handleSelectTab: (tabId: string) => void;
    handleCloseTab: (tabId: string) => void;
    handleCloseAllTabs: (workspaceId?: string) => void;
    /** 四向新建：先按方向切分布局树（新 paneId），再建窗格与 PTY。 */
    handleAddPane: (direction: TerminalSplitDirection) => void;
    handleClosePane: (paneId: string) => void;
    handleSelectPane: (paneId: string) => void;
    /** 自定义布局卡片：交换两个窗格（交换布局树中的位置与窗格顺序）。 */
    handleSwapPanes: (a: string, b: string) => void;
    /** 自定义布局卡片：写入窗格标注（限 1 码点，复用 `terminalUpdatePane`）。 */
    handlePaneLabelChange: (paneId: string, label: string) => void;
    setLayoutMode: (mode: PaneLayoutMode) => void;
    resetAutoLayout: () => void;
    handleDividerPointerDown: (segment: TreeDividerSegment, e: React.PointerEvent) => void;
    handleFreeDragPointerDown: (paneId: string, edge: FreeDragEdge, e: React.PointerEvent) => void;
    handleDoubleClick: (tabId: string, title: string) => void;
    handleEditSubmit: () => void;
    handleEditKeyDown: (e: React.KeyboardEvent) => void;
    updateProfile: (profile: TerminalProfile) => void;
    toggleNavigator: (tool: string) => void;
    handleNavigatorResizeStart: (event: React.PointerEvent<HTMLDivElement>) => void;
    handleTerminalResize: (
      paneId: string,
      cols: number,
      rows: number,
      cellWidth?: number,
      cellHeight?: number,
    ) => void;
    setShellMenuOpen: React.Dispatch<React.SetStateAction<boolean>>;
    setTerminalMenuOpen: React.Dispatch<React.SetStateAction<boolean>>;
    setEditValue: React.Dispatch<React.SetStateAction<string>>;
  };
}

/** 右侧面板终端：窗格动作 + 布局 Hook（与中心终端共用同一套 tree / freeRects 布局模型）。 */
export function useTerminalPanel(
  containerRef: RefObject<HTMLDivElement | null>,
): UseTerminalPanelReturn {
  const { t } = useTCopy();
  const showToast = useAppStore((s) => s.showToast);
  // 面板只拥有 location !== 'center' 的终端标签：转入中心的终端不得在面板列表/计数中
  // 重复显示，也不得由面板再次挂载同一 session（排他归属，spec 目标 #5）。
  const terminalTabs = panelTabSelectors.usePanelTerminalTabs();
  const terminalActiveTabId = terminalSelectors.useTerminalActiveTabId();

  const activeTab = useMemo(
    () => terminalTabs.find((tab) => tab.id === terminalActiveTabId) ?? terminalTabs[0],
    [terminalTabs, terminalActiveTabId],
  );

  const hasActiveTab = activeTab != null;

  const { activePane, tabActions, paneActions, shell } = useTerminalPaneController(activeTab);
  const panes = useMemo(() => activeTab?.panes ?? [], [activeTab]);
  const paneIds = useMemo(() => panes.map((pane) => pane.id), [panes]);
  const {
    layout,
    setMode: setLayoutMode,
    resetAuto: resetAutoLayout,
    handleDividerPointerDown,
    handleFreeDragPointerDown,
    splitPane,
    swapPaneRects,
  } = useTerminalPaneLayout({
    containerRef,
    activeTabId: activeTab?.id,
    paneIds,
  });

  const {
    handleTerminalResize,
    handleCreatePane,
    handleCreateTab,
    handleSelectTab,
    handleCloseTab,
    handleCloseAllTabs,
    editingTabId,
    editValue,
    editInputRef,
    setEditValue,
    handleDoubleClick,
    handleEditSubmit,
    handleEditKeyDown,
  } = tabActions;

  const {
    handleClosePane,
    handleSelectPane,
    handleSwapPanes: swapPaneOrder,
    handlePaneLabelChange,
  } = paneActions;

  const handleAddPane = useCallback(
    (direction: TerminalSplitDirection) => {
      if (!activeTab || !activePane) {
        return;
      }
      const newPaneId = createUiId('pane');
      if (!splitPane(activePane.id, direction, newPaneId)) {
        showToast(t.terminalSplitTooSmall, 'warning');
        return;
      }
      void handleCreatePane(activeTab.id, undefined, newPaneId);
    },
    [activePane, handleCreatePane, showToast, splitPane, t, activeTab],
  );

  const handleSwapPanes = useCallback(
    (a: string, b: string) => {
      if (!activeTab) {
        return;
      }
      swapPaneOrder(a, b);
      swapPaneRects(a, b);
    },
    [activeTab, swapPaneOrder, swapPaneRects],
  );

  const {
    currentProfile,
    currentProfileLabel,
    terminalMenuOpen,
    setTerminalMenuOpen,
    shellMenuOpen,
    setShellMenuOpen,
    terminalMenuRef,
    shellMenuRef,
    terminalMenuItems,
    shellMenuItems,
    updateProfile,
  } = shell;

  const {
    navigatorCollapsed,
    terminalNavigatorWidth,
    toggleNavigator,
    handleNavigatorResizeStart,
  } = useTerminalViewport({ terminalTabs });

  return {
    terminalState: {
      editInputRef,
      shellMenuRef,
      terminalMenuRef,
      shellMenuOpen,
      terminalMenuOpen,
      editingTabId,
      editValue,
      terminalTabs,
      terminalActiveTabId,
      terminalNavigatorWidth,
      navigatorCollapsed,
      activeTab,
      hasActiveTab,
      activePane,
      currentProfile,
      currentProfileLabel,
      shellMenuItems,
      terminalMenuItems,
      layout,
    },
    terminalActions: {
      handleCreateTab,
      handleSelectTab,
      handleCloseTab,
      handleCloseAllTabs,
      handleAddPane,
      handleClosePane,
      handleSelectPane,
      handleSwapPanes,
      handlePaneLabelChange,
      setLayoutMode,
      resetAutoLayout,
      handleDividerPointerDown,
      handleFreeDragPointerDown,
      handleDoubleClick,
      handleEditSubmit,
      handleEditKeyDown,
      updateProfile,
      toggleNavigator,
      handleNavigatorResizeStart,
      handleTerminalResize,
      setShellMenuOpen,
      setTerminalMenuOpen,
      setEditValue,
    },
  };
}
