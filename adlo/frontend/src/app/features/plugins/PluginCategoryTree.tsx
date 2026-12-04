import React from 'react';
import { IconChevronRight, IconChevronDown, IconPlus, IconMoreVertical } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { DEFAULT_PLUGIN_CATEGORY } from '@stores/slices/pluginCategorySlice';
import { DndOverlay } from '@features/dnd/DndOverlay';
import { usePluginTreeDnd } from './usePluginTreeDnd';

/** 树节点：分类或分类下的插件，按渲染顺序扁平化（便于 sticky 头逐行跟随）。 */
interface TreeGroup {
  category: PluginCategory;
  /** 缩进层级（0 = 顶层）。 */
  depth: number;
  plugins: PluginSummary[];
  childGroups: TreeGroup[];
}

interface PluginCategoryTreeProps {
  plugins: PluginSummary[];
  categories: PluginCategory[];
  categoryByPlugin: Record<string, string>;
  /** 分类内插件顺序（票 11）；缺省按登记表顺序。 */
  categoryOrder: Record<string, string[]>;
  expanded: Record<string, boolean>;
  selectedPluginId: string | null;
  /** 选中的分类（票 14：决定「添加插件/新建分类」的归属），高亮显示。 */
  selectedCategoryId: string | null;
  onSelectPlugin: (id: string) => void;
  onSelectCategory: (categoryId: string) => void;
  onToggleCategory: (categoryId: string) => void;
  /** 悬停分类尾部的「添加插件」入口（归属规则见票 14）。 */
  onAddPluginToCategory: (categoryId: string) => void;
  /** 分类右键菜单入口（删除等动作见票 14/16）。 */
  onOpenCategoryMenu: (categoryId: string, position: { x: number; y: number }) => void;
  /** 插件行右键菜单入口（启用/停止/禁用/重新确认/卸载，票 15）。 */
  onOpenPluginMenu: (pluginId: string, position: { x: number; y: number }) => void;
}

/**
 * 目录模式树（票 10）：默认分类 + 用户顶部分类 + 嵌套子目录 + 各分类下的插件。
 *
 * 吸顶用 `position: sticky`：每个分类头（`.adl-plugin-tree__head`）粘在滚动容器顶端，
 * 嵌套分类头下移一个分类头高度（`top` 逐层累加），与原型 `a-tree-head` 规则一致；
 * 分类内容全部滚出时其分类头随之离开视口，实现「滚出即消失」。
 */
export function PluginCategoryTree(props: PluginCategoryTreeProps) {
  const { t } = useTCopy();
  const dnd = usePluginTreeDnd();
  const isExpanded = (id: string) => props.expanded[id] ?? true;

  // 默认分类固定存在且在最前；用户分类按数组顺序。
  const allCategories: PluginCategory[] = [
    { id: DEFAULT_PLUGIN_CATEGORY, name: t.pluginDefaultCategory, parent: null },
    ...props.categories,
  ];
  const knownCategoryIds = new Set(allCategories.map((category) => category.id));

  // 归属映射：缺省或指向已不存在的分类都回落到默认分类（避免插件凭空消失）。
  const categoryOf = (pluginId: string) => {
    const assigned = props.categoryByPlugin[pluginId] ?? DEFAULT_PLUGIN_CATEGORY;
    return knownCategoryIds.has(assigned) ? assigned : DEFAULT_PLUGIN_CATEGORY;
  };

  const pluginsOf = (categoryId: string) => {
    const members = props.plugins.filter((plugin) => categoryOf(plugin.id) === categoryId);
    // 按分类内显式顺序排序；未列入的插件按登记表顺序排在后面（票 11）。
    const order = props.categoryOrder[categoryId] ?? [];
    if (order.length === 0) {
      return members;
    }
    const rank = new Map(order.map((id, index) => [id, index]));
    return [...members].sort((a, b) => {
      const ai = rank.get(a.id) ?? Number.MAX_SAFE_INTEGER;
      const bi = rank.get(b.id) ?? Number.MAX_SAFE_INTEGER;
      return ai - bi;
    });
  };

  // 构造分类组（含嵌套）。默认分类始终渲染（即便为空，它是导入的兜底归属）；
  // 用户分类只在「自身或子孙分类有插件」时渲染，避免空分类噪音。
  // 防御损坏数据：自环 / 重复访问跳过（否则无限递归）；父分类不存在的孤立分类提升为顶层。
  const buildGroups = (
    parent: string | null,
    depth: number,
    visited: ReadonlySet<string>,
  ): TreeGroup[] => {
    const members = allCategories.filter((category) =>
      parent === null
        ? category.parent === null ||
          (category.parent !== null && !allCategories.some((entry) => entry.id === category.parent))
        : category.parent === parent,
    );
    return members
      .filter((category) => !visited.has(category.id) && category.id !== parent)
      .map((category) => {
        const nextVisited = new Set(visited);
        nextVisited.add(category.id);
        const childGroups = buildGroups(category.id, depth + 1, nextVisited);
        const plugins = pluginsOf(category.id);
        return { category, depth, plugins, childGroups };
      })
      .filter(
        (group) =>
          group.category.id === DEFAULT_PLUGIN_CATEGORY ||
          // 票 14：选中的空分类、以及它下面新建的子目录也要可见（不因无插件被隐藏）。
          group.category.id === props.selectedCategoryId ||
          group.childGroups.length > 0 ||
          group.plugins.length > 0,
      );
  };

  const topGroups = buildGroups(null, 0, new Set());

  if (topGroups.length === 0) {
    return null;
  }

  const renderGroup = (group: TreeGroup): React.ReactNode => {
    const open = isExpanded(group.category.id);
    const childCount = group.plugins.length;
    return (
      <div className="adl-plugin-tree__group" key={group.category.id}>
        <div
          className={`adl-plugin-tree__head${group.category.id === props.selectedCategoryId ? ' is-selected' : ''}`}
          data-depth={group.depth}
          data-plugin-dnd={`category:${group.category.id}`}
          // 原型规则：顶层吸顶在 0，所有嵌套分类头统一下移一个分类头高度（26px），
          // 不随层级累加，保证「滚出即离开视口」而非深层分类钉在很下方。
          style={{ top: `${group.depth === 0 ? 0 : 26}px`, paddingLeft: 8 + group.depth * 14 }}
          onClick={() => props.onSelectCategory(group.category.id)}
          onContextMenu={(event) => {
            event.preventDefault();
            props.onOpenCategoryMenu(group.category.id, { x: event.clientX, y: event.clientY });
          }}
          role="treeitem"
          tabIndex={0}
          aria-selected={group.category.id === props.selectedCategoryId}
          aria-expanded={open}
          aria-label={group.category.name}
          onKeyDown={(event) => {
            // 键盘可达（票 14）：Enter/Space 选中分类，与指针单击等价。
            if (event.key === 'Enter' || event.key === ' ') {
              event.preventDefault();
              props.onSelectCategory(group.category.id);
            }
          }}
        >
          <button
            type="button"
            className="adl-plugin-tree__chevron"
            aria-label={open ? t.pluginCategoryCollapse : t.pluginCategoryExpand}
            onClick={(event) => {
              event.stopPropagation();
              props.onToggleCategory(group.category.id);
            }}
          >
            {open ? (
              <IconChevronDown size={12} decorative />
            ) : (
              <IconChevronRight size={12} decorative />
            )}
          </button>
          <span className="adl-plugin-tree__name">{group.category.name}</span>
          <span className="adl-plugin-tree__count">{childCount}</span>
          <span className="adl-plugin-tree__hover">
            <TooltipSimple content={t.pluginAddPluginToCategory} placement="top">
              <button
                type="button"
                className="adl-plugin-tree__mini"
                aria-label={t.pluginAddPluginToCategory}
                onClick={(event) => {
                  event.stopPropagation();
                  props.onAddPluginToCategory(group.category.id);
                }}
              >
                <IconPlus size={12} decorative />
              </button>
            </TooltipSimple>
            <TooltipSimple content={t.pluginCategoryMenu} placement="top">
              <button
                type="button"
                className="adl-plugin-tree__mini"
                aria-label={t.pluginCategoryMenu}
                onClick={(event) => {
                  event.stopPropagation();
                  const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
                  props.onOpenCategoryMenu(group.category.id, {
                    x: rect.left,
                    y: rect.bottom,
                  });
                }}
              >
                <IconMoreVertical size={12} decorative />
              </button>
            </TooltipSimple>
          </span>
        </div>

        {open ? (
          <div className="adl-plugin-tree__children" role="group">
            {group.plugins.map((plugin) => {
              const statusLabel =
                plugin.status === 'enabled'
                  ? t.pluginStatusEnabled
                  : plugin.status === 'stopped'
                    ? t.pluginStatusStopped
                    : t.pluginStatusDisabled;
              return (
                <button
                  key={plugin.id}
                  type="button"
                  className={`adl-plugin-tree__plugin${plugin.id === props.selectedPluginId ? ' is-selected' : ''}`}
                  data-plugin-dnd={`plugin:${plugin.id}`}
                  style={{ paddingLeft: 20 + group.depth * 12 }}
                  aria-pressed={plugin.id === props.selectedPluginId}
                  aria-label={plugin.name}
                  title={`${plugin.name} v${plugin.version} · ${statusLabel}`}
                  onClick={() => props.onSelectPlugin(plugin.id)}
                  onContextMenu={(event) => {
                    // 插件行右键：与列表模式同款生命周期菜单（票 15）。
                    event.preventDefault();
                    props.onOpenPluginMenu(plugin.id, { x: event.clientX, y: event.clientY });
                  }}
                >
                  <span className="adl-plugin-tree__plugin-name">{plugin.name}</span>
                  <span className="adl-plugin-tree__plugin-version">v{plugin.version}</span>
                </button>
              );
            })}
            {group.childGroups.map(renderGroup)}
          </div>
        ) : null}
      </div>
    );
  };

  return (
    <div
      className="adl-plugin-tree"
      role="tree"
      aria-label={t.pluginModeTree}
      onPointerDown={dnd.handlers.onPointerDown}
      onClickCapture={dnd.handlers.onClickCapture}
    >
      {topGroups.map(renderGroup)}
      {/* 落点指示必须经 portal 到 body（右侧面板容器有 transform，见 ADR 0025）；禁用态由光标表达。 */}
      <DndOverlay indicator={dnd.indicator} />
    </div>
  );
}
