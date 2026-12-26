import React from 'react';
import { IconChevronDown, IconChevronRight } from '@icons';
import { Spinner } from '@components/Spinner';

interface TreeNodeRowProps {
  depth: number;
  rowOffset: number;
  hasChildren: boolean;
  isExpanded?: boolean;
  /** 目录子项加载中：用现有圆圈旋转 Spinner 替换展开箭头。 */
  isLoading?: boolean;
  isActive?: boolean;
  /** 弱选中态（与 isActive 视觉区分），用于“点击节点”这类非打开场景的临时高亮 */
  isWeakSelected?: boolean;
  isHovered?: boolean;
  isContextMenuTarget?: boolean;
  expandLabel: string;
  collapseLabel: string;
  onToggle?: () => void;
  onActivate: (event: React.MouseEvent<HTMLButtonElement>) => void;
  onLabelMouseEnter?: () => void;
  onLabelMouseLeave?: () => void;
  onLabelFocus?: () => void;
  onLabelBlur?: () => void;
  onContextMenu?: (event: React.MouseEvent<HTMLDivElement>) => void;
  itemClassName?: string;
  rowClassName?: string;
  labelClassName?: string;
  toggleClassName?: string;
  indentClassName?: string;
  metaClassName?: string;
  labelContentClassName?: string;
  labelLeading?: React.ReactNode;
  iconBefore?: React.ReactNode;
  label: React.ReactNode;
  count?: React.ReactNode;
  countClassName?: string;
  meta?: React.ReactNode;
  children?: React.ReactNode;
  nodePath?: string;
  nodeTitle?: string;
  /**
   * 透传到 `<li>` 上的额外 data 属性。
   *
   * 插件目录树用 `data-plugin-dnd` 标记拖拽落点语义（`usePluginTreeDnd` 靠
   * `closest('[data-plugin-dnd]')` 找行）；把属性挂在行元素上而不是外层包装，
   * 才能保证 `elementFromPoint` 命中的就是它。
   */
  dataAttributes?: Record<`data-${string}`, string>;
  style?: React.CSSProperties;
}

export const TreeNodeRow = React.memo(function TreeNodeRow({
  depth,
  rowOffset,
  hasChildren,
  isExpanded = false,
  isLoading = false,
  isActive = false,
  isWeakSelected = false,
  isHovered = false,
  isContextMenuTarget = false,
  expandLabel,
  collapseLabel,
  onToggle,
  onActivate,
  onLabelMouseEnter,
  onLabelMouseLeave,
  onLabelFocus,
  onLabelBlur,
  onContextMenu,
  itemClassName,
  rowClassName,
  labelClassName,
  toggleClassName,
  indentClassName,
  metaClassName,
  labelContentClassName,
  labelLeading,
  iconBefore,
  label,
  count,
  countClassName,
  meta,
  children,
  nodePath,
  nodeTitle,
  dataAttributes,
  style,
}: TreeNodeRowProps) {
  return (
    <li
      className={`adl-tree-node${isActive ? ' is-selected' : ''}${isWeakSelected ? ' is-weak-selected' : ''}${isHovered ? ' is-hovered' : ''}${isContextMenuTarget ? ' is-context-menu-target' : ''}${itemClassName ? ` ${itemClassName}` : ''}`}
      data-depth={depth}
      data-path={nodePath}
      style={
        {
          '--adl-tree-row-offset': `${Math.max(4, rowOffset)}px`,
          '--adl-tree-indent': `${Math.max(0, (depth - 1) * 14)}px`,
          ...style,
        } as React.CSSProperties
      }
      role="treeitem"
      aria-expanded={hasChildren ? (isExpanded ? 'true' : 'false') : undefined}
      {...dataAttributes}
    >
      <div
        className={`adl-tree-node__row${rowClassName ? ` ${rowClassName}` : ''}`}
        onContextMenu={onContextMenu}
      >
        {hasChildren ? (
          <button
            type="button"
            className={`adl-tree-node__toggle${toggleClassName ? ` ${toggleClassName}` : ''}`}
            onClick={onToggle}
            aria-busy={isLoading || undefined}
            // 名称恒定（状态交给 `aria-expanded`）：名称随状态变会让读屏播报
            // 「折叠分类，已展开」这类自相矛盾组合。视觉提示走 `title`。
            aria-label={expandLabel}
            aria-expanded={isExpanded ? 'true' : 'false'}
            title={isExpanded ? collapseLabel : expandLabel}
          >
            {isLoading ? (
              <Spinner size="sm" speed="fast" />
            ) : isExpanded ? (
              <IconChevronDown size={12} decorative />
            ) : (
              <IconChevronRight size={12} decorative />
            )}
          </button>
        ) : iconBefore ? (
          <span className="adl-tree-node__icon-before">{iconBefore}</span>
        ) : (
          <span
            className={`adl-tree-node__indent${indentClassName ? ` ${indentClassName}` : ''}`}
            aria-hidden="true"
          />
        )}
        <button
          type="button"
          className={`adl-tree-node__label${labelClassName ? ` ${labelClassName}` : ''}`}
          title={nodeTitle ?? nodePath}
          onMouseEnter={onLabelMouseEnter}
          onMouseLeave={onLabelMouseLeave}
          onFocus={onLabelFocus}
          onBlur={onLabelBlur}
          onClick={onActivate}
        >
          <span
            className={`adl-tree-node__label-content${labelContentClassName ? ` ${labelContentClassName}` : ''}`}
          >
            {labelLeading}
            <span className="adl-tree-node__label-text">{label}</span>
          </span>
        </button>
        {meta ? (
          <span className={`adl-tree-node__meta${metaClassName ? ` ${metaClassName}` : ''}`}>
            {meta}
          </span>
        ) : null}
        {count !== undefined && count !== null ? (
          <span className={`adl-tree-node__count${countClassName ? ` ${countClassName}` : ''}`}>
            {count}
          </span>
        ) : null}
      </div>
      {children}
    </li>
  );
});
