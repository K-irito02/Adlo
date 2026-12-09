import React, { useCallback, useMemo } from 'react';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { IconMoreVertical } from '@icons';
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
  /** 已卸载的内置插件（墓碑）：固定挂在默认分类下，状态点灰、不可拖拽。 */
  removedBuiltins: { id: string; name: string; version: string }[];
  selectedPluginId: string | null;
  selectedCategoryId: string | null;
  onSelectPlugin: (pluginId: string) => void;
  onSelectCategory: (categoryId: string | null) => void;
  onToggleCategory: (categoryId: string) => void;
  onOpenCategoryMenu: (categoryId: string, position: { x: number; y: number }) => void;
  onOpenPluginMenu: (pluginId: string, position: { x: number; y: number }) => void;
  /** 行内按钮与状态文案。 */
  labels: {
    categoryMenu: string;
    pluginMenu: string;
    defaultCategory: string;
    /** 整棵树的无障碍名（模式名，不是某个分类名）。 */
    treeLabel: string;
    statusEnabled: string;
    statusStopped: string;
    statusDisabled: string;
    /** 已卸载的内置插件（墓碑）状态点文案。 */
    statusRemoved: string;
    expand: string;
    collapse: string;
  };
  /** 展开后的空分类里显示的一句提示（追加在分类内部，而不是树顶部）。 */
  emptyHint?: string;
}

const STATUS_CLASS: Record<PluginSummary['status'], string> = {
  enabled: 'is-ok',
  stopped: 'is-warn',
  disabled: 'is-off',
};

/** 命中这些祖先的任何点击都不算「点空白」：行 / 段头 / 滚动条 / 菜单按钮。 */
const HIT_SELECTORS =
  '.adl-multitree-entry__header, .adl-tree-node, .adl-multitree-scrollbar, button, [role="button"]';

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
  onOpenCategoryMenu,
  onOpenPluginMenu,
  labels,
  removedBuiltins,
  emptyHint,
}: PluginTreeProps) {
  const sections = useMemo(
    () =>
      buildPluginSections({
        categories,
        plugins,
        categoryByPlugin,
        categoryOrder,
        defaultCategoryName: labels.defaultCategory,
        removedBuiltins,
      }),
    [categories, plugins, categoryByPlugin, categoryOrder, labels.defaultCategory, removedBuiltins],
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

  /**
   * 插件行行末：状态点常驻，悬停或键盘聚焦时让位给「更多操作」。
   *
   * 分类行的「添加插件 / 分类操作」按钮已移到段落头与嵌套目录行的悬停动作里，
   * 这里不再重复（见 `SectionHeader` / `renderCount`）。
   */
  const renderMeta = useCallback(
    (node: PluginTreeNode) => {
      if (node.nodeType === 'category' && node.categoryId) {
        const categoryId = node.categoryId;
        return (
          <span className="adl-plugin-tree__category-actions adl-plugin-tree__actions">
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
      if (node.nodeType !== 'plugin') {
        return undefined;
      }
      // 已卸载的内置插件：中性灰点 + 「已卸载」文案，且不提供「更多操作」
      //（生命周期菜单对墓碑没有意义，恢复入口在主内容区）。
      if (node.removed) {
        return (
          <span className="adl-plugin-tree__slot">
            <span
              className="adl-plugin-tree__status is-removed"
              role="img"
              title={labels.statusRemoved}
              aria-label={labels.statusRemoved}
            />
          </span>
        );
      }
      if (!node.status) {
        return undefined;
      }
      const statusLabel = statusLabelOf(node.status);
      const pluginId = node.pluginId;
      const openMenu = (event: React.MouseEvent<HTMLElement>) => {
        event.stopPropagation();
        const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
        if (pluginId) {
          onOpenPluginMenu(pluginId, { x: rect.left, y: rect.bottom });
        }
      };
      // 状态点与「更多操作」共用同一个 18px 行末槽：静止时点常驻，悬停时点淡出、
      // 按钮出现；按钮右缘按分类行动作线对齐（比与计数同线的状态点外移一个
      // token 差值），出现时不占额外布局宽度。
      return (
        <span className="adl-plugin-tree__slot">
          <span
            className={`adl-plugin-tree__status ${STATUS_CLASS[node.status]}`}
            role="img"
            title={statusLabel}
            aria-label={statusLabel}
          />
          <span className="adl-plugin-tree__actions">
            <TooltipSimple content={labels.pluginMenu} placement="top">
              <button
                type="button"
                className="adl-icon-btn adl-icon-btn--xs"
                aria-label={labels.pluginMenu}
                onClick={openMenu}
              >
                <IconMoreVertical size={12} decorative />
              </button>
            </TooltipSimple>
          </span>
        </span>
      );
    },
    [
      labels.categoryMenu,
      labels.pluginMenu,
      labels.statusRemoved,
      onOpenCategoryMenu,
      onOpenPluginMenu,
      statusLabelOf,
    ],
  );

  const renderIconBefore = useCallback(
    (node: PluginTreeNode) => {
      if (node.nodeType !== 'plugin' || !node.pluginId) {
        return undefined;
      }
      // 墓碑不在登记表里，用内置目录那一行构造最小插件对象给 Logo 兜底图标用。
      if (node.removed) {
        const entry = removedBuiltins.find((item) => item.id === node.pluginId);
        if (!entry) {
          return undefined;
        }
        return (
          <span className="adl-plugin-tree__logo">
            <PluginLogo
              plugin={
                {
                  id: entry.id,
                  name: entry.name,
                  version: entry.version,
                  icon: null,
                } as PluginSummary
              }
            />
          </span>
        );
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
    [pluginById, removedBuiltins],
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
      if (node.removed) {
        return `${node.name} v${node.version ?? ''} · ${labels.statusRemoved}`;
      }
      if (node.nodeType === 'plugin' && node.pluginId) {
        const plugin = pluginById.get(node.pluginId);
        if (plugin) {
          return `${plugin.name} v${plugin.version} · ${statusLabelOf(plugin.status)}`;
        }
      }
      return node.name;
    },
    [labels.statusRemoved, pluginById, statusLabelOf],
  );

  const handleNodeContextMenu = useCallback(
    (event: React.MouseEvent<HTMLDivElement>, node: PluginTreeNode) => {
      if (node.nodeType === 'category' && node.categoryId) {
        onOpenCategoryMenu(node.categoryId, { x: event.clientX, y: event.clientY });
        return;
      }
      // 墓碑（已卸载的内置插件）没有任何生命周期操作：不弹菜单。它不在登记表里，
      // 菜单项集合会是空的，弹出的就只是一张「残缺的空卡片」（用户反馈）。
      if (node.removed) {
        return;
      }
      if (node.nodeType === 'plugin' && node.pluginId) {
        onOpenPluginMenu(node.pluginId, { x: event.clientX, y: event.clientY });
      }
    },
    [onOpenCategoryMenu, onOpenPluginMenu],
  );

  /** 一段内节点的公共属性（拖拽语义）。 */
  const getNodeDataAttributes = useCallback((node: PluginTreeNode) => {
    // 已卸载的内置插件不打拖拽锚点：它固定回默认分类，不该被拖进别的目录。
    if (node.nodeType === 'category' && node.categoryId) {
      return { 'data-plugin-dnd': `category:${node.categoryId}` };
    }
    if (node.nodeType === 'plugin' && node.pluginId && !node.removed) {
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
      return (
        <SectionHeader
          label={section.name}
          isExpanded={isExpanded}
          count={section.pluginCount}
          onToggle={() => onToggleCategory(section.id)}
          onSelect={() => onSelectCategory(section.id)}
          dataPluginDnd={`category:${section.id}`}
          onContextMenu={(event) => {
            event.preventDefault();
            onOpenCategoryMenu(section.id, { x: event.clientX, y: event.clientY });
          }}
          actions={
            <span className="adl-plugin-tree__actions">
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
      labels.categoryMenu,
      labels.collapse,
      labels.expand,
      onOpenCategoryMenu,
      onSelectCategory,
      onToggleCategory,
    ],
  );

  /**
   * 点击树内空白处取消分类选中。
   *
   * 只有「点击目标确实是空白容器」时才清空：行、段头、滚动条都放过，
   * 否则点分类本身会被这个 handler 立刻撤销（事件从子节点冒泡上来）。
   * 有选中态才能表达「接下来建到哪」，清空后新建分类回到顶层。
   */
  const handleTreeClick = useCallback(
    (event: React.MouseEvent<HTMLDivElement>) => {
      if (!selectedCategoryId) {
        return;
      }
      const target = event.target as HTMLElement | null;
      if (!target || target.closest(HIT_SELECTORS)) {
        return;
      }
      onSelectCategory(null);
    },
    [onSelectCategory, selectedCategoryId],
  );

  return (
    <div
      className="adl-plugin-tree"
      /* 外层只是分组容器：每个段内的 `FileTree` 自己渲染 `role="tree"`，
       * 外层再声明 tree 会形成 tree 套 tree。名称也不该用某个分类名。 */
      role="group"
      aria-label={labels.treeLabel}
      onClick={handleTreeClick}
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
          // 选中分类 = 文件面板的「当前工作区」：`.is-current` 挂在段包装上，
          // 直接复用 file-tree-browser.css 那组「灰色底 + 左侧 3px 指示竖线」规则。
          const isSelected = selectedCategoryId === section.id;
          return (
            <div
              key={section.id}
              className={`adl-multitree-entry${isSelected ? ' is-current' : ''}`}
            >
              {/* 拖拽语义只挂在段头与行上，**不挂段包装**：挂在包装上时
                  `closest('[data-plugin-dnd]')` 会让段内每一处空白（含行间缝）
                  都命中「整个分类」，于是想插到某行前后时永远被解析成「放入该分类」。
                  树外空白仍靠「找不到目标行」走恢复顶层分支。 */}
              {renderSectionHeader(section)}
              {isExpanded ? (
                section.nodes.length > 0 ? (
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
                ) : emptyHint ? (
                  /* 空分类提示挂在**该分类内部**（折叠起来时一同隐藏）：
                     放在树顶部会让用户误以为整个目录都是空的。 */
                  <p className="adl-empty-hint adl-plugin-tree__empty-hint">{emptyHint}</p>
                ) : null
              ) : null}
            </div>
          );
        })}
      </CustomScrollArea>
      <DndOverlay indicator={dnd.indicator} />
    </div>
  );
}
