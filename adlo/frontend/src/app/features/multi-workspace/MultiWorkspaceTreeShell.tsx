import React from 'react';
import type { RecentWorkspaceEntry } from '@shared/ipc';
import type { WorkspaceTreeDndHandlers } from '@features/workspace-file-tree/useWorkspaceTreeDnd';
import { SectionTreeShell } from '@features/tree/SectionTreeShell';

export interface MultiWorkspaceTreeShellProps {
  visibleWorkspaces: RecentWorkspaceEntry[];
  expandedState: Record<string, boolean>;
  emptyText: React.ReactNode;
  onClearSelection: () => void;
  renderContent: (workspace: RecentWorkspaceEntry, isExpanded: boolean) => React.ReactNode;
  /**
   * 工作区标题吸顶（仅文件 / 变更导航树开启）：当前所在工作区的标题滚到顶部后贴顶，
   * 下一组到达时把它连续顶出。缺省关闭，终端面板等复用同款结构的场景保持原行为。
   */
  stickyHeaders?: boolean;
  /** 拖拽会话的事件处理器（由 `useWorkspaceTreeDnd` 提供）；缺省表示该树不启用拖拽。 */
  dndHandlers?: WorkspaceTreeDndHandlers;
}

/**
 * 工作区多段树容器。
 *
 * 容器逻辑（吸顶类名、点击外部清选中、DnD 插槽）已下沉到 `SectionTreeShell`；
 * 本组件只保留「段 = 工作区」的语义包装。当前调用方是文件面板与变更面板
 * （终端面板走 `MultiWorkspaceContainer`，不经过本组件）。
 */
export const MultiWorkspaceTreeShell = React.memo(function MultiWorkspaceTreeShell({
  visibleWorkspaces,
  expandedState,
  emptyText,
  onClearSelection,
  renderContent,
  stickyHeaders = false,
  dndHandlers,
}: MultiWorkspaceTreeShellProps) {
  return (
    <SectionTreeShell
      sections={visibleWorkspaces}
      expandedState={expandedState}
      emptyText={emptyText}
      onClearSelection={onClearSelection}
      renderSection={renderContent}
      stickyHeaders={stickyHeaders}
      dndHandlers={dndHandlers}
      ariaLabel={undefined}
    />
  );
});
