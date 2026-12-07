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
  IconPlay,
  IconStopCircle,
  IconXCircle,
  IconTrash,
  IconShield,
  IconCopy,
} from '@icons';
import { CopyButton } from '@components/CopyButton';
import { ConfirmDialog } from '@components/ConfirmDialog';
import { ContextMenu, type ContextMenuItem } from '@components/ContextMenu';
import { LoadingRow } from '@components/LoadingRow';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import type { PluginsNavigatorMode } from '@stores/types';
import type { CapabilityAvailability, PluginSurface, PluginSummary } from '@shared/ipc/plugin';
import { capabilityAvailability } from '@shared/ipc/plugin';
import { DEFAULT_PLUGIN_CATEGORY, type PluginCategory } from '@stores/slices/pluginCategorySlice';
import {
  PLUGINS_NAVIGATOR_WIDTH_MIN,
  PLUGINS_NAVIGATOR_WIDTH_MAX,
} from '@stores/slices/uiSliceTypes';
import { PluginSandbox } from './PluginSandbox';
import { PluginTree } from './PluginTree';
import { PluginList } from './PluginList';
import { PluginSearchMode } from './PluginSearchMode';
import { PluginCategoryDialog } from './PluginCategoryDialog';
import { PluginLogo } from './pluginLogo';
import { categoryPath } from './pluginCategoryPath';
import { NavigatorResizeHandle } from '@components/NavigatorResizeHandle';
import { useNavigatorResize } from '@hooks/useNavigatorResize';
import { useResolvedTheme } from '@hooks/useResolvedTheme';
import { copyToClipboard } from '@utils/clipboard';

/**
 * 插件面板里「点空白取消分类选中」的保留区。
 *
 * 行与段头由树自己的 handler 负责（点它们是选中，不是取消）；这里补充：
 * 工具栏（导入 / 新建分类直接作用于选中分类）、弹层（对话框 / 菜单）。
 */
const PANEL_KEEP_SELECTION_SELECTORS = [
  '.adl-tool-navigator__context',
  '.adl-multitree-entry__header',
  '.adl-tree-node',
  '.adl-multitree-scrollbar',
  'button',
  '[role="button"]',
  '[role="dialog"]',
  '[role="menu"]',
  '.adl-sidebar-menu',
].join(', ');

type ConsentMode = 'enable' | 'grant';

interface ConsentState {
  mode: ConsentMode;
  pluginId: string;
  selected: string[];
}

/** 待确认的破坏性操作（卸载 / 重新确认权限），确认后才调用桥接。 */
interface PendingAction {
  kind: 'uninstall' | 'reconsent' | 'clearData';
  pluginId: string;
}

/** 右键 / 尾部「更多操作」菜单锚点。 */
interface MenuState {
  id: string;
  position: { x: number; y: number };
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
  const reconsentPlugin = useAppStore((s) => s.reconsentPlugin);
  const clearPluginData = useAppStore((s) => s.clearPluginData);
  const uninstallPlugin = useAppStore((s) => s.uninstallPlugin);
  const pluginToolbarVisible = useAppStore((s) => s.pluginToolbarVisible);
  const setPluginToolbarVisible = useAppStore((s) => s.setPluginToolbarVisible);
  const pluginBuiltins = useAppStore((s) => s.pluginBuiltins);
  const refreshBuiltinPlugins = useAppStore((s) => s.refreshBuiltinPlugins);
  const restorePlugin = useAppStore((s) => s.restorePlugin);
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
  const deletePluginCategoryNode = useAppStore((s) => s.deletePluginCategoryNode);
  const renamePluginCategory = useAppStore((s) => s.renamePluginCategory);
  const pluginsNavigatorWidth = useAppStore((s) => s.pluginsNavigatorWidth);
  const setPluginsNavigatorWidth = useAppStore((s) => s.setPluginsNavigatorWidth);
  const { handlePointerDown: handleNavigatorResizeStart } = useNavigatorResize({
    onWidthCommit: setPluginsNavigatorWidth,
    minWidth: PLUGINS_NAVIGATOR_WIDTH_MIN,
    maxWidth: PLUGINS_NAVIGATOR_WIDTH_MAX,
  });

  // 目录模式「全部展开/折叠」按钮的状态：只要还有分类处于折叠态，就显示为「未全部展开」。
  const categoryIds = [DEFAULT_PLUGIN_CATEGORY, ...pluginCategories.map((category) => category.id)];
  const allCategoriesExpanded = categoryIds.every((id) => pluginCategoryExpanded[id] ?? true);

  const [error, setError] = React.useState<string | null>(null);
  const [selectedId, setSelectedId] = React.useState<string | null>(null);
  const [consent, setConsent] = React.useState<ConsentState | null>(null);
  const [pending, setPending] = React.useState<PendingAction | null>(null);
  const [pluginMenu, setPluginMenu] = React.useState<MenuState | null>(null);
  const [categoryMenu, setCategoryMenu] = React.useState<MenuState | null>(null);
  const [pendingCategoryDelete, setPendingCategoryDelete] = React.useState<string | null>(null);
  const [categoryDialog, setCategoryDialog] = React.useState<{
    mode: 'create' | 'rename';
    categoryId?: string;
    initialValue?: string;
    /**
     * 新建时的父级分类。`null` = 顶层；`undefined` = 沿用当前选中（树上的点击）。
     *
     * 记在对话框上而不是只读 store 选中态：列表模式看不到分类树，若为了「建顶层」
     * 去改 store 选中，会把目录模式的选中指示一并清掉。
     */
    parentId?: string | null;
  } | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [pendingRestore, setPendingRestore] = React.useState<string | null>(null);
  const [moreMenuPos, setMoreMenuPos] = React.useState<{ x: number; y: number } | null>(null);
  const moreButtonRef = React.useRef<HTMLButtonElement | null>(null);

  /** 新建 / 重命名共用一个命名对话框。 */
  const submitCategoryName = React.useCallback(
    (name: string) => {
      const dialog = categoryDialog;
      setCategoryDialog(null);
      const trimmed = name.trim();
      if (!dialog || !trimmed) {
        return;
      }
      if (dialog.mode === 'create') {
        // 空名兜底由对话框调用方决定；这里只处理非空输入。
        // `parentId` 显式给出时按它建（列表模式建顶层）；未给出时沿用树上的选中。
        addPluginCategory(trimmed, dialog.parentId);
      } else if (dialog.categoryId) {
        renamePluginCategory(dialog.categoryId, trimmed);
      }
      setError(null);
    },
    [addPluginCategory, categoryDialog, renamePluginCategory],
  );

  React.useEffect(() => {
    void refreshPlugins();
  }, [refreshPlugins]);

  // 内置插件目录不在别处 bootstrap：面板挂载时拉一次，供「恢复」入口使用。
  React.useEffect(() => {
    void refreshBuiltinPlugins();
  }, [refreshBuiltinPlugins]);

  // 只列「装过又卸掉」的内置插件：仍在登记表里的不重复提供恢复入口。
  const restorableBuiltins = pluginBuiltins.filter((entry) => entry.dismissed && !entry.installed);
  const pendingRestoreEntry =
    restorableBuiltins.find((entry) => entry.id === pendingRestore) ?? null;
  const confirmRestore = React.useCallback(async () => {
    const targetId = pendingRestore;
    setPendingRestore(null);
    // 对话框打开期间目标可能已从可恢复列表消失（别处恢复或目录刷新）：只清空、不调桥接。
    if (
      !targetId ||
      !pluginBuiltins.some((entry) => entry.id === targetId && entry.dismissed && !entry.installed)
    ) {
      return;
    }
    setBusy(true);
    const result = await restorePlugin(targetId);
    if (!result.ok) {
      setError(result.error.message);
    }
    setBusy(false);
  }, [pendingRestore, pluginBuiltins, restorePlugin]);

  const selected = plugins.find((plugin) => plugin.id === selectedId) ?? null;
  // 决策 J：只在插件 tab 激活、选中已启用/停止且声明了面板入口时挂载沙箱；
  // 切走标签即卸载 iframe，沙箱与其监听器一并销毁。
  //
  // 主题必须以 URL 参数显式传给沙箱：面板是 opaque-origin iframe，读不到宿主的
  // `data-theme` 与 CSS 变量（插件界面此前只有亮色主题，用户反馈不跟主题）。
  const resolvedTheme = useResolvedTheme();
  const sandboxBaseUrl =
    active &&
    selected &&
    selected.status !== 'disabled' &&
    selected.panelEntry &&
    selected.grants.includes('panel.ui')
      ? window.digitalLife.plugin.panelUrl(selected.id, selected.panelEntry)
      : null;
  const sandboxUrl = sandboxBaseUrl
    ? `${sandboxBaseUrl}${sandboxBaseUrl.includes('?') ? '&' : '?'}theme=${resolvedTheme}`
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

  /** 插件当前摘要（按 id 从最新列表取，菜单操作不受选中项影响）。 */
  const pluginById = React.useCallback(
    (id: string) => plugins.find((plugin) => plugin.id === id) ?? null,
    [plugins],
  );

  /** 启用 / 停止 / 禁用三态切换：停止与禁用的区别由内核保证（停止仍可挂载沙箱）。 */
  const requestStatus = React.useCallback(
    (plugin: PluginSummary, status: PluginSummary['status']) => {
      setError(null);
      if (status === 'enabled' && !plugin.consented) {
        setConsent({ mode: 'enable', pluginId: plugin.id, selected: [...plugin.capabilities] });
        return;
      }
      void setPluginStatus(plugin.id, status).then((result) => {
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
        pluginId: plugin.id,
        selected: [...plugin.grants, capability],
      });
    },
    [setPluginGrants],
  );

  const confirmConsent = React.useCallback(async () => {
    if (!consent) {
      return;
    }
    const target = pluginById(consent.pluginId);
    if (!target) {
      setConsent(null);
      return;
    }
    setBusy(true);
    const consented = await recordPluginConsent(target.id, consent.selected);
    if (!consented.ok) {
      setError(consented.error.message);
      setBusy(false);
      setConsent(null);
      return;
    }
    if (consent.mode === 'enable') {
      const enabled = await setPluginStatus(target.id, 'enabled');
      if (!enabled.ok) {
        setError(enabled.error.message);
      }
    }
    setBusy(false);
    setConsent(null);
  }, [consent, pluginById, recordPluginConsent, setPluginStatus]);

  /**
   * 卸载与「重新确认权限」都是不可恢复/需二次确认的操作：
   * 先记下待办，确认弹窗里才真正调用桥接。
   */
  const confirmPending = React.useCallback(async () => {
    if (!pending) {
      return;
    }
    const target = pluginById(pending.pluginId);
    setPending(null);
    if (!target) {
      return;
    }
    setBusy(true);
    if (pending.kind === 'uninstall') {
      const result = await uninstallPlugin(target.id);
      if (!result.ok) {
        setError(result.error.message);
      } else if (selectedId === target.id) {
        setSelectedId(null);
      }
    } else if (pending.kind === 'clearData') {
      const result = await clearPluginData(target.id);
      if (!result.ok) {
        setError(result.error.message);
      }
    } else {
      const result = await reconsentPlugin(target.id);
      if (!result.ok) {
        setError(result.error.message);
      }
    }
    setBusy(false);
  }, [pending, pluginById, clearPluginData, reconsentPlugin, selectedId, uninstallPlugin]);

  const runPluginAction = React.useCallback(
    (
      pluginId: string,
      action: 'enable' | 'stop' | 'disable' | 'reconsent' | 'uninstall' | 'clearData',
    ) => {
      const plugin = pluginById(pluginId);
      if (!plugin) {
        return;
      }
      setSelectedId(pluginId);
      if (action === 'reconsent' || action === 'uninstall' || action === 'clearData') {
        setPending({ kind: action, pluginId });
        return;
      }
      requestStatus(
        plugin,
        action === 'stop' ? 'stopped' : action === 'disable' ? 'disabled' : 'enabled',
      );
    },
    [pluginById, requestStatus],
  );

  /**
   * 复制插件 ID 到剪贴板。
   *
   * 插件 ID 是清单里 `id` 字段（如 `dev.example.translate`），搜索模式按它匹配、
   * 宿主按它记账，但界面上此前无处可看。失败走统一错误条，不静默吞掉。
   */
  const copyPluginId = React.useCallback(async (pluginId: string) => {
    const result = await copyToClipboard(pluginId);
    if (!result.ok) {
      setError(result.error);
    }
  }, []);

  /**
   * 面板级「点空白取消分类选中」。
   *
   * 树自己的空白处理只覆盖树内；主内容区与导航列的其它空白同样应能取消选中，
   * 否则选中态只能靠点树来撤销（用户反馈「只有点左侧栏空区域才生效」）。
   * 保留区（工具栏 / 对话框 / 菜单）的点击不取消：那里的按钮直接作用于选中分类。
   */
  const handlePanelClick = React.useCallback(
    (event: React.MouseEvent<HTMLDivElement>) => {
      if (!useAppStore.getState().selectedPluginCategoryId) {
        return;
      }
      const target = event.target as HTMLElement | null;
      if (!target) {
        return;
      }
      if (target.closest(PANEL_KEEP_SELECTION_SELECTORS)) {
        return;
      }
      selectPluginCategory(null);
    },
    [selectPluginCategory],
  );

  /** 插件右键/行末菜单：五项生命周期操作 + 重新确认权限（票 15）。 */ const pluginMenuItems: ContextMenuItem[] =
    React.useMemo(() => {
      const plugin = pluginMenu ? pluginById(pluginMenu.id) : null;
      if (!plugin) {
        return [];
      }
      return [
        {
          id: 'enable',
          label: t.pluginEnable,
          icon: <IconPlay size={12} decorative />,
          disabled: plugin.status === 'enabled',
          action: () => runPluginAction(plugin.id, 'enable'),
        },
        {
          id: 'stop',
          label: t.pluginStop,
          icon: <IconStopCircle size={12} decorative />,
          disabled: plugin.status === 'stopped',
          action: () => runPluginAction(plugin.id, 'stop'),
        },
        {
          id: 'disable',
          label: t.pluginDisable,
          icon: <IconXCircle size={12} decorative />,
          disabled: plugin.status === 'disabled',
          action: () => runPluginAction(plugin.id, 'disable'),
        },
        { id: 'sep-1', separator: true },
        {
          id: 'copy-id',
          label: t.pluginCopyId,
          icon: <IconCopy size={12} decorative />,
          action: () => void copyPluginId(plugin.id),
        },
        { id: 'sep-2', separator: true },
        {
          id: 'reconsent',
          label: t.pluginReconsent,
          icon: <IconShield size={12} decorative />,
          action: () => runPluginAction(plugin.id, 'reconsent'),
        },
        {
          id: 'clear-data',
          label: t.pluginClearData,
          icon: <IconRefreshCw size={12} decorative />,
          hint: t.pluginClearDataHint,
          action: () => runPluginAction(plugin.id, 'clearData'),
        },
        { id: 'sep-3', separator: true },
        {
          id: 'uninstall',
          label: t.pluginUninstall,
          icon: <IconTrash size={12} decorative />,
          danger: true,
          action: () => runPluginAction(plugin.id, 'uninstall'),
        },
      ];
    }, [pluginMenu, pluginById, runPluginAction, t, copyPluginId]);

  const pendingPlugin = pending ? pluginById(pending.pluginId) : null;
  const consentPlugin = consent ? pluginById(consent.pluginId) : null;
  const pendingCategory = pendingCategoryDelete
    ? (pluginCategories.find((category) => category.id === pendingCategoryDelete) ?? null)
    : null;
  /**
   * 在右侧文件面板打开宿主本地的插件规范。
   *
   * 规范正文由桌面壳编译期嵌入并落盘到数据根（`plugin.localSpecDoc` 返回其绝对路径），
   * 再用既有的「外部文件」链路打开——不登记侧栏工作区、不污染工作区列表。
   * 浏览器模式没有宿主文件系统：桥接回 `NOT_SUPPORTED`，这里给出可读提示。
   */
  const openPluginSpecDoc = React.useCallback(async () => {
    setError(null);
    const resolved = await window.digitalLife.plugin.localSpecDoc();
    if (!resolved.ok) {
      setError(
        resolved.error.code === 'NOT_SUPPORTED'
          ? t.pluginDevDocDesktopOnly
          : resolved.error.message,
      );
      return;
    }
    const opened = await useAppStore.getState().openFileOutsideWorkspaces(resolved.data);
    if (opened) {
      // 已发起在「文件」面板打开（返回 true 表示路径可解析并已发起读取），
      // 但当前可能还停在插件面板 —— 必须切过去，否则用户看不到任何变化
      // （与 openByMethod 打开外部文件同一语义）。
      useAppStore.getState().navigateRightTool('files');
    } else {
      setError(t.pluginDevDocOpenFailed);
    }
  }, [t.pluginDevDocDesktopOnly, t.pluginDevDocOpenFailed]);

  /**
   * 「更多操作」目标：仅当前**选中**的插件。
   *
   * 不退回 `plugins[0]`：按钮上不显示目标，静默换目标会让「打开选中插件目录」
   * 指向用户没选的那个插件。无选中时对应项直接禁用。
   */
  const moreTarget = selected;

  /**
   * 「更多操作」：打开选中插件目录 / 打开插件开发文档。
   *
   * 目录走宿主 `revealInFileManager`（宿主只读副本目录，不碰用户源目录）；
   * 文档在宿主持有一份本地副本，经右侧文件面板打开（见 `openPluginSpecDoc`）。
   */
  const moreMenuItems: ContextMenuItem[] = [
    {
      id: 'open-dir',
      label: t.pluginOpenDir,
      disabled: !moreTarget,
      action: () => {
        if (moreTarget) {
          void window.digitalLife.workspace.revealInFileManager(moreTarget.installDir);
        }
      },
    },
    {
      id: 'dev-doc',
      label: t.pluginDevDoc,
      action: () => void openPluginSpecDoc(),
    },
  ];
  /** 分类右键 / 尾部「分类操作」菜单（票 16）：新建子分类 / 在此添加插件 / 重命名 / 删除分类。 */
  const categoryMenuItems: ContextMenuItem[] = React.useMemo(() => {
    if (!categoryMenu) {
      return [];
    }
    const categoryId = categoryMenu.id;
    const isDefault = categoryId === DEFAULT_PLUGIN_CATEGORY;
    const current = pluginCategories.find((category) => category.id === categoryId);
    return [
      {
        id: 'new-sub',
        label: t.pluginCategoryNewSubcategory,
        // 显式传父级，不靠「先改选中再读选中」的副作用：用户点的就是这个分类，
        // 建子目录不应依赖树上的选中态是否还在。
        action: () => {
          setCategoryDialog({ mode: 'create', parentId: categoryId });
        },
      },
      {
        id: 'add-plugin',
        label: t.pluginCategoryAddPluginHere,
        action: () => {
          selectPluginCategory(categoryId);
          void handleImport(categoryId);
        },
      },
      { id: 'sep-1', separator: true },
      {
        id: 'rename',
        label: t.pluginCategoryRename,
        disabled: isDefault,
        action: () =>
          setCategoryDialog({
            mode: 'rename',
            categoryId,
            initialValue: current?.name ?? t.pluginDefaultCategory,
          }),
      },
      {
        id: 'delete',
        label: t.pluginCategoryDelete,
        danger: true,
        hint: t.pluginCategoryDeleteHint,
        disabled: isDefault,
        action: () => setPendingCategoryDelete(categoryId),
      },
    ];
  }, [categoryMenu, handleImport, pluginCategories, selectPluginCategory, t]);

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
          {/* 与文件/变更/浏览器/终端第一行同构：导航折叠按钮右侧固定一条细分隔线，
              即便右侧暂时没有其它按钮，也保持五个面板的分隔语义一致。 */}
          <span className="adl-tool-context__separator" aria-hidden="true" />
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
        className="adl-tool-surface adl-tool-surface--plugins"
        style={{ '--adl-files-nav-width': `${pluginsNavigatorWidth}px` } as React.CSSProperties}
        onClick={handlePanelClick}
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
                        // 列表模式看不到分类树，选中态不可见：新建顶层（不改 store 选中，
                        // 否则会把目录模式里的选中指示一并清掉）。目录模式沿用当前选中：
                        // 有选中 → 建到该分类下，无选中 → 顶层。
                        setCategoryDialog(
                          navigatorMode === 'tree'
                            ? { mode: 'create' }
                            : { mode: 'create', parentId: null },
                        );
                      }}
                    >
                      <IconNewFolderBrowser size={14} decorative />
                    </button>
                  </TooltipSimple>
                ) : null}
              </div>
            </div>

            {/* 下方区域随模式即时替换：目录模式为分类树（段头 + 段内层级行）；列表/搜索特化由 12/13。 */}
            <div className="adl-tool-navigator__content" data-mode={navigatorMode}>
              {error ? <p className="adl-empty-hint">{error}</p> : null}
              {loading && plugins.length === 0 ? (
                <LoadingRow variant="center" message={t.pluginLoading} />
              ) : navigatorMode === 'search' ? (
                /* 搜索模式先于空态判定：加载完成后筛选区与搜索框常驻（与浏览器面板一致），
                   空登记表也能进入筛选/检索；空结果由 PluginSearchMode 自己提示。
                   加载期（loading && 空表）仍走上面的 LoadingRow 分支。 */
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
                  onOpenPluginMenu={(id, position) => setPluginMenu({ id, position })}
                  labels={{
                    defaultCategory: t.pluginDefaultCategory,
                    statusEnabled: t.pluginStatusEnabled,
                    statusStopped: t.pluginStatusStopped,
                    statusDisabled: t.pluginStatusDisabled,
                    moreActions: t.pluginMoreActions,
                    listLabel: t.pluginModeSearch,
                    consentGranted: t.pluginConsented,
                    consentPending: t.pluginPendingConsent,
                  }}
                />
              ) : plugins.length === 0 ? (
                <div className="adl-multitree__empty">
                  <p className="adl-empty-hint">{isTauri ? t.pluginEmpty : t.pluginEmptyBrowser}</p>
                </div>
              ) : navigatorMode === 'tree' ? (
                <PluginTree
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
                  onOpenCategoryMenu={(categoryId, position) =>
                    setCategoryMenu({ id: categoryId, position })
                  }
                  onOpenPluginMenu={(id, position) => setPluginMenu({ id, position })}
                  labels={{
                    categoryMenu: t.pluginCategoryMenu,
                    pluginMenu: t.pluginMoreActions,
                    defaultCategory: t.pluginDefaultCategory,
                    treeLabel: t.pluginModeTree,
                    statusEnabled: t.pluginStatusEnabled,
                    statusStopped: t.pluginStatusStopped,
                    statusDisabled: t.pluginStatusDisabled,
                    expand: t.pluginCategoryExpand,
                    collapse: t.pluginCategoryCollapse,
                  }}
                />
              ) : (
                <PluginList
                  plugins={plugins}
                  categories={pluginCategories}
                  categoryByPlugin={pluginCategoryByPlugin}
                  categoryOrder={pluginCategoryOrder}
                  selectedPluginId={selectedId}
                  onSelectPlugin={(id) => setSelectedId(id)}
                  onOpenPluginMenu={(id, position) => setPluginMenu({ id, position })}
                  /* 列表模式把「分组」当分隔行：组序来自分类树、组内行序来自同级序列，
                     与目录模式同源，切换模式时条目不跳位。 */
                  groupByCategory
                  labels={{
                    defaultCategory: t.pluginDefaultCategory,
                    statusEnabled: t.pluginStatusEnabled,
                    statusStopped: t.pluginStatusStopped,
                    statusDisabled: t.pluginStatusDisabled,
                    moreActions: t.pluginMoreActions,
                    listLabel: t.pluginModeList,
                    consentGranted: t.pluginConsented,
                    consentPending: t.pluginPendingConsent,
                  }}
                />
              )}
            </div>
            {/* 拖拽线必须留在 `.adl-tool-navigator` 内部：`useNavigatorResize` 用
                `event.currentTarget.closest('.adl-tool-navigator')` 定位被拖拽容器，
                放到 aside 外层会让 closest 找不到节点、拖动完全无响应。 */}
            <NavigatorResizeHandle
              label={t.resizePluginsNavigator}
              minWidth={PLUGINS_NAVIGATOR_WIDTH_MIN}
              maxWidth={PLUGINS_NAVIGATOR_WIDTH_MAX}
              currentWidth={pluginsNavigatorWidth}
              onPointerDown={handleNavigatorResizeStart}
            />
          </aside>
        ) : null}

        {/* 主区常驻：折叠导航列后，插件界面与档案仍在（sandbox 仅在插件 tab 激活时挂载）。
            布局按「档案式」：整页是一张纵向档案——大标题 + 一行状态 → 插件自己的界面 →
            工具栏归属 → 权限 → 详细信息。页面只有主区这一处滚动。 */}
        <div className="adl-tool-primary adl-plugin-primary">
          {selected ? (
            <div className="adl-plugin-archive" role="region" aria-label={t.pluginDetailTitle}>
              <header className="adl-plugin-archive__hero">
                <div className="adl-plugin-archive__identity">
                  <span className="adl-plugin-archive__logo">
                    <PluginLogo plugin={selected} />
                  </span>
                  <div className="adl-plugin-archive__heading">
                    <h2 className="adl-plugin-archive__name">{selected.name}</h2>
                  </div>
                </div>

                {/* 状态行：运行状态 + 三态切换。主区内只在状态行表达「运行状态」；
                    导航列的插件行末另有状态点（行内速览，非文字表述）。 */}
                <div className="adl-plugin-archive__statusline">
                  <span
                    className={`adl-plugin-archive__status ${
                      selected.status === 'enabled'
                        ? 'is-ok'
                        : selected.status === 'stopped'
                          ? 'is-warn'
                          : 'is-off'
                    }`}
                  >
                    <span className="adl-plugin-archive__status-dot" aria-hidden="true" />
                    {selected.status === 'enabled'
                      ? t.pluginStatusEnabled
                      : selected.status === 'stopped'
                        ? t.pluginStatusStopped
                        : t.pluginStatusDisabled}
                  </span>
                  <div
                    className="adl-plugin-archive__segmented"
                    role="group"
                    aria-label={t.pluginLifecycleActions}
                  >
                    <StatusActionButton
                      label={t.pluginEnable}
                      active={selected.status === 'enabled'}
                      disabled={busy}
                      icon={<IconPlay size={12} decorative />}
                      onClick={() => requestStatus(selected, 'enabled')}
                    />
                    <StatusActionButton
                      label={t.pluginStop}
                      active={selected.status === 'stopped'}
                      disabled={busy}
                      icon={<IconStopCircle size={12} decorative />}
                      onClick={() => requestStatus(selected, 'stopped')}
                    />
                    <StatusActionButton
                      label={t.pluginDisable}
                      active={selected.status === 'disabled'}
                      disabled={busy}
                      icon={<IconXCircle size={12} decorative />}
                      onClick={() => requestStatus(selected, 'disabled')}
                    />
                  </div>
                </div>
              </header>

              <section className="adl-plugin-archive__section" aria-label={t.pluginSurfaceSection}>
                <h3 className="adl-plugin-archive__section-title">{t.pluginSurfaceSection}</h3>
                <div className="adl-plugin-archive__surface">
                  {sandboxUrl ? (
                    <PluginSandbox key={selected.id} plugin={selected} url={sandboxUrl} />
                  ) : (
                    <PluginSurfacePlaceholder
                      plugin={selected}
                      reason={
                        // 先判结构性原因：没有声明面板的插件禁用与否都没有界面，
                        // 说「启用后显示它自己的界面」是假承诺（见 pluginPlaceholderDisabled）。
                        !selected.panelEntry
                          ? 'no-panel'
                          : selected.status === 'disabled'
                            ? 'disabled'
                            : 'no-grant'
                      }
                    />
                  )}
                </div>
              </section>

              <PluginArchiveSections
                plugin={selected}
                busy={busy}
                categories={pluginCategories}
                categoryByPlugin={pluginCategoryByPlugin}
                toolbarVisible={
                  pluginToolbarVisible[selected.id] ?? { center: false, panel: false }
                }
                onToolbarVisibleChange={(surface, visible) =>
                  setPluginToolbarVisible(selected.id, surface, visible)
                }
                onToggleCapability={(capability) => handleToggleCapability(selected, capability)}
              />

              {/* 页脚：左侧是版本 / 分类等事实信息，右侧是危险操作。
                  两者同一行，信息靠左、动作靠右。 */}
              <footer className="adl-plugin-archive__footer">
                <div className="adl-plugin-archive__facts">
                  <span>v{selected.version}</span>
                  <span className="adl-plugin-archive__dot" aria-hidden="true" />
                  <span>
                    {categoryPath(
                      pluginCategories,
                      pluginCategoryByPlugin,
                      selected.id,
                      t.pluginDefaultCategory,
                    )}
                  </span>
                </div>
                <div className="adl-plugin-archive__footer-actions">
                  <button
                    type="button"
                    className="adl-btn adl-btn--sm adl-btn--warning-soft"
                    disabled={busy}
                    onClick={() => runPluginAction(selected.id, 'reconsent')}
                  >
                    <IconShield size={12} decorative />
                    {t.pluginReconsent}
                  </button>
                  <button
                    type="button"
                    className="adl-btn adl-btn--sm adl-btn--danger-soft"
                    disabled={busy}
                    onClick={() => runPluginAction(selected.id, 'uninstall')}
                  >
                    <IconTrash size={12} decorative />
                    {t.pluginUninstall}
                  </button>
                </div>
              </footer>
            </div>
          ) : null}

          {/* 恢复入口：内置插件被卸载后留下墓碑，这里提供显式「恢复」。 */}
          {restorableBuiltins.length > 0 ? (
            <section className="adl-plugin-detail" aria-label={t.pluginBuiltinRestoreTitle}>
              <h4 className="adl-plugin-detail__summary-title">{t.pluginBuiltinUninstalled}</h4>
              {restorableBuiltins.map((entry) => (
                <div key={entry.id} className="adl-plugin-detail__toggle">
                  <span>{entry.name}</span>
                  <button
                    type="button"
                    className="adl-btn adl-btn--sm adl-btn--neutral-soft"
                    onClick={() => setPendingRestore(entry.id)}
                  >
                    {t.pluginBuiltinRestore}
                  </button>
                </div>
              ))}
            </section>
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

      {pluginMenu ? (
        <ContextMenu
          items={pluginMenuItems}
          position={pluginMenu.position}
          onClose={() => setPluginMenu(null)}
        />
      ) : null}

      {categoryMenu ? (
        <ContextMenu
          items={categoryMenuItems}
          position={categoryMenu.position}
          onClose={() => setCategoryMenu(null)}
        />
      ) : null}

      <PluginCategoryDialog
        open={categoryDialog !== null}
        title={categoryDialog?.mode === 'rename' ? t.pluginCategoryRename : t.pluginNewCategory}
        initialValue={categoryDialog?.initialValue ?? ''}
        onSubmit={submitCategoryName}
        onCancel={() => setCategoryDialog(null)}
      />

      <ConfirmDialog
        open={pendingCategoryDelete !== null}
        title={t.pluginCategoryDeleteConfirmTitle}
        message={t.pluginCategoryDeleteConfirmMessage}
        details={
          pendingCategory ? (
            <div style={{ fontWeight: 600 }}>{pendingCategory.name}</div>
          ) : undefined
        }
        confirmLabel={t.pluginCategoryDelete}
        cancelLabel={t.cancel}
        busy={busy}
        tone="danger"
        onConfirm={() => {
          if (pendingCategoryDelete) {
            const error = deletePluginCategoryNode(pendingCategoryDelete);
            setError(error === 'default-category' ? t.pluginCategoryDeleteDefaultDenied : null);
          }
          setPendingCategoryDelete(null);
        }}
        onCancel={() => setPendingCategoryDelete(null)}
      />

      <ConfirmDialog
        open={pending !== null}
        title={
          pending?.kind === 'uninstall'
            ? t.pluginUninstallConfirmTitle
            : pending?.kind === 'clearData'
              ? t.pluginClearDataConfirmTitle
              : t.pluginReconsentConfirmTitle
        }
        message={
          pending?.kind === 'uninstall'
            ? t.pluginUninstallConfirmMessage
            : pending?.kind === 'clearData'
              ? t.pluginClearDataConfirmMessage
              : t.pluginReconsentIntro
        }
        details={
          pendingPlugin ? (
            <div style={{ fontWeight: 600 }}>
              {pendingPlugin.name} · v{pendingPlugin.version}
            </div>
          ) : undefined
        }
        confirmLabel={
          pending?.kind === 'uninstall'
            ? t.pluginUninstall
            : pending?.kind === 'clearData'
              ? t.pluginClearData
              : t.pluginReconsent
        }
        cancelLabel={t.cancel}
        busy={busy}
        tone={pending?.kind === 'reconsent' ? 'warning' : 'danger'}
        onConfirm={() => void confirmPending()}
        onCancel={() => setPending(null)}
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
            {consentPlugin && consentPlugin.origins.length > 0 ? (
              consentPlugin.origins.map((origin) => <div key={origin}>{origin}</div>)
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

      <ConfirmDialog
        open={pendingRestore !== null}
        title={t.pluginBuiltinRestoreTitle}
        message={t.pluginBuiltinRestoreMessage}
        details={
          pendingRestoreEntry ? (
            <div style={{ fontWeight: 600 }}>{pendingRestoreEntry.name}</div>
          ) : undefined
        }
        confirmLabel={t.pluginBuiltinRestore}
        cancelLabel={t.cancel}
        busy={busy}
        tone="primary"
        onConfirm={() => void confirmRestore()}
        onCancel={() => setPendingRestore(null)}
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

/**
 * 插件自己界面的占位：说明「为什么这里没有插件界面」。
 *
 * 沙箱只在「插件 tab 激活 + 选中 enabled/stopped + 声明了 panelEntry + 已授权 panel.ui」
 * 时挂载；其余情况给出可读原因，而不是留一块空白。
 */
function PluginSurfacePlaceholder({
  plugin,
  reason,
}: {
  plugin: PluginSummary;
  reason: 'disabled' | 'no-panel' | 'no-grant';
}) {
  const { t } = useTCopy();
  const message =
    reason === 'disabled'
      ? t.pluginPlaceholderDisabled
      : reason === 'no-grant'
        ? t.pluginPlaceholderNoGrant
        : t.pluginPlaceholderNoPanel;
  return (
    <div className="adl-plugin-placeholder">
      <span className="adl-plugin-placeholder__logo">
        <PluginLogo plugin={plugin} />
      </span>
      <p className="adl-plugin-placeholder__text">{message}</p>
    </div>
  );
}

/**
 * 档案页的其余分组：工具栏归属 → 权限 → 详细信息 → 危险操作。
 *
 * 全部常驻、纵向排列（不再折叠），与顶部的标题 / 状态行 / 插件界面组成一张
 * 「插件档案」；能力授权一行一项，布尔项复用设计系统的 `.adl-settings-toggle`。
 */
function PluginArchiveSections({
  plugin,
  busy,
  categories,
  categoryByPlugin,
  toolbarVisible,
  onToggleCapability,
  onToolbarVisibleChange,
}: {
  plugin: PluginSummary;
  busy: boolean;
  categories: PluginCategory[];
  categoryByPlugin: Record<string, string>;
  toolbarVisible: { center: boolean; panel: boolean };
  onToggleCapability: (capability: string) => void;
  onToolbarVisibleChange: (surface: PluginSurface, visible: boolean) => void;
}) {
  const { t } = useTCopy();
  const availability = capabilityAvailability(
    plugin.capabilities,
    window.digitalLife.plugin.capabilityUnsupportedReason,
  );
  const path = categoryPath(categories, categoryByPlugin, plugin.id, t.pluginDefaultCategory);
  return (
    <>
      {/* 工具栏归属：只决定「显示在哪个宿主的工具栏」，激活仍按标签页在工具栏里切换。
          提示文字放在方块外侧，属于区块说明而不是卡片内容。 */}
      <section className="adl-plugin-archive__section" aria-label={t.pluginToolbarSection}>
        <h3 className="adl-plugin-archive__section-title">{t.pluginToolbarSection}</h3>
        <div className="adl-plugin-archive__card">
          <div className="adl-plugin-archive__rows">
            <div className="adl-plugin-archive__row">
              <span className="adl-plugin-archive__row-label">{t.pluginToolbarShowInCenter}</span>
              <ToggleSwitch
                checked={toolbarVisible.center}
                label={t.pluginToolbarShowInCenter}
                onChange={(next) => onToolbarVisibleChange('center', next)}
              />
            </div>
            <div className="adl-plugin-archive__row">
              <span className="adl-plugin-archive__row-label">{t.pluginToolbarShowInPanel}</span>
              <ToggleSwitch
                checked={toolbarVisible.panel}
                label={t.pluginToolbarShowInPanel}
                onChange={(next) => onToolbarVisibleChange('panel', next)}
              />
            </div>
          </div>
        </div>
        <p className="adl-plugin-archive__hint">{t.pluginToolbarHint}</p>
      </section>

      {/* 能力授权：按表格对齐 —— 能力标识一列、可用性一列、开关一列。 */}
      <section className="adl-plugin-archive__section" aria-label={t.pluginDetailPermissionsTitle}>
        <h3 className="adl-plugin-archive__section-title">{t.pluginDetailPermissionsTitle}</h3>
        <div className="adl-plugin-archive__card">
          <div className="adl-plugin-archive__table" role="table">
            {availability.map((capability) => (
              <div key={capability.id} className="adl-plugin-archive__table-row" role="row">
                <span className="adl-plugin-archive__table-cell" role="cell">
                  {capability.id}
                </span>
                <span
                  className="adl-plugin-archive__table-cell adl-plugin-archive__table-cell--status"
                  role="cell"
                >
                  <CapabilityStatusLabel
                    available={capability.available}
                    reason={capability.reason}
                  />
                </span>
                <span
                  className="adl-plugin-archive__table-cell adl-plugin-archive__table-cell--control"
                  role="cell"
                >
                  <ToggleSwitch
                    checked={plugin.grants.includes(capability.id)}
                    label={capability.id}
                    disabled={busy || !capability.available}
                    onChange={() => onToggleCapability(capability.id)}
                  />
                </span>
              </div>
            ))}
          </div>
        </div>
        <p className="adl-plugin-archive__hint">{t.pluginRevokeHint}</p>
      </section>

      {/* 详细信息：只放「在哪、属于谁、什么版本」；运行状态已由顶部状态行表达。
          域与出厂标识不再出现（插件不分区，分类由用户自建）。 */}
      <section className="adl-plugin-archive__section" aria-label={t.pluginSummaryTitle}>
        <h3 className="adl-plugin-archive__section-title">{t.pluginSummaryTitle}</h3>
        <div className="adl-plugin-archive__card">
          <dl className="adl-plugin-archive__dl">
            <dt>{t.pluginSummaryCategory}</dt>
            <dd>{path}</dd>
            <dt>{t.pluginSummaryTrust}</dt>
            <dd>{t.pluginSummaryTrustValue}</dd>
            <dt>{t.pluginSummaryVersion}</dt>
            <dd>v{plugin.version}</dd>
            <dt>{t.pluginSummaryId}</dt>
            <dd>
              <span className="adl-plugin-archive__id">
                <span className="adl-plugin-archive__id-text" title={plugin.id}>
                  {plugin.id}
                </span>
                <CopyButton
                  text={plugin.id}
                  size={12}
                  className="adl-plugin-archive__id-copy"
                  tooltip={t.pluginCopyId}
                  tooltipCopied={t.pluginIdCopied}
                  nativeTooltip
                />
              </span>
            </dd>
            <dt>{t.pluginOriginsLabel}</dt>
            <dd>
              {plugin.origins.length > 0 ? (
                <span className="adl-plugin-archive__plain-list">
                  {plugin.origins.map((origin) => (
                    <span key={origin} className="adl-plugin-archive__plain-item">
                      {origin}
                    </span>
                  ))}
                </span>
              ) : (
                <span className="adl-plugin-archive__muted">{t.pluginNoOrigins}</span>
              )}
            </dd>
          </dl>
        </div>
      </section>
    </>
  );
}

/** 设计系统开关（`.adl-settings-toggle`）：详情抽屉内所有布尔项共用。 */
function ToggleSwitch({
  checked,
  label,
  disabled,
  onChange,
}: {
  checked: boolean;
  label: string;
  disabled?: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      className={`adl-settings-toggle${checked ? ' is-on' : ''}`}
      onClick={() => onChange(!checked)}
    >
      <span className="adl-settings-toggle__track">
        <span className="adl-settings-toggle__thumb" />
      </span>
    </button>
  );
}

/** 详情区动作按钮：当前状态高亮（aria-pressed），危险/警告语义按色调表达。 */
function StatusActionButton({
  label,
  icon,
  active,
  disabled,
  danger,
  warning,
  onClick,
}: {
  label: string;
  icon: React.ReactNode;
  active: boolean;
  disabled?: boolean;
  danger?: boolean;
  warning?: boolean;
  onClick: () => void;
}) {
  const tone = danger
    ? ' adl-btn--danger-soft'
    : warning
      ? ' adl-btn--warning-soft'
      : active
        ? ' adl-btn--primary-soft'
        : ' adl-btn--neutral-soft';
  return (
    <button
      type="button"
      className={`adl-btn adl-btn--sm${tone}${active ? ' is-active' : ''}`}
      aria-pressed={active}
      disabled={disabled}
      onClick={onClick}
    >
      {icon}
      {label}
    </button>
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
