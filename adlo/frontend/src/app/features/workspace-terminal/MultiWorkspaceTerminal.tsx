import { useEffect, useMemo } from 'react';
import type { RecentWorkspaceEntry } from '@shared/ipc';
import type { TerminalTabState } from '@stores/slices/terminalSlice';
import { useAppStore } from '@stores/slicedStore';
import { isPanelTab } from '@stores/slices/tabLocation';
import { DndOverlay } from '@features/dnd/DndOverlay';
import { MultiWorkspaceContainer } from '../multi-workspace/MultiWorkspaceContainer';
import { WorkspaceTerminalEntry } from './WorkspaceTerminalEntry';
import { useTCopy } from '@i18n/useTCopy';
import { useTerminalTabDnd } from './useTerminalTabDnd';
import { TERMINAL_INDEPENDENT_WORKSPACE_ID } from './terminalWorkspaceIds';

export interface MultiWorkspaceTerminalProps {
  workspaces: RecentWorkspaceEntry[];
  expandedStates: Record<string, boolean>;
  terminalTabs: TerminalTabState[];
  activeTabId: string | undefined;
  editingTabId: string | null;
  editValue: string;
  editInputRef: React.RefObject<HTMLInputElement | null>;
  onToggleExpand: (workspaceId: string) => void;
  onCreateTab: (workspaceId: string) => void;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onHideFromRightPanels: (workspaceId: string) => void;
  onCloseAllTabs: (workspaceId?: string) => void;
  onDoubleClick: (tabId: string, title: string) => void;
  onEditChange: (value: string) => void;
  onEditSubmit: () => void;
  onEditKeyDown: (e: React.KeyboardEvent) => void;
}

const INDEPENDENT_WORKSPACE_ID = TERMINAL_INDEPENDENT_WORKSPACE_ID;

/**
 * 「点击这些元素不取消顶层目录选中」——与浏览器面板的 `.adl-browser-entry` 同义：
 * 整条目录条目（含条目内 `ul` 的 padding / gap 空白）、目录头（名称 / 展开 / 行内动作）、
 * 目录内的终端标签行、空白区的「新建终端」、侧栏工具栏、导航列拖拽手柄与各类菜单 / 弹窗。
 * 不在选择器内的点击走清除分支（主内容终端画布、面板外空白都算在内）。
 */
const KEEP_SELECTION_SELECTORS = [
  '.adl-multitree-entry',
  '.adl-multitree-entry__header',
  '.adl-multitree-entry__empty-btn',
  '.adl-tool-list__item--terminal-tab',
  '.adl-tool-navigator__context',
  '.adl-tool-navigator__resize-handle',
  '.adl-sidebar-menu',
  '[role="menu"]',
  '[role="dialog"]',
  '.adl-prompt-modal',
  '.adl-confirm-overlay',
].join(', ');

export function MultiWorkspaceTerminal({
  workspaces,
  expandedStates,
  terminalTabs,
  activeTabId,
  editingTabId,
  editValue,
  editInputRef,
  onToggleExpand,
  onCreateTab,
  onSelectTab,
  onCloseTab,
  onHideFromRightPanels,
  onCloseAllTabs,
  onDoubleClick,
  onEditChange,
  onEditSubmit,
  onEditKeyDown,
}: MultiWorkspaceTerminalProps) {
  const { t } = useTCopy();
  const { indicator, handlers } = useTerminalTabDnd(terminalTabs);
  const tabsByWorkspace = useMemo(() => {
    const map: Record<string, TerminalTabState[]> = {};
    // 转入中心的终端标签不在面板目录树中重复显示（spec 目标 #5）。
    for (const tab of terminalTabs.filter(isPanelTab)) {
      const key = tab.workspaceId || INDEPENDENT_WORKSPACE_ID;
      if (!map[key]) {
        map[key] = [];
      }
      map[key].push(tab);
    }
    return map;
  }, [terminalTabs]);

  /**
   * 当前顶层文件夹：由用户点击写入 store（`terminalNavigatorActiveWorkspaceId`），
   * 而不是由活动标签推断——标签会随切窗格变化，用户要的是稳定的「我在这里」。
   *
   * 注意用的是导航选中字段而不是 `terminalWorkspaceId`：后者决定新终端标签绑到
   * 哪个工作区，拿它当选中指示会让「点一下目录」改写新建落点。
   * 陈旧 id（工作区已移除）在此派生式回退为空，不写回 store。
   */
  const storedActiveWorkspaceId = useAppStore((state) => state.terminalNavigatorActiveWorkspaceId);
  const setTerminalNavigatorActiveWorkspace = useAppStore(
    (state) => state.setTerminalNavigatorActiveWorkspace,
  );
  const selectedWorkspaceId = useMemo(() => {
    if (!storedActiveWorkspaceId) {
      return '';
    }
    const selectable =
      storedActiveWorkspaceId === INDEPENDENT_WORKSPACE_ID ||
      workspaces.some((workspace) => workspace.id === storedActiveWorkspaceId);
    return selectable ? storedActiveWorkspaceId : '';
  }, [storedActiveWorkspaceId, workspaces]);

  // 点击外部取消选中（与浏览器面板同款 document 级）：侧栏空白、主内容终端画布、
  // 面板外其它区域都命中清除分支；交互元素（目录头 / 标签行 / 侧栏工具栏 / 菜单
  // 弹窗）命中豁免选择器，避免点一下就丢刚选中的目录。
  // 清除后 store 落 null（不落 undefined），与文件面板「显式清除」语义一致。
  useEffect(() => {
    if (!selectedWorkspaceId) {
      return;
    }
    const handleDocumentClick = (event: MouseEvent) => {
      const target = event.target as HTMLElement | null;
      if (!target || target.closest(KEEP_SELECTION_SELECTORS)) {
        return;
      }
      setTerminalNavigatorActiveWorkspace(null);
    };
    document.addEventListener('click', handleDocumentClick);
    return () => document.removeEventListener('click', handleDocumentClick);
  }, [selectedWorkspaceId, setTerminalNavigatorActiveWorkspace]);

  const independentTabs = tabsByWorkspace[INDEPENDENT_WORKSPACE_ID] ?? [];

  const independentWorkspace: RecentWorkspaceEntry = {
    id: INDEPENDENT_WORKSPACE_ID,
    name: t.terminalIndependent,
    path: '',
    rootPath: '',
    available: true,
    removedFromSidebar: false,
    lastOpenedAt: 0,
    isPinned: false,
    pinnedOrder: 0,
    unpinnedOrder: 0,
  };

  const handleCreateIndependentTab = () => {
    onCreateTab('');
  };

  return (
    <>
      <div
        className="adl-multitree adl-multitree--terminal adl-multitree--dnd"
        onPointerDown={handlers.onPointerDown}
        onClickCapture={handlers.onClickCapture}
      >
        <WorkspaceTerminalEntry
          key={INDEPENDENT_WORKSPACE_ID}
          workspace={independentWorkspace}
          isExpanded={expandedStates[INDEPENDENT_WORKSPACE_ID] !== false}
          isCurrent={selectedWorkspaceId === INDEPENDENT_WORKSPACE_ID}
          onSelectWorkspace={() => setTerminalNavigatorActiveWorkspace(INDEPENDENT_WORKSPACE_ID)}
          tabs={independentTabs}
          activeTabId={activeTabId}
          editingTabId={editingTabId}
          editValue={editValue}
          editInputRef={editInputRef}
          tabCount={independentTabs.length}
          onToggleExpand={() => onToggleExpand(INDEPENDENT_WORKSPACE_ID)}
          onCreateTab={handleCreateIndependentTab}
          onSelectTab={onSelectTab}
          onCloseTab={onCloseTab}
          onHideFromRightPanels={() => {}}
          onCloseAllTabs={() => onCloseAllTabs('')}
          isIndependent
          onDoubleClick={onDoubleClick}
          onEditChange={onEditChange}
          onEditSubmit={onEditSubmit}
          onEditKeyDown={onEditKeyDown}
          t={t}
        />
        {workspaces.length > 0 && (
          <MultiWorkspaceContainer
            visibleWorkspaces={workspaces}
            expandedState={expandedStates}
            onToggleExpand={onToggleExpand}
            renderContent={(workspace, isExpanded) => (
              <WorkspaceTerminalEntry
                key={workspace.id}
                workspace={workspace}
                isExpanded={isExpanded}
                isCurrent={selectedWorkspaceId === workspace.id}
                onSelectWorkspace={() => setTerminalNavigatorActiveWorkspace(workspace.id)}
                tabs={tabsByWorkspace[workspace.id] ?? []}
                activeTabId={activeTabId}
                editingTabId={editingTabId}
                editValue={editValue}
                editInputRef={editInputRef}
                tabCount={(tabsByWorkspace[workspace.id] ?? []).length}
                onToggleExpand={() => onToggleExpand(workspace.id)}
                onCreateTab={() => onCreateTab(workspace.id)}
                onSelectTab={onSelectTab}
                onCloseTab={onCloseTab}
                onHideFromRightPanels={onHideFromRightPanels}
                onCloseAllTabs={() => onCloseAllTabs(workspace.id)}
                onDoubleClick={onDoubleClick}
                onEditChange={onEditChange}
                onEditSubmit={onEditSubmit}
                onEditKeyDown={onEditKeyDown}
                t={t}
              />
            )}
          />
        )}
      </div>
      <DndOverlay indicator={indicator} />
    </>
  );
}
