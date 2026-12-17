import { IconSearch } from '@icons';
import { useTCopy } from '@i18n/useTCopy';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory, PluginStatusFilter } from '@stores/slices/pluginCategorySlice';
import { pluginStatusPresentation } from './pluginTreeModel';
import { PluginList } from './PluginList';

const FILTERS: PluginStatusFilter[] = ['enabled', 'stopped', 'disabled'];

interface PluginSearchModeProps {
  plugins: PluginSummary[];
  categories: PluginCategory[];
  categoryByPlugin: Record<string, string>;
  selectedPluginId: string | null;
  statusFilter: Set<PluginStatusFilter>;
  query: string;
  onToggleFilter: (filter: PluginStatusFilter) => void;
  onQueryChange: (query: string) => void;
  onSelectPlugin: (id: string) => void;
  /** 行右键/更多操作入口（动作见票 15）。 */
  onOpenPluginMenu: (pluginId: string, position: { x: number; y: number }) => void;
  /** 结果行的文案（列表模式同源）。 */
  labels: {
    defaultCategory: string;
    statusEnabled: string;
    statusStopped: string;
    statusDisabled: string;
    /** 已卸载的内置插件（墓碑）状态文案；搜索模式不列墓碑，但类型与列表同源。 */
    statusRemoved: string;
    moreActions: string;
    listLabel: string;
    consentGranted: string;
    consentPending: string;
  };
}

/** 名称或标识是否命中查询（大小写不敏感）。 */
function matchesQuery(plugin: PluginSummary, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) {
    return false;
  }
  return plugin.name.toLowerCase().includes(needle) || plugin.id.toLowerCase().includes(needle);
}

/**
 * 插件搜索模式（票 13）：筛选区位于搜索框上方，启用/停止/禁用三档可多选、再次点击取消、
 * 各自显示当前数量。下方结果列表复用列表模式的行样式。
 *
 * 空查询**不列任何插件**：本模式是「搜索」，进入即列出全部已有插件会让人误以为
 * 那就是搜索结果（用户反馈）。空查询时只给一行提示，输入后才出结果——与浏览器面板
 * 的搜索模式同一条规则（`mergeSearchResults`：空查询返回空）。
 */
export function PluginSearchMode(props: PluginSearchModeProps) {
  const { t } = useTCopy();
  const counts: Record<PluginStatusFilter, number> = {
    enabled: 0,
    stopped: 0,
    disabled: 0,
  };
  for (const plugin of props.plugins) {
    counts[plugin.status] += 1;
  }

  const statusPresentationLabels = {
    statusEnabled: t.pluginStatusEnabled,
    statusStopped: t.pluginStatusStopped,
    statusDisabled: t.pluginStatusDisabled,
    statusRemoved: t.pluginBuiltinUninstalled,
  };
  const filterLabels: Record<PluginStatusFilter, string> = {
    enabled: pluginStatusPresentation('enabled', statusPresentationLabels).label,
    stopped: pluginStatusPresentation('stopped', statusPresentationLabels).label,
    disabled: pluginStatusPresentation('disabled', statusPresentationLabels).label,
  };

  const hasQuery = props.query.trim().length > 0;
  const results = hasQuery
    ? props.plugins.filter(
        (plugin) =>
          matchesQuery(plugin, props.query) &&
          (props.statusFilter.size === 0 || props.statusFilter.has(plugin.status)),
      )
    : [];

  return (
    <div className="adl-plugin-search">
      {/* 筛选区 + 搜索框装在浏览器面板同款搜索容器里：同一组 padding / 渐变底 /
          底部分隔线。容器本身带 border-bottom，即搜索框下方的分割线。 */}
      <div className="adl-tool-navigator__context adl-tool-navigator__context--search">
        {/* 筛选区严格位于搜索框上方；三档多选、各自计数，再次点击已选项取消。 */}
        <div
          className="adl-tool-navigator__summary-stats"
          role="group"
          aria-label={t.pluginSearchFilters}
        >
          {FILTERS.map((filter) => {
            const active = props.statusFilter.has(filter);
            return (
              <button
                key={filter}
                type="button"
                className={`adl-tool-navigator__summary-stat${active ? ' is-active' : ''}`}
                aria-pressed={active}
                aria-label={`${filterLabels[filter]} ${counts[filter]}`}
                onClick={() => props.onToggleFilter(filter)}
              >
                <span className="adl-tool-navigator__summary-label">{filterLabels[filter]}</span>
                <strong className="adl-tool-navigator__summary-value">{counts[filter]}</strong>
              </button>
            );
          })}
        </div>

        <label className="adl-tool-search adl-tool-search--navigator">
          <IconSearch size={12} decorative />
          <input
            type="search"
            value={props.query}
            onChange={(event) => props.onQueryChange(event.target.value)}
            placeholder={t.pluginSearchPlaceholder}
            aria-label={t.pluginModeSearch}
          />
        </label>
      </div>

      {!hasQuery ? (
        // 空查询：只给引导，不列任何插件（列表在这一步前没有被调用，天然不会渲染）。
        <div className="adl-plugin-search__empty">{t.pluginSearchHint}</div>
      ) : results.length === 0 ? (
        <div className="adl-plugin-search__empty">{t.pluginSearchNoResults}</div>
      ) : (
        <PluginList
          plugins={results}
          categories={props.categories}
          categoryByPlugin={props.categoryByPlugin}
          selectedPluginId={props.selectedPluginId}
          onSelectPlugin={props.onSelectPlugin}
          onOpenPluginMenu={props.onOpenPluginMenu}
          groupByCategory={false}
          labels={props.labels}
        />
      )}
    </div>
  );
}
