import React, { useEffect, useRef } from 'react';
import type { WorkspaceTreeDndHandlers } from '@features/workspace-file-tree/useWorkspaceTreeDnd';

/**
 * 多段树容器的通用骨架。
 *
 * 抽取时覆盖「多段 + 段头吸顶 + 段内树」结构，当前有两个调用方：
 * - 文件面板：段 = 工作区（`MultiWorkspaceFileTree`）
 * - 变更面板：段 = 工作区（`MultiWorkspaceChangesTree`）
 *
 * 两者都经 `MultiWorkspaceTreeShell` 包一层。浏览器书签、插件目录 / 插件列表
 * 最终各自走 `FlatEntryList` 或自建 `CustomScrollArea`，不经过本组件。
 *
 * 从前 `MultiWorkspaceTreeShell` 只服务工作区（`RecentWorkspaceEntry`），
 * 其余面板各自复制一份容器逻辑（点击外部清选中、吸顶类名、DnD 处理器插槽），
 * 观感因此逐版漂移。本组件把这段逻辑收成一处，段只要求带 `id`。
 */
export interface SectionTreeShellProps<TSection extends { id: string }> {
  /** 段列表（顺序即渲染顺序）。 */
  sections: readonly TSection[];
  /** 段 id → 是否展开。缺省按折叠处理（与文件面板工作区头一致）。 */
  expandedState: Record<string, boolean>;
  /** 无段时展示的空态内容。 */
  emptyText: React.ReactNode;
  /** 点击容器空白处（非交互元素）时回调，用于清除树内选中。 */
  onClearSelection: () => void;
  /** 渲染单个段；`isExpanded` 已按 `expandedState` 解析。 */
  renderSection: (section: TSection, isExpanded: boolean) => React.ReactNode;
  /** 段头滚到顶部后贴顶。缺省关闭。 */
  stickyHeaders?: boolean;
  /** 拖拽会话的事件处理器；缺省表示该树不启用拖拽。 */
  dndHandlers?: WorkspaceTreeDndHandlers;
  /** 追加在容器根节点上的类名。 */
  className?: string;
  /** 容器无障碍名称。 */
  ariaLabel?: string;
}

/**
 * 点击容器内「非交互元素」时清除选中。
 *
 * 判定放在本组件而非各面板：面板之间同时挂载（文件 / 变更）时，
 * 任一容器只处理落在自己内部、且不落在交互元素上的点击，避免互相污染。
 */
const INTERACTIVE_SELECTOR = [
  '.adl-prompt-modal', // 新建 / 重命名对话框
  '.adl-confirm-overlay', // 删除确认对话框
  '.adl-tool-navigator__create-action', // 新建按钮
  '.adl-filetree__row', // 树节点行
  '.adl-multitree-entry__header', // 段头（工作区头 / 分类头）
  '.adl-sidebar-menu', // 右键菜单
].join(', ');

export function SectionTreeShell<TSection extends { id: string }>({
  sections,
  expandedState,
  emptyText,
  onClearSelection,
  renderSection,
  stickyHeaders = false,
  dndHandlers,
  className,
  ariaLabel,
}: SectionTreeShellProps<TSection>) {
  // 仅当点击发生在本容器内才触发清除：Files / Changes 两个面板可能同时挂载。
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const handleMouseDown = (event: MouseEvent) => {
      const target = event.target as HTMLElement | null;
      if (containerRef.current && !containerRef.current.contains(event.target as Node)) {
        return;
      }
      if (target?.closest(INTERACTIVE_SELECTOR)) {
        return;
      }
      onClearSelection();
    };
    document.addEventListener('mousedown', handleMouseDown);
    return () => document.removeEventListener('mousedown', handleMouseDown);
  }, [onClearSelection]);

  const containerClassName = [
    'adl-multitree',
    stickyHeaders ? 'adl-multitree--sticky-headers' : '',
    dndHandlers ? 'adl-multitree--dnd' : '',
    className ?? '',
  ]
    .filter(Boolean)
    .join(' ');

  if (sections.length === 0) {
    return (
      <div className={containerClassName} ref={containerRef} aria-label={ariaLabel}>
        <div className="adl-multitree__empty">
          <p className="adl-empty-hint">{emptyText}</p>
        </div>
      </div>
    );
  }

  return (
    <div
      className={containerClassName}
      ref={containerRef}
      aria-label={ariaLabel}
      onPointerDown={dndHandlers?.onPointerDown}
      onClickCapture={dndHandlers?.onClickCapture}
    >
      {sections.map((section) => (
        <React.Fragment key={section.id}>
          {renderSection(section, expandedState[section.id] ?? false)}
        </React.Fragment>
      ))}
    </div>
  );
}
