import React, { useCallback, useMemo } from 'react';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { IconMoreVertical, IconPlus } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { CustomScrollArea } from '@features/file-tree/CustomScrollArea';
import { FileTree } from '@features/file-tree';
import { SectionHeader } from '@features/tree/SectionHeader';
import { PluginLogo } from './pluginLogo';
import {
  buildPluginSections,
  type PluginSection,
  type PluginTreeNode,
  PLUGIN_NODE_PREFIX,
  CATEGORY_NODE_PREFIX,
} from './pluginTreeModel';
import { usePluginTreeDnd } from './usePluginTreeDnd';
import { DndOverlay } from '@features/dnd/DndOverlay';

export interface PluginTreeProps {
  plugins: PluginSummary[];
  categories: PluginCategory[];
  categoryByPlugin: Record<string, string>;
  categoryOrder: Record<string, string[]>;
  /** 分类 id → 是否展开（缺省展开）。 */
  expanded: Record<string, boolean>;
  selectedPluginId: string | null;
  selectedCategoryId: string | null;
  onSelectPlugin: (pluginId: string) => void;
  onSelectCategory: (categoryId: string) => void;
  onToggleCategory: (categoryId: string) => void;
  onAddPluginToCategory: (categoryId: string) => void;
  onOpenCategoryMenu: (categoryId: string, position: { x: number; y: number }) => void;
  onOpenPluginMenu: (pluginId: string, position: { x: number; y: number }) => void;
  /** 行内按钮与状态文案。 */
  labels: {
    addPluginToCategory: string;
    categoryMenu: string;
    pluginMenu: string;
    defaultCategory: string;
    statusEnabled: string;
    statusStopped: string;
    statusDisabled: string;
    expand: string;
    collapse: string;
  };
}

const STATUS_CLASS: Record<PluginSummary['status'], string> = {
  enabled: 'is-ok',
  stopped: 'is-warn',
  disabled: 'is-off',
};

/**
 * 插件目录模式：与「文件面板 → 文件树」同构。
 *
 * - 顶层分类 = 段头（`.adl-multitree-entry__header`，与工作区文件夹完全同款）；
 * - 嵌套子分类 = 目录行（`FileTree` + `TreeNodeRow`）；
 * - 插件 = 文件行，行首是插件 Logo（对应文件类型图标）。
 *
 * 因此三个面板（文件 / 书签列表 / 插件）共用同一份行样式与交互，
 * 不再各自维护一套树。
 */
export function PluginTree({
  plugins,
  categories,
  categoryByPlugin,
  categoryOrder,
  expanded,
  selectedPluginId,
  selectedCategoryId,
  onSelectPlugin,
  onSelectCategory,
  onToggleCategory,
  onAddPluginToCategory,
  onOpenCategoryMenu,
  onOpenPluginMenu,
  labels,
}: PluginTreeProps) {
  const sections = useMemo(
    () =>
      buildPluginSections({
        categories,
        plugins,
        categoryByPlugin,
        categoryOrder,
        defaultCategoryName: labels.defaultCategory,
        selectedCategoryId,
      }),
    [
      categories,
      plugins,
      categoryByPlugin,
      categoryOrder,
      labels.defaultCategory,
      selectedCategoryId,
    ],
  );

  const pluginById = useMemo(
    () => new Map(plugins.map((plugin) => [plugin.id, plugin])),
    [plugins],
  );
  const dnd = usePluginTreeDnd();

  const statusLabelOf = useCallback(
    (status: PluginSummary['status']) =>
      status === 'enabled'
        ? labels.statusEnabled
        : status === 'stopped'
          ? labels.statusStopped
          : labels.statusDisabled,
    [labels.statusDisabled, labels.statusEnabled, labels.statusStopped],
  );

  const handleOpenFile = useCallback(
    (path: string) => {
      if (path.startsWith(PLUGIN_NODE_PREFIX)) {
        onSelectPlugin(path.slice(PLUGIN_NODE_PREFIX.length));
      }
    },
    [onSelectPlugin],
  );

  const handleToggleNode = useCallback(
    (path: string) => {
      if (path.startsWith(CATEGORY_NODE_PREFIX)) {
        onToggleCategory(path.slice(CATEGORY_NODE_PREFIX.length));
      }
    },
    [onToggleCategory],
  );

  /** 嵌套子分类行被点击：同时选中该分类。 */
  const handleActivateNestedCategory = useCallback(
    (path: string) => {
      if (path.startsWith(CATEGORY_NODE_PREFIX)) {
        onSelectCategory(path.slice(CATEGORY_NODE_PREFIX.length));
      }
    },
    [onSelectCategory],
  );

  const renderCount = useCallback((node: PluginTreeNode) => {
    if (node.nodeType !== 'category') {
      return undefined;
    }
    return node.pluginCount ?? 0;
  }, []);

  /** 嵌套子分类行行末：悬停显示「添加插件 / 分类菜单」；插件行：版本号 + 状态点。 */
  const renderMeta = useCallback(
    (node: PluginTreeNode) => {
      if (node.nodeType === 'category' && node.categoryId) {
        const categoryId = node.categoryId;
        return (
          <span className="adl-plugin-tree__actions">
            <TooltipSimple content={labels.addPluginToCategory} placement="top">
              <button
                type="button"
                className="adl-icon-btn adl-icon-btn--xs"
                aria-label={labels.addPluginToCategory}
                onClick={(event) => {
                  event.stopPropagation();
                  onAddPluginToCategory(categoryId);
                }}
              >
                <IconPlus size={12} decorative />
              </button>
            </TooltipSimple>
            <TooltipSimple content={labels.categoryMenu} placement="top">
              <button
                type="button"
                className="adl-icon-btn adl-icon-btn--xs"
                aria-label={labels.categoryMenu}
                onClick={(event) => {
                  event.stopPropagation();
                  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
                  onOpenCategoryMenu(categoryId, { x: rect.left, y: rect.bottom });
                }}
              >
                <IconMoreVertical size={12} decorative />
              </button>
            </TooltipSimple>
          </span>
        );
      }
      if (node.nodeType === 'plugin' && node.status) {
        return (
          <>
            {node.version ? (
              <span className="adl-plugin-tree__version">v{node.version}</span>
            ) : null}
            <span
              className={`adl-plugin-tree__status ${STATUS_CLASS[node.status]}`}
              role="img"
              title={statusLabelOf(node.status)}
              aria-label={statusLabelOf(node.status)}
            />
          </>
        );
      }
      return undefined;
    },
    [
      labels.addPluginToCategory,
      labels.categoryMenu,
      onAddPluginToCategory,
      onOpenCategoryMenu,
      statusLabelOf,
    ],
  );

  const renderIconBefore = useCallback(
    (node: PluginTreeNode) => {
      if (node.nodeType !== 'plugin' || !node.pluginId) {
        return undefined;
      }
      const plugin = pluginById.get(node.pluginId);
      if (!plugin) {
        return undefined;
      }
      return (
        <span className="adl-plugin-tree__logo">
          <PluginLogo plugin={plugin} />
        </span>
      );
    },
    [pluginById],
  );

  const getNodeClassName = useCallback(
    (node: PluginTreeNode) =>
      node.nodeType === 'category'
        ? 'adl-plugin-tree__node--category'
        : 'adl-plugin-tree__node--plugin',
    [],
  );

  const getNodeTitle = useCallback(
    (node: PluginTreeNode) => {
      if (node.nodeType === 'plugin' && node.pluginId) {
        const plugin = pluginById.get(node.pluginId);
        if (plugin) {
          return `${plugin.name} v${plugin.version} · ${statusLabelOf(plugin.status)}`;
        }
      }
      return node.name;
    },
    [pluginById, statusLabelOf],
  );

  const handleNodeContextMenu = useCallback(
    (event: React.MouseEvent<HTMLDivElement>, node: PluginTreeNode) => {
      if (node.nodeType === 'category' && node.categoryId) {
        onOpenCategoryMenu(node.categoryId, { x: event.clientX, y: event.clientY });
        return;
      }
      if (node.nodeType === 'plugin' && node.pluginId) {
        onOpenPluginMenu(node.pluginId, { x: event.clientX, y: event.clientY });
      }
    },
    [onOpenCategoryMenu, onOpenPluginMenu],
  );

  const getNodeDataAttributes = useCallback((node: PluginTreeNode) => {
    if (node.nodeType === 'category' && node.categoryId) {
      return { 'data-plugin-dnd': `category:${node.categoryId}` };
    }
    if (node.nodeType === 'plugin' && node.pluginId) {
      return { 'data-plugin-dnd': `plugin:${node.pluginId}` };
    }
    return undefined;
  }, []);

  const expandedPathsFor = useCallback(
    (section: PluginSection) => {
      const result: Record<string, boolean> = {};
      const visit = (items: PluginTreeNode[]) => {
        items.forEach((item) => {
          if (item.nodeType === 'category' && item.categoryId) {
            result[item.path] = expanded[item.categoryId] ?? true;
            visit(item.children);
          }
        });
      };
      visit(section.nodes);
      return result;
    },
    [expanded],
  );

  const renderSectionHeader = useCallback(
    (section: PluginSection) => {
      const isExpanded = expanded[section.id] ?? true;
      const isSelected = selectedCategoryId === section.id;
      return (
        <SectionHeader
          label={section.name}
          isExpanded={isExpanded}
          isCurrent={isSelected}
          count={section.pluginCount}
          onToggle={() => onToggleCategory(section.id)}
          onSelect={() => onSelectCategory(section.id)}
          onContextMenu={(event) => {
            event.preventDefault();
            onOpenCategoryMenu(section.id, { x: event.clientX, y: event.clientY });
          }}
          actions={
            <span className="adl-plugin-tree__actions">
              <TooltipSimple content={labels.addPluginToCategory} placement="top">
                <button
                  type="button"
                  className="adl-icon-btn adl-icon-btn--xs"
                  aria-label={labels.addPluginToCategory}
                  onClick={(event) => {
                    event.stopPropagation();
                    onAddPluginToCategory(section.id);
                  }}
                >
                  <IconPlus size={12} decorative />
                </button>
              </TooltipSimple>
              <TooltipSimple content={labels.categoryMenu} placement="top">
                <button
                  type="button"
                  className="adl-icon-btn adl-icon-btn--xs"
                  aria-label={labels.categoryMenu}
                  onClick={(event) => {
                    event.stopPropagation();
                    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
                    onOpenCategoryMenu(section.id, { x: rect.left, y: rect.bottom });
                  }}
                >
                  <IconMoreVertical size={12} decorative />
                </button>
              </TooltipSimple>
            </span>
          }
          expandLabel={labels.expand}
          collapseLabel={labels.collapse}
        />
      );
    },
    [
      expanded,
      labels,
      onAddPluginToCategory,
      onOpenCategoryMenu,
      onSelectCategory,
      onToggleCategory,
      selectedCategoryId,
    ],
  );

  return (
    <div
      className="adl-plugin-tree"
      role="tree"
      aria-label={labels.defaultCategory}
      onPointerDown={dnd.handlers.onPointerDown}
      onClickCapture={dnd.handlers.onClickCapture}
    >
      <CustomScrollArea
        shellClassName="adl-multitree"
        scrollClassName="adl-multitree-scroll"
        scrollbarClassName="adl-multitree-scrollbar"
        thumbClassName="adl-multitree-scrollbar__thumb"
      >
        {sections.map((section) => {
          const isExpanded = expanded[section.id] ?? true;
          return (
            <div
              key={section.id}
              className="adl-multitree-entry"
              data-plugin-dnd={`category:${section.id}`}
            >
              {renderSectionHeader(section)}
              {isExpanded && section.nodes.length > 0 ? (
                <div className="adl-multitree-entry__tree">
                  <FileTree<PluginTreeNode>
                    nodes={section.nodes}
                    selectedFilePath={
                      selectedPluginId ? `${PLUGIN_NODE_PREFIX}${selectedPluginId}` : undefined
                    }
                    expandedPaths={expandedPathsFor(section)}
                    onToggle={handleToggleNode}
                    onOpenFile={handleOpenFile}
                    onActivateDirectory={handleActivateNestedCategory}
                    renderMeta={renderMeta}
                    renderCount={renderCount}
                    renderIconBefore={renderIconBefore}
                    getNodeClassName={getNodeClassName}
                    getNodeTitle={getNodeTitle}
                    getNodeDataAttributes={getNodeDataAttributes}
                    onNodeContextMenu={handleNodeContextMenu}
                    expandLabel={labels.expand}
                    collapseLabel={labels.collapse}
                  />
                </div>
              ) : null}
            </div>
          );
        })}
      </CustomScrollArea>
      <DndOverlay indicator={dnd.indicator} />
    </div>
  );
}
