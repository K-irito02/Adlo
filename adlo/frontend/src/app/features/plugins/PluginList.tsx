import React, { useCallback, useMemo } from 'react';
import { IconMoreVertical } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { FlatEntryList, type FlatEntry } from '@features/tree/FlatEntryList';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { categoryPath } from './pluginCategoryPath';
import { PluginLogo } from './pluginLogo';

export interface PluginListProps {
  plugins: PluginSummary[];
  categories: PluginCategory[];
  categoryByPlugin: Record<string, string>;
  selectedPluginId: string | null;
  onSelectPlugin: (id: string) => void;
  /** 行末「更多操作」入口（生命周期菜单，与目录模式同源）。 */
  onOpenPluginMenu: (pluginId: string, position: { x: number; y: number }) => void;
  /**
   * 是否按分类插分组分隔行。
   *
   * 模式决定：列表模式按分类分组（与目录模式的段顺序一致，两模式切换时条目位置不跳变）；
   * 搜索模式不分组（结果按筛选/查询自然排序）。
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

    // 分组：按分类路径分组，组间插分隔行（与书签列表「子目录」分隔同款）。
    const groups = new Map<string, PluginSummary[]>();
    for (const plugin of plugins) {
      const path = categoryPath(categories, categoryByPlugin, plugin.id, labels.defaultCategory);
      const bucket = groups.get(path);
      if (bucket) {
        bucket.push(plugin);
      } else {
        groups.set(path, [plugin]);
      }
    }
    const result: FlatEntry<PluginSummary>[] = [];
    for (const [path, group] of groups) {
      result.push({ kind: 'separator', key: `sep:${path}`, label: path });
      result.push(...rowsOf(group));
    }
    return result;
  }, [
    plugins,
    categories,
    categoryByPlugin,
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
