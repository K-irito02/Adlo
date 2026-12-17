import React, { useCallback, useMemo } from 'react';
import { IconMoreVertical } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { CustomScrollArea } from '@features/file-tree/CustomScrollArea';
import { FlatEntryList, type FlatEntry } from '@features/tree/FlatEntryList';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import {
  buildPluginListGroups,
  pluginCategoryPath,
  pluginStatusPresentation,
  removedBuiltinDisplay,
  type PluginStatusLabels,
  type RemovedBuiltinEntry,
} from './pluginTreeModel';
import { PluginLogo } from './pluginLogo';

/** 列表行只需要 id 做选中 / 菜单定位，并记录是否为墓碑行（不提供生命周期菜单）。 */
interface PluginRowSource {
  id: string;
  removed: boolean;
}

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
  /**
   * 已卸载的内置插件（墓碑）：与目录模式一致，固定挂在默认分类下。
   *
   * 它们不在 `plugins` 里（登记表已删行），所以单独成行；行内不可拖拽、没有
   * 「更多操作」，只作为「回到该插件查看恢复入口」的入口。
   */
  removedBuiltins?: RemovedBuiltinEntry[];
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
  /** 一条插件都没有时独占列表滚动区的空态提示（水平与垂直居中）。 */
  emptyHint?: string;
  labels: {
    defaultCategory: string;
    statusEnabled: string;
    statusStopped: string;
    statusDisabled: string;
    /** 已卸载的内置插件（墓碑）状态文案。 */
    statusRemoved: string;
    moreActions: string;
    listLabel: string;
    /** 插件是否已完成授权确认（行无障碍名里明示）。 */
    consentGranted: string;
    consentPending: string;
  };
}

/**
 * 插件列表模式：与「浏览器面板 → 书签列表」同构。
 *
 * 行结构来自通用 `FlatEntryList`（80 行/页窗口化）：插件 Logo 对应书签的站点图标， // glossary-allow: 说明两侧图标位置对应关系
 * 名称 + 分类路径对应书签名称，行末状态点对应标签页状态。
 *
 * 滚动走 `CustomScrollArea`（与目录模式、文件树同一根 3px 滚动条）：列表自己滚、
 * 筛选区常驻，导航列外层不再承担滚动。
 */
export function PluginList({
  plugins,
  categories,
  categoryByPlugin,
  categoryOrder,
  removedBuiltins,
  selectedPluginId,
  onSelectPlugin,
  onOpenPluginMenu,
  groupByCategory,
  emptyHint,
  labels,
}: PluginListProps) {
  const statusLabels = useMemo<PluginStatusLabels>(
    () => ({
      statusEnabled: labels.statusEnabled,
      statusStopped: labels.statusStopped,
      statusDisabled: labels.statusDisabled,
      statusRemoved: labels.statusRemoved,
    }),
    [labels.statusDisabled, labels.statusEnabled, labels.statusRemoved, labels.statusStopped],
  );

  const entries = useMemo<FlatEntry<PluginRowSource>[]>(() => {
    const rowOf = (plugin: PluginSummary): FlatEntry<PluginRowSource> => {
      const path = pluginCategoryPath(
        categories,
        categoryByPlugin,
        plugin.id,
        labels.defaultCategory,
      );
      const status = pluginStatusPresentation(plugin.status, statusLabels);
      return {
        kind: 'row' as const,
        key: plugin.id,
        icon: (
          <span className="adl-plugin-list__logo">
            <PluginLogo plugin={plugin} />
          </span>
        ),
        label: plugin.name,
        ariaLabel: `${plugin.name} · ${path} · ${status.label} · ${
          plugin.consented ? labels.consentGranted : labels.consentPending
        }`,
        title: `${plugin.name} · ${path} · ${status.label}`,
        trailing: (
          // 状态点与「更多操作」共用同一块 18px 行末槽：静止时点常驻，悬停时点淡出、
          // 按钮出现；按钮右缘按分类行动作线对齐（比与计数同线的状态点外移
          // 一个 token 差值），出现时不占额外布局宽度。
          <span className="adl-plugin-list__slot">
            <span
              className={`adl-plugin-list__status ${status.tone}`}
              role="img"
              title={status.label}
              aria-label={status.label}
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
        source: { id: plugin.id, removed: false },
      };
    };

    /** 墓碑行：中性灰点、无「更多操作」（生命周期菜单对已卸载插件没有意义）。 */
    const removedRowOf = (entry: RemovedBuiltinEntry): FlatEntry<PluginRowSource> => {
      const display = removedBuiltinDisplay(entry);
      const status = pluginStatusPresentation('removed', statusLabels);
      return {
        kind: 'row' as const,
        key: display.id,
        icon: (
          <span className="adl-plugin-list__logo adl-plugin-list__logo--removed">
            <PluginLogo plugin={display.logo} />
          </span>
        ),
        label: display.name,
        ariaLabel: `${display.name} · ${labels.defaultCategory} · ${status.label}`,
        title: `${display.name} · ${labels.defaultCategory} · ${status.label}`,
        trailing: (
          <span className="adl-plugin-list__slot">
            <span
              className={`adl-plugin-list__status ${status.tone}`}
              role="img"
              title={status.label}
              aria-label={status.label}
            />
          </span>
        ),
        source: { id: display.id, removed: true },
      };
    };

    if (!groupByCategory) {
      return plugins.map(rowOf);
    }

    // 分组：组序 / 组内行序 / 墓碑归属都来自共享视图模型（与目录模式同源）。
    // 列表跳过空组由 includeEmptyGroups: false 显式表达。
    return buildPluginListGroups({
      categories,
      plugins,
      categoryByPlugin,
      categoryOrder,
      removedBuiltins,
      defaultCategoryName: labels.defaultCategory,
      includeEmptyGroups: false,
    }).flatMap((group) => [
      // key 用分类 id 而不是展示路径：同名兄弟分类 / 不同层的同名路径会撞 key。
      {
        kind: 'separator' as const,
        key: `sep:${group.categoryId}`,
        label: group.path,
      },
      ...group.plugins.map(rowOf),
      ...group.removedBuiltins.map(removedRowOf),
    ]);
  }, [
    plugins,
    categories,
    categoryByPlugin,
    categoryOrder,
    removedBuiltins,
    groupByCategory,
    labels.defaultCategory,
    labels.moreActions,
    labels.consentGranted,
    labels.consentPending,
    onOpenPluginMenu,
    statusLabels,
  ]);

  const handleActivate = useCallback(
    (entry: FlatEntry<PluginRowSource>) => {
      if (entry.kind === 'row') {
        onSelectPlugin(entry.source.id);
      }
    },
    [onSelectPlugin],
  );

  const handleContextMenu = useCallback(
    (entry: FlatEntry<PluginRowSource>, position: { x: number; y: number }) => {
      // `FlatEntryList` 只对数据行绑定 contextmenu，但类型上 `source` 对分隔行是可选的，
      // 这里仍显式收窄（不为运行时分支，只为类型安全）。
      if (entry.kind !== 'row' || entry.source.removed) {
        return;
      }
      // 墓碑行不提供生命周期菜单：恢复入口在插件主区。
      onOpenPluginMenu(entry.source.id, position);
    },
    [onOpenPluginMenu],
  );

  return (
    <CustomScrollArea
      shellClassName="adl-multitree"
      scrollClassName="adl-multitree-scroll"
      scrollbarClassName="adl-multitree-scrollbar"
      thumbClassName="adl-multitree-scrollbar__thumb"
    >
      {entries.length === 0 && emptyHint ? (
        <p className="adl-empty-hint adl-plugin-tree__empty-hint adl-plugin-tree__empty-hint--fill">
          {emptyHint}
        </p>
      ) : null}
      <FlatEntryList<PluginRowSource>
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
    </CustomScrollArea>
  );
}
