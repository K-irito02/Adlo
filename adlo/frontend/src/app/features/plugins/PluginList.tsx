import React, { useCallback, useMemo } from 'react';
import { IconMoreVertical } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { FlatEntryList, type FlatEntry } from '@features/tree/FlatEntryList';
import type { PluginSummary } from '@shared/ipc/plugin';
import { DEFAULT_PLUGIN_CATEGORY, type PluginCategory } from '@stores/slices/pluginCategorySlice';
import { siblingKeysFor } from '@stores/slices/pluginCategoryOrder';
import { categoryPath } from './pluginCategoryPath';
import { PluginLogo } from './pluginLogo';

export interface PluginListProps {
  plugins: PluginSummary[];
  categories: PluginCategory[];
  categoryByPlugin: Record<string, string>;
  /**
   * 同级顺序（`category:<id>` / `plugin:<id>` 混合键）。
   *
   * 列表模式的**组序**由分类树派生（默认分类在前、子目录按同级序列），**组内行序**
   * 也按同一份 `siblingKeysFor`，因此与目录模式切换时不跳位；不传则按下同级缺省序。
   */
  categoryOrder?: Record<string, string[]>;
  selectedPluginId: string | null;
  onSelectPlugin: (id: string) => void;
  /** 行末「更多操作」入口（生命周期菜单，与目录模式同源）。 */
  onOpenPluginMenu: (pluginId: string, position: { x: number; y: number }) => void;
  /**
   * 是否按分类插分组分隔行。
   *
   * 模式决定：列表模式按分类分组（组序来自分类树、组内行序来自同级序列，与目录模式
   * 同源，切换时不跳位）；搜索模式不分组（结果按筛选/查询自然排序）。
   */
  groupByCategory: boolean;
  labels: {
    defaultCategory: string;
    statusEnabled: string;
    statusStopped: string;
    statusDisabled: string;
    moreActions: string;
    listLabel: string;
    /** 插件是否已完成授权确认（行无障碍名里明示）。 */
    consentGranted: string;
    consentPending: string;
  };
}

const STATUS_CLASS: Record<PluginSummary['status'], string> = {
  enabled: 'is-ok',
  stopped: 'is-warn',
  disabled: 'is-off',
};

/**
 * 插件列表模式：与「浏览器面板 → 书签列表」同构。
 *
 * 行结构来自通用 `FlatEntryList`（80 行/页窗口化）：插件 Logo 对应书签的站点图标， // glossary-allow: 说明两侧图标位置对应关系
 * 名称 + 分类路径对应书签名称，行末状态点对应标签页状态。
 */
export function PluginList({
  plugins,
  categories,
  categoryByPlugin,
  categoryOrder,
  selectedPluginId,
  onSelectPlugin,
  onOpenPluginMenu,
  groupByCategory,
  labels,
}: PluginListProps) {
  const statusLabelOf = useCallback(
    (status: PluginSummary['status']) =>
      status === 'enabled'
        ? labels.statusEnabled
        : status === 'stopped'
          ? labels.statusStopped
          : labels.statusDisabled,
    [labels.statusDisabled, labels.statusEnabled, labels.statusStopped],
  );

  const entries = useMemo<FlatEntry<PluginSummary>[]>(() => {
    const rowsOf = (list: PluginSummary[]): FlatEntry<PluginSummary>[] =>
      list.map((plugin) => {
        const path = categoryPath(categories, categoryByPlugin, plugin.id, labels.defaultCategory);
        return {
          kind: 'row' as const,
          key: plugin.id,
          icon: (
            <span className="adl-plugin-list__logo">
              <PluginLogo plugin={plugin} />
            </span>
          ),
          label: plugin.name,
          ariaLabel: `${plugin.name} · ${path} · ${statusLabelOf(plugin.status)} · ${
            plugin.consented ? labels.consentGranted : labels.consentPending
          }`,
          title: `${plugin.name} · ${path} · ${statusLabelOf(plugin.status)}`,
          trailing: (
            // 状态点与「更多操作」共用同一个行末槽：静止时点常驻，悬停时点淡出、
            // 按钮出现在**同一位置**（按钮绝对定位，不占额外宽度，右侧不再留空档）。
            <span className="adl-plugin-list__slot">
              <span
                className={`adl-plugin-list__status ${STATUS_CLASS[plugin.status]}`}
                role="img"
                title={statusLabelOf(plugin.status)}
                aria-label={statusLabelOf(plugin.status)}
              />
              <span className="adl-plugin-list__hover">
                <TooltipSimple content={labels.moreActions} placement="top">
                  <button
                    type="button"
                    className="adl-icon-btn adl-icon-btn--xs"
                    aria-label={labels.moreActions}
                    onClick={(event) => {
                      event.stopPropagation();
                      const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
                      onOpenPluginMenu(plugin.id, { x: rect.right + 4, y: rect.top });
                    }}
                  >
                    <IconMoreVertical size={12} decorative />
                  </button>
                </TooltipSimple>
              </span>
            </span>
          ),
          source: plugin,
        };
      });

    if (!groupByCategory) {
      return rowsOf(plugins);
    }

    // 分组：按分类分组，组间插分隔行（与书签列表「子目录」分隔同款）。
    //
    // 组序与组内行序都从同一份「分类树 + 同级序列」派生（与目录模式同源）：
    // 只在登记表顺序上分组的话，用户拖过顺序后切模式条目会跳位，嵌套子目录
    // 的组序也会与目录模式不一致。
    const moveState = {
      pluginCategories: categories,
      pluginCategoryByPlugin: categoryByPlugin,
      pluginCategoryOrder: categoryOrder ?? {},
      pluginIds: plugins.map((plugin) => plugin.id),
    };
    // 与 `buildPluginTree` 相同：默认分类固定在最前，父级缺失的孤立分类提升为顶层。
    const allCategoryIds = new Set<string>([
      DEFAULT_PLUGIN_CATEGORY,
      ...categories.map((category) => category.id),
    ]);
    const resolveCategoryOf = (pluginId: string): string => {
      const assigned = categoryByPlugin[pluginId] ?? DEFAULT_PLUGIN_CATEGORY;
      return allCategoryIds.has(assigned) ? assigned : DEFAULT_PLUGIN_CATEGORY;
    };
    // 分类的深度优先次序：顶层按分类表顺序，子级按同级序列（子目录在前）。
    const orderedCategoryIds: string[] = [];
    const visitedCategory = new Set<string>();
    const visitCategory = (categoryId: string) => {
      if (visitedCategory.has(categoryId)) {
        return;
      }
      visitedCategory.add(categoryId);
      orderedCategoryIds.push(categoryId);
      for (const key of siblingKeysFor(moveState, categoryId)) {
        if (key.startsWith('category:')) {
          visitCategory(key.slice('category:'.length));
        }
      }
    };
    visitCategory(DEFAULT_PLUGIN_CATEGORY);
    for (const category of categories) {
      if (category.parent === null || !allCategoryIds.has(category.parent)) {
        visitCategory(category.id);
      }
    }

    const result: FlatEntry<PluginSummary>[] = [];
    for (const categoryId of orderedCategoryIds) {
      const members = plugins.filter((plugin) => resolveCategoryOf(plugin.id) === categoryId);
      if (members.length === 0) {
        continue;
      }
      // 组内行序：按该分类的同级序列里插件键的次序；不在序列里的追加在后。
      const rank = new Map(
        siblingKeysFor(moveState, categoryId)
          .filter((key) => key.startsWith('plugin:'))
          .map((key, index) => [key.slice('plugin:'.length), index] as const),
      );
      const ordered = [...members].sort(
        (left, right) =>
          (rank.get(left.id) ?? Number.MAX_SAFE_INTEGER) -
          (rank.get(right.id) ?? Number.MAX_SAFE_INTEGER),
      );
      const path = categoryPath(
        categories,
        categoryByPlugin,
        ordered[0].id,
        labels.defaultCategory,
      );
      // key 用分类 id 而不是展示路径：同名兄弟分类 / 不同层的同名路径会撞 key。
      result.push({ kind: 'separator', key: `sep:${categoryId}`, label: path });
      result.push(...rowsOf(ordered));
    }
    return result;
  }, [
    plugins,
    categories,
    categoryByPlugin,
    categoryOrder,
    groupByCategory,
    labels.defaultCategory,
    labels.moreActions,
    labels.consentGranted,
    labels.consentPending,
    onOpenPluginMenu,
    statusLabelOf,
  ]);

  const handleActivate = useCallback(
    (entry: FlatEntry<PluginSummary>) => {
      if (entry.kind === 'row') {
        onSelectPlugin(entry.source.id);
      }
    },
    [onSelectPlugin],
  );

  const handleContextMenu = useCallback(
    (entry: FlatEntry<PluginSummary>, position: { x: number; y: number }) => {
      if (entry.kind === 'row') {
        onOpenPluginMenu(entry.source.id, position);
      }
    },
    [onOpenPluginMenu],
  );

  return (
    <FlatEntryList<PluginSummary>
      entries={entries}
      selectedKey={selectedPluginId}
      onActivate={handleActivate}
      onContextMenu={handleContextMenu}
      ariaLabel={labels.listLabel}
      baseClassName="adl-plugin-flat"
      rootClassName="adl-plugin-flat"
      rowClassName="adl-plugin-flat__row"
      separatorClassName="adl-plugin-flat-separator"
      sepLineLeftClassName="adl-plugin-flat-sep-line--left"
      sepLineRightClassName="adl-plugin-flat-sep-line--right"
      sepTextClassName="adl-plugin-flat-sep-text"
      sentinelClassName="adl-plugin-flat-sentinel"
    />
  );
}
