import React from 'react';
import { useShallow } from 'zustand/react/shallow';
import { IconPlus, IconRefreshCw } from '@icons';
import { ConfirmDialog } from '@components/ConfirmDialog';
import { LoadingRow } from '@components/LoadingRow';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import type { CapabilityAvailability, PluginSummary } from '@shared/ipc/plugin';
import { capabilityAvailability } from '@shared/ipc/plugin';
import { PluginSandbox } from './PluginSandbox';

type ConsentMode = 'enable' | 'grant';

interface ConsentState {
  mode: ConsentMode;
  selected: string[];
}

/**
 * 插件面板骨架（票 01b/02）：导入入口、插件列表与授权详情。
 *
 * 完整的导航区、目录/列表/搜索三模式与摘要卡片由票 09–17 重写；这里保持最小实现，
 * 只验证 IPC 接线、同意流程与逐项撤销在双端的行为。
 */
export function PluginsPanel({ active = true }: { active?: boolean }) {
  const { t } = useTCopy();
  const plugins = useAppStore(useShallow((s) => s.plugins));
  const loading = useAppStore((s) => s.pluginsLoading);
  const refreshPlugins = useAppStore((s) => s.refreshPlugins);
  const importPlugin = useAppStore((s) => s.importPlugin);
  const setPluginStatus = useAppStore((s) => s.setPluginStatus);
  const recordPluginConsent = useAppStore((s) => s.recordPluginConsent);
  const setPluginGrants = useAppStore((s) => s.setPluginGrants);
  const isTauri = useAppStore((s) => s.isTauri);

  const [error, setError] = React.useState<string | null>(null);
  const [selectedId, setSelectedId] = React.useState<string | null>(null);
  const [consent, setConsent] = React.useState<ConsentState | null>(null);
  const [busy, setBusy] = React.useState(false);

  React.useEffect(() => {
    void refreshPlugins();
  }, [refreshPlugins]);

  const selected = plugins.find((plugin) => plugin.id === selectedId) ?? null;
  // 决策 J：只在插件 tab 激活、选中已启用/停止且声明了面板入口时挂载沙箱；
  // 切走标签即卸载 iframe，沙箱与其监听器一并销毁。
  const sandboxUrl =
    active &&
    selected &&
    selected.status !== 'disabled' &&
    selected.panelEntry &&
    selected.grants.includes('panel.ui')
      ? window.digitalLife.plugin.panelUrl(selected.id, selected.panelEntry)
      : null;

  const handleRefresh = React.useCallback(() => {
    setError(null);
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

  const requestEnable = React.useCallback(
    (plugin: PluginSummary) => {
      setError(null);
      if (!plugin.consented) {
        setConsent({ mode: 'enable', selected: [...plugin.capabilities] });
        return;
      }
      void setPluginStatus(plugin.id, 'enabled').then((result) => {
        if (!result.ok) {
          setError(result.error.message);
        }
      });
    },
    [setPluginStatus],
  );

  const handleToggleCapability = React.useCallback(
    (plugin: PluginSummary, capability: string) => {
      setError(null);
      if (plugin.grants.includes(capability)) {
        const remaining = plugin.grants.filter((grant) => grant !== capability);
        setBusy(true);
        void setPluginGrants(plugin.id, remaining).then((result) => {
          if (!result.ok) {
            setError(result.error.message);
          }
          setBusy(false);
        });
        return;
      }
      // 新增授权必须经过同意流程，不能直接写 grants。
      setConsent({
        mode: 'grant',
        selected: [...plugin.grants, capability],
      });
    },
    [setPluginGrants],
  );

  const confirmConsent = React.useCallback(async () => {
    if (!consent || !selected) {
      return;
    }
    setBusy(true);
    const consented = await recordPluginConsent(selected.id, consent.selected);
    if (!consented.ok) {
      setError(consented.error.message);
      setBusy(false);
      setConsent(null);
      return;
    }
    if (consent.mode === 'enable') {
      const enabled = await setPluginStatus(selected.id, 'enabled');
      if (!enabled.ok) {
        setError(enabled.error.message);
      }
    }
    setBusy(false);
    setConsent(null);
  }, [consent, selected, recordPluginConsent, setPluginStatus]);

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
            onClick={handleRefresh}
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
              <PluginRow
                key={plugin.id}
                plugin={plugin}
                selected={plugin.id === selectedId}
                onSelect={() => setSelectedId(plugin.id)}
              />
            ))}
          </ul>
        )}

        {sandboxUrl && selected ? (
          <PluginSandbox key={selected.id} plugin={selected} url={sandboxUrl} />
        ) : null}

        {selected ? (
          <PluginDetail
            plugin={selected}
            busy={busy}
            onEnable={() => requestEnable(selected)}
            onToggleCapability={(capability) => handleToggleCapability(selected, capability)}
          />
        ) : null}
      </div>

      <ConfirmDialog
        open={consent !== null}
        title={consent?.mode === 'grant' ? t.pluginGrantTitle : t.pluginConsentTitle}
        message={t.pluginConsentIntro}
        details={
          <>
            {consent?.selected.map((capability) => {
              const reason = window.digitalLife.plugin.capabilityUnsupportedReason(capability);
              return (
                <div key={capability} style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
                  <span>{capability}</span>
                  <CapabilityStatusLabel available={reason === null} reason={reason} />
                </div>
              );
            })}
            <div>{t.pluginOriginsLabel}</div>
            {selected && selected.origins.length > 0 ? (
              selected.origins.map((origin) => <div key={origin}>{origin}</div>)
            ) : (
              <div>{t.pluginNoOrigins}</div>
            )}
          </>
        }
        confirmLabel={t.pluginConfirmConsent}
        cancelLabel={t.cancel}
        busy={busy}
        tone="primary"
        onConfirm={() => void confirmConsent()}
        onCancel={() => setConsent(null)}
      />
    </div>
  );
}

function PluginRow({
  plugin,
  selected,
  onSelect,
}: {
  plugin: PluginSummary;
  selected: boolean;
  onSelect: () => void;
}) {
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
      <button
        type="button"
        aria-pressed={selected}
        onClick={onSelect}
        style={{ flex: 1, textAlign: 'left', background: 'none', border: 0, padding: 0 }}
      >
        {plugin.name}
      </button>
      <span style={{ opacity: 0.65 }}>v{plugin.version}</span>
      <span style={{ opacity: 0.65 }}>{statusLabel}</span>
      <span style={{ opacity: 0.65 }}>
        {plugin.consented ? t.pluginConsented : t.pluginPendingConsent}
      </span>
    </li>
  );
}

function PluginDetail({
  plugin,
  busy,
  onEnable,
  onToggleCapability,
}: {
  plugin: PluginSummary;
  busy: boolean;
  onEnable: () => void;
  onToggleCapability: (capability: string) => void;
}) {
  const { t } = useTCopy();
  const availability = capabilityAvailability(
    plugin.capabilities,
    window.digitalLife.plugin.capabilityUnsupportedReason,
  );
  return (
    <section
      aria-label={t.pluginDetailTitle}
      style={{ padding: '10px 12px', borderTop: '1px solid rgba(127, 127, 127, 0.24)' }}
    >
      <h3 style={{ margin: '0 0 6px', fontSize: 'inherit' }}>
        {t.pluginDetailTitle} · {plugin.name}
      </h3>
      <div style={{ display: 'flex', gap: 8, marginBottom: 8 }}>
        <button
          type="button"
          className="adl-tool-context__iconbtn"
          disabled={busy || plugin.status === 'enabled'}
          onClick={onEnable}
        >
          {t.pluginEnable}
        </button>
      </div>
      <div style={{ opacity: 0.7, marginBottom: 6 }}>{t.pluginRevokeHint}</div>
      <ul style={{ listStyle: 'none', margin: 0, padding: 0 }}>
        {availability.map((capability) => (
          <li key={capability.id} style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
            <label style={{ display: 'flex', gap: 6, alignItems: 'center' }}>
              <input
                type="checkbox"
                checked={plugin.grants.includes(capability.id)}
                disabled={busy}
                onChange={() => onToggleCapability(capability.id)}
              />
              {capability.id}
            </label>
            <CapabilityStatusLabel available={capability.available} reason={capability.reason} />
          </li>
        ))}
      </ul>
      <div style={{ opacity: 0.7, marginTop: 6 }}>{t.pluginOriginsLabel}</div>
      {plugin.origins.length > 0 ? (
        <ul style={{ margin: '4px 0 0', paddingLeft: 18 }}>
          {plugin.origins.map((origin) => (
            <li key={origin}>{origin}</li>
          ))}
        </ul>
      ) : (
        <div style={{ opacity: 0.7 }}>{t.pluginNoOrigins}</div>
      )}
    </section>
  );
}

/** 能力可用性标注：详情列表与同意弹窗共用，保证两处提示一致。 */
function CapabilityStatusLabel({
  available,
  reason,
}: {
  available: boolean;
  reason: CapabilityAvailability['reason'];
}) {
  const { t, formatT: format } = useTCopy();
  if (available) {
    return <span style={{ opacity: 0.65, fontSize: '0.9em' }}>{t.pluginCapabilityAvailable}</span>;
  }
  const translated = reason
    ? reason === 'NOT_SUPPORTED_IN_BROWSER'
      ? t.pluginUnavailableNotSupportedInBrowser
      : t.pluginUnavailableGeneric
    : t.pluginUnavailableGeneric;
  return (
    <span style={{ opacity: 0.65, fontSize: '0.9em' }}>
      {format(t, 'pluginCapabilityUnavailableReason', { reason: translated })}
    </span>
  );
}
