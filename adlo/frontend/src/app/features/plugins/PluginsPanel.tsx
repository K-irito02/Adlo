import React from 'react';
import { useShallow } from 'zustand/react/shallow';
import {
  IconPlus,
  IconRefreshCw,
  IconPanelLeft,
  IconPanelLeftClose,
  IconFolder,
  IconLayoutList,
  IconSearch,
  IconFoldVertical,
  IconUnfoldVertical,
  IconMoreVertical,
  IconNewFolderBrowser,
} from '@icons';
import { ConfirmDialog } from '@components/ConfirmDialog';
import { ContextMenu, type ContextMenuItem } from '@components/ContextMenu';
import { LoadingRow } from '@components/LoadingRow';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import type { PluginsNavigatorMode } from '@stores/types';
import type { CapabilityAvailability, PluginSummary } from '@shared/ipc/plugin';
import { capabilityAvailability } from '@shared/ipc/plugin';
import { DEFAULT_PLUGIN_CATEGORY } from '@stores/slices/pluginCategorySlice';
import { PluginSandbox } from './PluginSandbox';
import { PluginCategoryTree } from './PluginCategoryTree';
import { PluginFlatList } from './PluginFlatList';
import { PluginSearchMode } from './PluginSearchMode';
import { PluginCategoryDialog } from './PluginCategoryDialog';

type ConsentMode = 'enable' | 'grant';

interface ConsentState {
  mode: ConsentMode;
  selected: string[];
}

/**
 * 插件面板（票 09 外壳与双行导航区）：工具栏第一行只保留导航折叠，右侧固定「更多操作」；
 * 导航区上部分两行——第一行（全部展开折叠 + 标题 + 计数 + 刷新），第二行（目录/列表/搜索三模式 +
 * 按模式条件出现的右侧按钮）。三模式的内容特化（树/列表/搜索）由票 10/12/13 补齐，
 * 本票让下方区域随模式即时替换且不丢失选中项。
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
  const navigatorCollapsed = useAppStore((s) => s.navigatorCollapsedByTool.plugins ?? false);
  const toggleNavigator = useAppStore((s) => s.toggleNavigator);
  const navigatorMode = useAppStore((s) => s.pluginsNavigatorMode);
  const setNavigatorMode = useAppStore((s) => s.setPluginsNavigatorMode);
  const pluginCategories = useAppStore(useShallow((s) => s.pluginCategories));
  const pluginCategoryByPlugin = useAppStore(useShallow((s) => s.pluginCategoryByPlugin));
  const pluginCategoryExpanded = useAppStore(useShallow((s) => s.pluginCategoryExpanded));
  const pluginCategoryOrder = useAppStore(useShallow((s) => s.pluginCategoryOrder));
  const togglePluginCategoryExpanded = useAppStore((s) => s.togglePluginCategoryExpanded);
  const setAllPluginCategoriesExpanded = useAppStore((s) => s.setAllPluginCategoriesExpanded);
  const pluginStatusFilter = useAppStore((s) => s.pluginStatusFilter);
  const togglePluginStatusFilter = useAppStore((s) => s.togglePluginStatusFilter);
  const pluginSearchQuery = useAppStore((s) => s.pluginSearchQuery);
  const setPluginSearchQuery = useAppStore((s) => s.setPluginSearchQuery);
  const selectedPluginCategoryId = useAppStore((s) => s.selectedPluginCategoryId);
  const selectPluginCategory = useAppStore((s) => s.selectPluginCategory);
  const addPluginCategory = useAppStore((s) => s.addPluginCategory);
  const assignPluginToCategory = useAppStore((s) => s.assignPluginToCategory);

  // 目录模式「全部展开/折叠」按钮的状态：只要还有分类处于折叠态，就显示为「未全部展开」。
  const categoryIds = [DEFAULT_PLUGIN_CATEGORY, ...pluginCategories.map((category) => category.id)];
  const allCategoriesExpanded = categoryIds.every((id) => pluginCategoryExpanded[id] ?? true);

  const [error, setError] = React.useState<string | null>(null);
  const [selectedId, setSelectedId] = React.useState<string | null>(null);
  const [consent, setConsent] = React.useState<ConsentState | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [moreMenuPos, setMoreMenuPos] = React.useState<{ x: number; y: number } | null>(null);
  const moreButtonRef = React.useRef<HTMLButtonElement | null>(null);
  const [categoryDialogOpen, setCategoryDialogOpen] = React.useState(false);

  const submitNewCategory = React.useCallback(
    (name: string) => {
      setCategoryDialogOpen(false);
      const trimmed = name.trim();
      // 空名兜底为默认名（store 只接收最终名称，避免硬编码文案落在 store 层）。
      addPluginCategory(trimmed || t.pluginNewCategory);
      setError(null);
    },
    [addPluginCategory, t.pluginNewCategory],
  );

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

  const handleImport = React.useCallback(
    async (targetCategoryId?: string) => {
      setError(null);
      const picked = await window.digitalLife.workspace.pickDirectory();
      if (!picked.ok) {
        setError(
          picked.error.code === 'NOT_SUPPORTED' ? t.pluginEmptyBrowser : picked.error.message,
        );
        return;
      }
      if (!picked.data) {
        return;
      }
      const result = await importPlugin(picked.data);
      if (!result.ok) {
        setError(
          result.error.code === 'NOT_SUPPORTED' ? t.pluginEmptyBrowser : result.error.message,
        );
        return;
      }
      // 票 14：未选中分类 → 进默认分类（不写归属，取值缺省即默认）；选中非默认分类 → 归入该分类。
      // 显式传入的 target 优先（悬停「添加插件」直接传该分类），否则读最新 store 值（避免闭包读到旧选中）。
      const explicit = targetCategoryId ?? useAppStore.getState().selectedPluginCategoryId ?? null;
      const target = explicit && explicit !== DEFAULT_PLUGIN_CATEGORY ? explicit : null;
      if (target) {
        assignPluginToCategory(result.data.id, target);
      }
    },
    [importPlugin, assignPluginToCategory, t.pluginEmptyBrowser],
  );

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

  const moreMenuItems: ContextMenuItem[] = [
    { id: 'open-dir', label: t.pluginOpenDir, disabled: true },
    { id: 'dev-doc', label: t.pluginDevDoc, disabled: true },
    { id: 'about', label: t.pluginAbout, disabled: true },
  ];

  return (
    <div className="adl-tool-panel">
      <div className="adl-tool-context adl-tool-context--plugins" aria-label={t.toolPlugins}>
        <div className="adl-tool-context__group adl-tool-context__group--grow">
          <TooltipSimple content={t.panelNavigatorToggle} placement="top">
            <button
              type="button"
              className="adl-tool-context__iconbtn adl-tool-context__iconbtn--leading"
              onClick={() => toggleNavigator('plugins')}
              aria-label={t.panelNavigatorToggle}
              aria-pressed={!navigatorCollapsed ? 'true' : 'false'}
            >
              {navigatorCollapsed ? (
                <IconPanelLeftClose size={14} decorative />
              ) : (
                <IconPanelLeft size={14} decorative />
              )}
            </button>
          </TooltipSimple>
        </div>
        <div className="adl-tool-context__group">
          <TooltipSimple content={t.pluginMoreActions} placement="top">
            <button
              ref={moreButtonRef}
              type="button"
              className={`adl-tool-context__iconbtn${moreMenuPos ? ' is-open' : ''}`}
              onClick={() => {
                const rect = moreButtonRef.current?.getBoundingClientRect();
                if (rect) {
                  setMoreMenuPos({ x: rect.left, y: rect.bottom + 4 });
                }
              }}
              aria-label={t.pluginMoreActions}
              aria-haspopup="menu"
              aria-expanded={moreMenuPos ? 'true' : 'false'}
            >
              <IconMoreVertical size={14} decorative />
            </button>
          </TooltipSimple>
        </div>
      </div>

      <div
        className={`adl-tool-surface adl-tool-surface--plugins${navigatorCollapsed ? ' no-navigator' : ''}`}
      >
        {!navigatorCollapsed ? (
          <aside className="adl-tool-navigator" aria-label={t.toolPlugins}>
            {/* 第一行：展开/折叠 + 标题 + 计数 + 刷新 */}
            <div className="adl-tool-navigator__context">
              <div className="adl-tool-navigator__context-group adl-tool-navigator__context-group--actions">
                <TooltipSimple
                  content={allCategoriesExpanded ? t.pluginCollapseAll : t.pluginExpandAll}
                  placement="top"
                >
                  <button
                    type="button"
                    className="adl-tool-context__iconbtn adl-tool-navigator__context-btn"
                    disabled={navigatorMode !== 'tree'}
                    aria-label={allCategoriesExpanded ? t.pluginCollapseAll : t.pluginExpandAll}
                    onClick={() => setAllPluginCategoriesExpanded(!allCategoriesExpanded)}
                  >
                    {allCategoriesExpanded ? (
                      <IconFoldVertical size={14} decorative />
                    ) : (
                      <IconUnfoldVertical size={14} decorative />
                    )}
                  </button>
                </TooltipSimple>
                <span className="adl-tool-navigator__context-title">{t.toolPlugins}</span>
              </div>
              <div className="adl-tool-navigator__context-group adl-tool-navigator__context-group--utility">
                <span className="adl-tool-navigator__context-count">{plugins.length}</span>
                <TooltipSimple content={t.pluginRefresh} placement="top">
                  <button
                    type="button"
                    className="adl-tool-context__iconbtn adl-tool-navigator__context-btn"
                    onClick={handleRefresh}
                    aria-label={t.pluginRefresh}
                  >
                    <IconRefreshCw size={14} decorative />
                  </button>
                </TooltipSimple>
              </div>
            </div>

            {/* 第二行：三模式 + 按模式条件出现的右侧按钮 */}
            <div className="adl-tool-navigator__context adl-tool-navigator__context--secondary">
              <div className="adl-tool-navigator__context-group adl-tool-navigator__context-group--actions">
                <ModeButton
                  mode="tree"
                  current={navigatorMode}
                  onSelect={setNavigatorMode}
                  icon={<IconFolder size={14} decorative />}
                  label={t.pluginModeTree}
                />
                <ModeButton
                  mode="list"
                  current={navigatorMode}
                  onSelect={setNavigatorMode}
                  icon={<IconLayoutList size={14} decorative />}
                  label={t.pluginModeList}
                />
                <ModeButton
                  mode="search"
                  current={navigatorMode}
                  onSelect={setNavigatorMode}
                  icon={<IconSearch size={14} decorative />}
                  label={t.pluginModeSearch}
                />
              </div>
              <div className="adl-tool-navigator__context-group adl-tool-navigator__context-group--utility">
                {navigatorMode === 'tree' ? (
                  <TooltipSimple content={t.pluginImport} placement="top">
                    <button
                      type="button"
                      className="adl-tool-context__iconbtn adl-tool-navigator__context-btn"
                      aria-label={t.pluginImport}
                      title={isTauri ? t.pluginImport : t.pluginEmptyBrowser}
                      disabled={!isTauri}
                      onClick={() => void handleImport()}
                    >
                      <IconPlus size={14} decorative />
                    </button>
                  </TooltipSimple>
                ) : null}
                {navigatorMode === 'tree' || navigatorMode === 'list' ? (
                  <TooltipSimple content={t.pluginNewCategory} placement="top">
                    <button
                      type="button"
                      className="adl-tool-context__iconbtn adl-tool-navigator__context-btn"
                      aria-label={t.pluginNewCategory}
                      onClick={() => {
                        // 列表模式看不到分类树，选中态不可见；避免误建嵌套 → 新建为顶层。
                        if (navigatorMode !== 'tree') {
                          selectPluginCategory(null);
                        }
                        setCategoryDialogOpen(true);
                      }}
                    >
                      <IconNewFolderBrowser size={14} decorative />
                    </button>
                  </TooltipSimple>
                ) : null}
              </div>
            </div>

            {/* 下方区域随模式即时替换：目录模式为吸顶分类树（票 10）；列表/搜索特化由 12/13。 */}
            <div className="adl-tool-navigator__content" data-mode={navigatorMode}>
              {error ? <p className="adl-empty-hint">{error}</p> : null}
              {loading && plugins.length === 0 ? (
                <LoadingRow variant="center" message={t.pluginLoading} />
              ) : plugins.length === 0 ? (
                <div className="adl-multitree__empty">
                  <p className="adl-empty-hint">
                    {navigatorMode === 'search'
                      ? t.pluginModeSearch
                      : isTauri
                        ? t.pluginEmpty
                        : t.pluginEmptyBrowser}
                  </p>
                </div>
              ) : navigatorMode === 'tree' ? (
                <PluginCategoryTree
                  plugins={plugins}
                  categories={pluginCategories}
                  categoryByPlugin={pluginCategoryByPlugin}
                  categoryOrder={pluginCategoryOrder}
                  expanded={pluginCategoryExpanded}
                  selectedPluginId={selectedId}
                  selectedCategoryId={selectedPluginCategoryId}
                  onSelectPlugin={(id) => {
                    setSelectedId(id);
                  }}
                  onSelectCategory={(categoryId) => selectPluginCategory(categoryId)}
                  onToggleCategory={togglePluginCategoryExpanded}
                  onAddPluginToCategory={(categoryId) => {
                    // 票 14：悬停「添加插件」把脚本归入该分类（显式传目标，避免读到旧选中值）。
                    void handleImport(categoryId);
                  }}
                  onOpenCategoryMenu={() => {
                    // 分类右键菜单的动作（删除等）见票 14/16。
                  }}
                />
              ) : navigatorMode === 'search' ? (
                <PluginSearchMode
                  plugins={plugins}
                  categories={pluginCategories}
                  categoryByPlugin={pluginCategoryByPlugin}
                  selectedPluginId={selectedId}
                  statusFilter={pluginStatusFilter}
                  query={pluginSearchQuery}
                  onToggleFilter={togglePluginStatusFilter}
                  onQueryChange={setPluginSearchQuery}
                  onSelectPlugin={(id) => setSelectedId(id)}
                  onOpenPluginMenu={() => {
                    // 搜索结果的更多操作（禁用/卸载等）见票 15；13 只提供入口。
                  }}
                />
              ) : (
                <PluginFlatList
                  plugins={plugins}
                  categories={pluginCategories}
                  categoryByPlugin={pluginCategoryByPlugin}
                  selectedPluginId={selectedId}
                  onSelectPlugin={(id) => setSelectedId(id)}
                  onOpenPluginMenu={() => {
                    // 插件行「更多操作」菜单动作（禁用/卸载等）见票 15；12 只提供入口。
                  }}
                />
              )}
            </div>
          </aside>
        ) : null}

        {/* 主区常驻：折叠导航列后，详情与沙箱仍在（sandbox 仅在插件 tab 激活时挂载）。 */}
        <div className="adl-tool-primary adl-tool-primary--scrollable">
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
      </div>

      {moreMenuPos ? (
        <ContextMenu
          items={moreMenuItems}
          position={moreMenuPos}
          onClose={() => setMoreMenuPos(null)}
        />
      ) : null}

      <PluginCategoryDialog
        open={categoryDialogOpen}
        onSubmit={submitNewCategory}
        onCancel={() => setCategoryDialogOpen(false)}
      />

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

/** 导航模式按钮：明确的当前态（aria-pressed + is-active），指针与键盘均可操作。 */
function ModeButton({
  mode,
  current,
  onSelect,
  icon,
  label,
}: {
  mode: PluginsNavigatorMode;
  current: PluginsNavigatorMode;
  onSelect: (mode: PluginsNavigatorMode) => void;
  icon: React.ReactNode;
  label: string;
}) {
  const active = current === mode;
  return (
    <TooltipSimple content={label} placement="top">
      <button
        type="button"
        className={`adl-tool-context__iconbtn adl-tool-navigator__context-btn${active ? ' is-active' : ''}`}
        onClick={() => onSelect(mode)}
        aria-label={label}
        aria-pressed={active ? 'true' : 'false'}
      >
        {icon}
      </button>
    </TooltipSimple>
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
