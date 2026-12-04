import { IconGlobe, IconTerminal, IconPlug, IconMoreVertical } from '@icons';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import type { PluginSummary } from '@shared/ipc/plugin';
import type { PluginCategory } from '@stores/slices/pluginCategorySlice';
import { categoryPath } from './pluginCategoryPath';

/** 域 → 兜底图标（无插件自带图标时使用；browser=globe、terminal=terminal、其它=plug）。 */
function DomainIcon({ domain }: { domain: string }) {
  if (domain === 'browser') {
    return <IconGlobe size={14} decorative />;
  }
  if (domain === 'terminal') {
    return <IconTerminal size={14} decorative />;
  }
  return <IconPlug size={14} decorative />;
}

interface PluginFlatListProps {
  plugins: PluginSummary[];
  categories: PluginCategory[];
  categoryByPlugin: Record<string, string>;
  selectedPluginId: string | null;
  onSelectPlugin: (id: string) => void;
  /** 行末「更多操作」入口（动作见票 15；12 只提供入口）。 */
  onOpenPluginMenu: (pluginId: string, position: { x: number; y: number }) => void;
}

/**
 * 插件列表模式（票 12）：与浏览器书签列表同款的扁平行。
 *
 * 每行：域兜底图标 + 名称 + 所属分类路径；状态点位于行末，悬停或键盘聚焦时隐藏并让位
 * 「更多操作」；非悬停状态不显示域文字标注（域只体现为图标）。行本身是原生 button，
 * 指针与键盘（Enter/Space）均可选中。
 */
export function PluginFlatList(props: PluginFlatListProps) {
  const { t } = useTCopy();
  if (props.plugins.length === 0) {
    return null;
  }
  return (
    <ul className="adl-plugin-list" aria-label={t.pluginModeList}>
      {props.plugins.map((plugin) => {
        const selected = plugin.id === props.selectedPluginId;
        const statusClass =
          plugin.status === 'enabled'
            ? 'is-ok'
            : plugin.status === 'stopped'
              ? 'is-warn'
              : 'is-off';
        const statusLabel =
          plugin.status === 'enabled'
            ? t.pluginStatusEnabled
            : plugin.status === 'stopped'
              ? t.pluginStatusStopped
              : t.pluginStatusDisabled;
        const path = categoryPath(
          props.categories,
          props.categoryByPlugin,
          plugin.id,
          t.pluginDefaultCategory,
        );
        // 未同意时在可访问名与 title 里明示（徽标＝待处置数的语义延伸）。
        const consentLabel = plugin.consented ? t.pluginConsented : t.pluginPendingConsent;
        return (
          <li key={plugin.id} className="adl-plugin-list__item">
            <div
              className={`adl-plugin-list__row${selected ? ' is-selected' : ''}`}
              onContextMenu={(event) => {
                // 行右键与行末「更多操作」打开同一个菜单（票 15）。
                event.preventDefault();
                props.onOpenPluginMenu(plugin.id, { x: event.clientX, y: event.clientY });
              }}
            >
              <button
                type="button"
                className="adl-plugin-list__main"
                aria-pressed={selected}
                aria-label={`${plugin.name} · ${path} · ${statusLabel} · ${consentLabel}`}
                onClick={() => props.onSelectPlugin(plugin.id)}
              >
                <span className="adl-plugin-list__logo" aria-hidden="true">
                  <DomainIcon domain={plugin.domain} />
                </span>
                <span className="adl-plugin-list__body">
                  <span className="adl-plugin-list__name">{plugin.name}</span>
                  <span className="adl-plugin-list__path">{path}</span>
                </span>
              </button>
              <span
                className={`adl-plugin-list__status ${statusClass}`}
                role="img"
                title={statusLabel}
                aria-label={statusLabel}
              />
              <span className="adl-plugin-list__hover">
                <TooltipSimple content={t.pluginMoreActions} placement="top">
                  <button
                    type="button"
                    className="adl-plugin-list__mini"
                    aria-label={t.pluginMoreActions}
                    onClick={(event) => {
                      event.stopPropagation();
                      const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
                      props.onOpenPluginMenu(plugin.id, { x: rect.left, y: rect.bottom });
                    }}
                  >
                    <IconMoreVertical size={12} decorative />
                  </button>
                </TooltipSimple>
              </span>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
