import React from 'react';
import { useShallow } from 'zustand/react/shallow';
import { IconPlus, IconRefreshCw } from '@icons';
import { LoadingRow } from '@components/LoadingRow';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import type { PluginSummary } from '@shared/ipc/plugin';

/**
 * 插件面板骨架（票 01b）：导入入口 + 已登记插件的最小列表。
 *
 * 完整的导航区、目录/列表/搜索三模式与摘要卡片由票 09–17 重写；这里刻意保持
 * 最小实现，只验证 IPC 接线与双端行为。
 */
export function PluginsPanel() {
  const { t } = useTCopy();
  const plugins = useAppStore(useShallow((s) => s.plugins));
  const loading = useAppStore((s) => s.pluginsLoading);
  const refreshPlugins = useAppStore((s) => s.refreshPlugins);
  const importPlugin = useAppStore((s) => s.importPlugin);
  const isTauri = useAppStore((s) => s.isTauri);
  const [error, setError] = React.useState<string | null>(null);

  React.useEffect(() => {
    void refreshPlugins();
  }, [refreshPlugins]);

  const handleImport = React.useCallback(async () => {
    setError(null);
    const picked = await window.digitalLife.workspace.pickDirectory();
    if (!picked.ok) {
      setError(picked.error.code === 'NOT_SUPPORTED' ? t.pluginEmptyBrowser : picked.error.message);
      return;
    }
    if (!picked.data) {
      return;
    }
    const result = await importPlugin(picked.data);
    if (!result.ok) {
      setError(result.error.code === 'NOT_SUPPORTED' ? t.pluginEmptyBrowser : result.error.message);
    }
  }, [importPlugin, t.pluginEmptyBrowser]);

  return (
    <div className="adl-tool-panel">
      <div className="adl-tool-context">
        <span className="adl-tool-navigator__context-title">{t.toolPlugins}</span>
        <span className="adl-tool-navigator__context-count">{plugins.length}</span>
        <span style={{ flex: 1 }} />
        <TooltipSimple content={t.pluginRefresh} placement="top">
          <button
            type="button"
            className="adl-tool-context__iconbtn"
            aria-label={t.pluginRefresh}
            onClick={() => {
              setError(null);
              void refreshPlugins();
            }}
          >
            <IconRefreshCw size={14} decorative />
          </button>
        </TooltipSimple>
        <TooltipSimple content={t.pluginImport} placement="top">
          <button
            type="button"
            className="adl-tool-context__iconbtn"
            aria-label={t.pluginImport}
            title={isTauri ? t.pluginImport : t.pluginEmptyBrowser}
            disabled={!isTauri}
            onClick={() => void handleImport()}
          >
            <IconPlus size={14} decorative />
          </button>
        </TooltipSimple>
      </div>

      <div className="adl-tool-navigator__content">
        {error ? <p className="adl-empty-hint">{error}</p> : null}
        {loading && plugins.length === 0 ? (
          <LoadingRow variant="center" message={t.pluginLoading} />
        ) : plugins.length === 0 ? (
          <div className="adl-multitree__empty">
            <p className="adl-empty-hint">{isTauri ? t.pluginEmpty : t.pluginEmptyBrowser}</p>
          </div>
        ) : (
          <ul style={{ listStyle: 'none', margin: 0, padding: '8px 12px' }}>
            {plugins.map((plugin) => (
              <PluginRow key={plugin.id} plugin={plugin} />
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}

function PluginRow({ plugin }: { plugin: PluginSummary }) {
  const { t } = useTCopy();
  const statusLabel =
    plugin.status === 'enabled'
      ? t.pluginStatusEnabled
      : plugin.status === 'stopped'
        ? t.pluginStatusStopped
        : t.pluginStatusDisabled;
  return (
    <li
      style={{
        display: 'flex',
        alignItems: 'center',
        gap: 8,
        padding: '6px 4px',
        borderBottom: '1px solid var(--adl-border-subtle, rgba(127, 127, 127, 0.18))',
      }}
    >
      <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis' }}>{plugin.name}</span>
      <span style={{ opacity: 0.65 }}>v{plugin.version}</span>
      <span style={{ opacity: 0.65 }}>{statusLabel}</span>
      <span style={{ opacity: 0.65 }}>
        {plugin.consented ? t.pluginConsented : t.pluginPendingConsent}
      </span>
    </li>
  );
}
