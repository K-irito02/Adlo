import { useMemo } from 'react';
import { terminalSelectors, panelTabSelectors } from '@stores/selectors';
import type { TerminalPane } from '@stores/slices/terminalSliceTypes';
import { useTerminalPaneController } from './useTerminalPaneController';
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

export interface UseTerminalPanelReturn {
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
    panes: TerminalPane[];
    activePane?: TerminalPane;
    currentProfile: TerminalProfile;
    currentProfileLabel: string;
    shellMenuItems: TerminalShellMenuItem[];
    shellTypeItems: (TerminalShellMenuItem & { label: string; profile: TerminalProfile })[];
    terminalMenuItems: TerminalMenuItem[];
  };
  terminalActions: {
    handleCreateTab: (profile?: TerminalProfile, workspaceId?: string) => Promise<void>;
    handleSelectTab: (tabId: string) => void;
    handleCloseTab: (tabId: string) => void;
    handleCloseAllTabs: (workspaceId?: string) => void;
    handleAddPane: () => void;
    handleClosePane: (paneId: string) => void;
    handleSelectPane: (paneId: string) => void;
    /** 自定义布局卡片：按索引移动窗格（复用 `terminalReorderPanes`） */
    handleReorderPanes: (fromIndex: number, toIndex: number) => void;
    /** 自定义布局卡片：交换两个窗格（复用 `terminalSwapPanes`） */
    handleSwapPanes: (a: string, b: string) => void;
    /** 自定义布局卡片：写入窗格标注（限 1 码点，复用 `terminalUpdatePane`） */
    handlePaneLabelChange: (paneId: string, label: string) => void;
    handleDoubleClick: (tabId: string, title: string) => void;
    handleEditSubmit: () => void;
    handleEditKeyDown: (e: React.KeyboardEvent) => void;
    updateProfile: (profile: TerminalProfile) => void;
    toggleNavigator: (tool: string) => void;
    handleNavigatorResizeStart: (event: React.PointerEvent<HTMLDivElement>) => void;
    handleTerminalData: (paneId: string, data: string) => void;
    handleTerminalResize: (paneId: string, cols: number, rows: number) => void;
    setShellMenuOpen: React.Dispatch<React.SetStateAction<boolean>>;
    setTerminalMenuOpen: React.Dispatch<React.SetStateAction<boolean>>;
    setEditValue: React.Dispatch<React.SetStateAction<string>>;
  };
}

export function useTerminalPanel(): UseTerminalPanelReturn {
  // 面板只拥有 location !== 'center' 的终端标签：转入中心的终端不得在面板列表/计数中
  // 重复显示，也不得由面板再次挂载同一 session（排他归属，spec 目标 #5）。
  const terminalTabs = panelTabSelectors.usePanelTerminalTabs();
  const terminalActiveTabId = terminalSelectors.useTerminalActiveTabId();

  const activeTab = useMemo(
    () => terminalTabs.find((tab) => tab.id === terminalActiveTabId) ?? terminalTabs[0],
    [terminalActiveTabId, terminalTabs],
  );

  const hasActiveTab = activeTab != null;

  const { panes, activePane, tabActions, paneActions, shell } =
    useTerminalPaneController(activeTab);

  const {
    handleTerminalData,
    handleTerminalResize,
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
    handleAddPane,
    handleClosePane,
    handleSelectPane,
    handleReorderPanes,
    handleSwapPanes,
    handlePaneLabelChange,
  } = paneActions;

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
    shellTypeItems,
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
      panes,
      activePane,
      currentProfile,
      currentProfileLabel,
      shellMenuItems,
      shellTypeItems,
      terminalMenuItems,
    },
    terminalActions: {
      handleCreateTab,
      handleSelectTab,
      handleCloseTab,
      handleCloseAllTabs,
      handleAddPane,
      handleClosePane,
      handleSelectPane,
      handleReorderPanes,
      handleSwapPanes,
      handlePaneLabelChange,
      handleDoubleClick,
      handleEditSubmit,
      handleEditKeyDown,
      updateProfile,
      toggleNavigator,
      handleNavigatorResizeStart,
      handleTerminalData,
      handleTerminalResize,
      setShellMenuOpen,
      setTerminalMenuOpen,
      setEditValue,
    },
  };
}
