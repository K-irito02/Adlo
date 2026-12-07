import React from 'react';
import { IconFolder, IconFolderOpen } from '@icons';

export interface SectionHeaderProps {
  /** 段标题（工作区名 / 顶层分类名）。 */
  label: string;
  /** 悬停提示，缺省用 `label`。 */
  title?: string;
  isExpanded: boolean;
  /** 行末常驻计数。 */
  count?: React.ReactNode;
  onToggle: () => void;
  /**
   * 点击名称区。文件面板用它「展开 + 切到该工作区」；
   * 插件面板用它「选中该分类」。
   */
  onSelect?: () => void;
  onContextMenu?: (event: React.MouseEvent) => void;
  /** 悬停时显示的动作按钮（新建 / 更多等）。 */
  actions?: React.ReactNode;
  expandLabel: string;
  collapseLabel: string;
  /**
   * 拖拽落点语义（插件面板用 `category:<id>`）。
   *
   * 必须落在段头本身：挂在段包装上时，`closest('[data-plugin-dnd]')` 会让段内
   * 每一处空白都命中「整个分类」，行级「插入到前后」会被解析成「放入分类」。
   */
  dataPluginDnd?: string;
}

/**
 * 多段树的段头（只有标题行，不含外层容器）。
 *
 * 与「文件面板 → 工作区标题」同构（`.adl-multitree-entry__header`）：
 * 左侧 28px 文件夹按钮、名称区 + 悬停动作 + 计数。
 * 外层 `.adl-multitree-entry`（含段内树）由调用方负责，避免两层同名容器嵌套。
 */
export const SectionHeader = React.memo(function SectionHeader({
  label,
  title,
  isExpanded,
  count,
  onToggle,
  onSelect,
  onContextMenu,
  actions,
  expandLabel,
  collapseLabel,
  dataPluginDnd,
}: SectionHeaderProps) {
  const handleNameClick = React.useCallback(() => {
    onSelect?.();
    onToggle();
  }, [onSelect, onToggle]);

  const handleKeyDown = React.useCallback(
    (event: React.KeyboardEvent) => {
      if (event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        handleNameClick();
      }
    },
    [handleNameClick],
  );

  return (
    <div
      className="adl-multitree-entry__header"
      onContextMenu={onContextMenu}
      data-plugin-dnd={dataPluginDnd}
    >
      <div className="adl-multitree-entry__expand">
        <button
          type="button"
          className={`adl-multitree-entry__expand-btn${isExpanded ? ' is-expanded' : ''}`}
          onClick={onToggle}
          /* 名称恒定 + `aria-expanded` 表达状态。
           *
           * 仓库约束：名称随状态变化时不得再加状态属性，两者只能取其一。
           * 这里保留状态属性（读屏可直接播报已展开/已折叠），标签用恒定的
           * 「展开/折叠」——两者不再同时随状态变化。 */
          aria-label={expandLabel}
          aria-expanded={isExpanded}
          title={isExpanded ? collapseLabel : expandLabel}
        >
          {isExpanded ? (
            <IconFolderOpen size={14} decorative />
          ) : (
            <IconFolder size={14} decorative />
          )}
        </button>
      </div>

      <div
        className="adl-multitree-entry__namezone"
        role="button"
        tabIndex={0}
        onClick={handleNameClick}
        onKeyDown={handleKeyDown}
        aria-label={label}
      >
        <span className="adl-multitree-entry__name" title={title ?? label}>
          {label}
        </span>
        <div className="adl-multitree-entry__actions">{actions}</div>
        {count !== undefined && count !== null ? (
          <span className="adl-multitree-entry__count">{count}</span>
        ) : null}
      </div>
    </div>
  );
});
