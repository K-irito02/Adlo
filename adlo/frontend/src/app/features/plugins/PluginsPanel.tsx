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
  IconCopy,
  IconAlertCircle,
} from '@icons';
import { CopyButton } from '@components/CopyButton';
import { ConfirmDialog } from '@components/ConfirmDialog';
import { ContextMenu, type ContextMenuItem } from '@components/ContextMenu';
import { HintCardTrigger } from '@components/HintCard';
import { LoadingRow } from '@components/LoadingRow';
import { TooltipSimple } from '@components/Tooltip';
import { useTCopy } from '@i18n/useTCopy';
import { useAppStore } from '@stores/slicedStore';
import type { PluginsNavigatorMode } from '@stores/types';
import type { CapabilityAvailability, PluginSurface, PluginSummary } from '@shared/ipc/plugin';
import { capabilityAvailability, capabilityPurposeKey } from '@shared/ipc/plugin';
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
import {
  pluginCategoryPath,
  pluginStatusPresentation,
  restorableRemovedBuiltins,
} from './pluginTreeModel';
import { NavigatorResizeHandle } from '@components/NavigatorResizeHandle';
import { useNavigatorResize } from '@hooks/useNavigatorResize';
import { NavigatorModePane } from '@regions/right-panel/NavigatorModePane';
import { useResolvedTheme } from '@hooks/useResolvedTheme';
import { copyToClipboard } from '@utils/clipboard';

/**
 * 插件面板里「点空白取消分类选中」的保留区。
 *
 * 行与段头由树自己的 handler 负责（点它们是选中，不是取消）；这里补充：
 * 列表 / 树行、工具栏（导入 / 新建分类直接作用于选中分类）与导航列拖拽手柄。
 * 对话框 / 菜单由 portal 渲染到 body，不在 `<aside>` 子树中，点击根本到不了本 handler，
 * 因此不要在这里登记 `[role="dialog"]` / `[role="menu"]` / `.adl-sidebar-menu`。
 */
const PANEL_KEEP_SELECTION_SELECTORS = [
  '.adl-tool-navigator__context',
  '.adl-filetree__row',
  '.adl-plugin-flat__row',
  '.adl-tool-navigator__resize-handle',
  '.adl-multitree-entry__header',
  '.adl-tree-node',
  '.adl-multitree-scrollbar',
  'button',
  '[role="button"]',
].join(', ');

/**
 * Dev-only：把能力模拟成「环境不可用」，用于人工查看警告图标与说明卡片。
 *
 * 两种开关（都只在 dev 构建生效，生产里 `import.meta.env.DEV` 为 false，整段被静态剔除）：
 * - `localStorage['dev:pluginCapabilityWarning'] = <capabilityId>`：只模拟那一条能力；
 * - `localStorage['dev:pluginCapabilityWarning'] = '*'`：模拟该插件的**全部**能力，
 *   便于一眼看清权限表里所有异常行的图标排布。
 */
function simulatedWarningReason(capabilityId: string): CapabilityAvailability['reason'] {
  if (!import.meta.env.DEV) {
    return null;
  }
  try {
    const target = localStorage.getItem('dev:pluginCapabilityWarning');
    if (!target) {
      return null;
    }
    return target === '*' || target === capabilityId ? 'NOT_SUPPORTED_IN_BROWSER' : null;
  } catch {
    return null;
  }
}

/**
 * 待确认的破坏性操作（卸载 / 清空数据），确认后才调用桥接。 */
interface PendingAction {
  kind: 'uninstall' | 'clearData';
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
 * 按模式条件出现的右侧按钮）。三模式的内容特化（树/列表/搜索）由票 10/12/13 补齐；
 * 下方区域各模式首次激活后常驻挂载、随模式切换显隐，不丢失选中项。
 */
export function PluginsPanel({ active = true }: { active?: boolean }) {
  const { t } = useTCopy();
  const plugins = useAppStore(useShallow((s) => s.plugins));
  const loading = useAppStore((s) => s.pluginsLoading);
  const refreshPlugins = useAppStore((s) => s.refreshPlugins);
  const importPlugin = useAppStore((s) => s.importPlugin);
  const setPluginStatus = useAppStore((s) => s.setPluginStatus);
  const setPluginGrants = useAppStore((s) => s.setPluginGrants);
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

  /** 传给三模式子树的稳定回调：避免面板无关渲染让 `PluginTree` / `PluginList` 的 memo 失效。 */
  const handleSelectPlugin = React.useCallback((id: string) => {
    setSelectedId(id);
  }, []);
  const handleSelectCategory = React.useCallback(
    (categoryId: string | null) => {
      selectPluginCategory(categoryId);
    },
    [selectPluginCategory],
  );
  const handleOpenPluginMenu = React.useCallback(
    (pluginId: string, position: { x: number; y: number }) => {
      setPluginMenu({ id: pluginId, position });
    },
    [],
  );
  const handleOpenCategoryMenu = React.useCallback(
    (categoryId: string, position: { x: number; y: number }) => {
      setCategoryMenu({ id: categoryId, position });
    },
    [],
  );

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
  //
  // 还要剔除「已出现在 plugins 里」的 id：`refreshPluginLists` 是两条腿分别判断的，
  // 若「内置目录成功、登记表失败」就会出现「登记表仍是卸载前的旧行 + 墓碑已就绪」，
  // 而墓碑与插件行共用 `plugin:<id>` 这个 key —— 左侧会同时渲染同名两行并触发
  // React key 冲突。这里以登记表为准：能查到插件行时不显示墓碑。
  const restorableBuiltins = React.useMemo(
    () => restorableRemovedBuiltins(pluginBuiltins, plugins),
    [pluginBuiltins, plugins],
  );
  const pendingRestoreEntry =
    restorableBuiltins.find((entry) => entry.id === pendingRestore) ?? null;
  const confirmRestore = React.useCallback(async () => {
    // 对话框打开期间目标可能已从可恢复列表消失（别处恢复或目录刷新）：只清空、不调桥接。
    // 以 `pendingRestoreEntry` 为判据，不再从 pluginBuiltins 二次推导，避免两套口径分叉。
    const target = pendingRestoreEntry;
    setPendingRestore(null);
    if (!target) {
      return;
    }
    setBusy(true);
    const result = await restorePlugin(target.id);
    if (!result.ok) {
      setError(result.error.message);
    }
    setBusy(false);
  }, [pendingRestoreEntry, restorePlugin]);

  const selected = plugins.find((plugin) => plugin.id === selectedId) ?? null;
  const selectedStatus = selected
    ? pluginStatusPresentation(selected.status, {
        statusEnabled: t.pluginStatusEnabled,
        statusStopped: t.pluginStatusStopped,
        statusDisabled: t.pluginStatusDisabled,
        statusRemoved: t.pluginBuiltinUninstalled,
      })
    : null;
  /** 选中的是被卸载的内置插件（墓碑）：主区只显示「恢复」。 */
  const selectedRemoved = selected
    ? null
    : (restorableBuiltins.find((entry) => entry.id === selectedId) ?? null);
  // 决策 J：只在插件 tab 激活、选中已启用/停止且声明了面板入口时挂载沙箱；
  // 切走标签即卸载 iframe，沙箱与其监听器一并销毁。
  //
  // 主题与语言都必须以 URL 参数显式传给沙箱：面板是 opaque-origin iframe，读不到宿主的
  // `data-theme`、CSS 变量与 i18n 字典（插件界面此前只有亮色主题、文案固定中文）。
  const resolvedTheme = useResolvedTheme();
  const { locale } = useTCopy();
  const sandboxBaseUrl =
    active &&
    selected &&
    selected.status !== 'disabled' &&
    selected.panelEntry &&
    selected.grants.includes('panel.ui')
      ? window.digitalLife.plugin.panelUrl(selected.id, selected.panelEntry)
      : null;
  const sandboxUrl = sandboxBaseUrl
    ? `${sandboxBaseUrl}${sandboxBaseUrl.includes('?') ? '&' : '?'}theme=${resolvedTheme}&locale=${locale}`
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
      // 不再有「启用前确认授权」流程（2026-12-08 决策）：导入即视为已知情，
      // 能力默认全关，启用不需要额外确认。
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
      // 直接写授权，不再弹二次确认（2026-12-08 产品决策）：默认全关，用户在
      // 「权限」表里勾选即生效；取消勾选同样即时撤销。
      const next = plugin.grants.includes(capability)
        ? plugin.grants.filter((grant) => grant !== capability)
        : [...plugin.grants, capability];
      setBusy(true);
      void setPluginGrants(plugin.id, next).then((result) => {
        if (!result.ok) {
          setError(result.error.message);
        }
        setBusy(false);
      });
    },
    [setPluginGrants],
  );

  /**
   * 卸载与「清空插件数据」都是破坏性操作：先记下待办，确认弹窗里才真正调用桥接。
   * 权限开关不走这里——勾选即授权、取消即撤销，没有二次确认。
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
      } else {
        // 内置插件卸载后会留下墓碑：保持选中，主区直接显示「恢复」。第三方插件
        // 已不在登记表里，选中项作废，主区回落到空态。
        // 判定用卸载前那一行的 `builtin` 标记：`pluginBuiltins` 在本次闭包里还是旧值。
        if (!target.builtin) {
          setSelectedId(null);
        }
      }
    } else {
      const result = await clearPluginData(target.id);
      if (!result.ok) {
        setError(result.error.message);
      }
    }
    setBusy(false);
  }, [pending, pluginById, clearPluginData, uninstallPlugin]);

  const runPluginAction = React.useCallback(
    (pluginId: string, action: 'enable' | 'stop' | 'disable' | 'uninstall' | 'clearData') => {
      const plugin = pluginById(pluginId);
      if (!plugin) {
        return;
      }
      setSelectedId(pluginId);
      if (action === 'uninstall' || action === 'clearData') {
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
   * 面板级「点侧栏空白取消分类选中」。
   *
   * 只挂在左侧导航列（`aside`）：与文件 / 变更面板同款——主内容区（插件档案）与
   * 面板外点击都保留选中，否则查看插件详情时竖线/灰底会莫名其妙消失
   * （2026-12-12 用户反馈）。树内空白由 `PluginTree` 自己的 handler 负责；
   * 保留区（工具栏、列表/树行、导航列拖拽手柄）的点击不取消：这些控件直接作用于
   * 选中分类或属于侧栏结构。对话框 / 菜单由 portal 渲染到 body，不在 `aside` 子树内，
   * 不会进入本 handler，因此不需要登记为保留区。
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

  /** 插件右键/行末菜单：三态切换 + 复制 ID + 清空数据 + 卸载（分隔线分组）。 */
  const pluginMenuItems: ContextMenuItem[] = React.useMemo(() => {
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
      >
        {!navigatorCollapsed ? (
          <aside
            className="adl-tool-navigator"
            aria-label={t.toolPlugins}
            onClick={handlePanelClick}
          >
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

            {/* 下方区域各模式首次激活后常驻挂载、随模式切换显隐：目录模式为分类树（段头 + 段内层级行）；列表/搜索特化由 12/13；仅加载期空表由上方 LoadingRow 分支整体替换。 */}
            <div className="adl-tool-navigator__content" data-mode={navigatorMode}>
              {error ? <p className="adl-empty-hint">{error}</p> : null}
              {loading && plugins.length === 0 ? (
                <LoadingRow variant="center" message={t.pluginLoading} />
              ) : (
                <>
                  <NavigatorModePane active={navigatorMode === 'search'}>
                    {/* 搜索模式先于空态判定：加载完成后筛选区与搜索框常驻（与浏览器面板一致），
                        空登记表也能进入筛选/检索；空结果由 PluginSearchMode 自己提示。
                        加载期（loading && 空表）仍走上面的 LoadingRow 分支。 */}
                    <PluginSearchMode
                      plugins={plugins}
                      categories={pluginCategories}
                      categoryByPlugin={pluginCategoryByPlugin}
                      selectedPluginId={selectedId}
                      statusFilter={pluginStatusFilter}
                      query={pluginSearchQuery}
                      onToggleFilter={togglePluginStatusFilter}
                      onQueryChange={setPluginSearchQuery}
                      onSelectPlugin={handleSelectPlugin}
                      onOpenPluginMenu={handleOpenPluginMenu}
                      labels={{
                        defaultCategory: t.pluginDefaultCategory,
                        statusEnabled: t.pluginStatusEnabled,
                        statusStopped: t.pluginStatusStopped,
                        statusDisabled: t.pluginStatusDisabled,
                        statusRemoved: t.pluginBuiltinUninstalled,
                        moreActions: t.pluginMoreActions,
                        listLabel: t.pluginModeSearch,
                        consentGranted: t.pluginConsented,
                        consentPending: t.pluginPendingConsent,
                      }}
                    />
                  </NavigatorModePane>
                  <NavigatorModePane active={navigatorMode === 'tree'}>
                    {/* 空登记表不替换整棵树：内置「默认分类」与用户自建分类必须始终可见。
                        空态提示由 PluginTree 放进**每个展开的空分类内部**，不再钉在树顶
                        （用户反馈：顶部提示会被误读成整个目录都空）。 */}
                    <PluginTree
                      plugins={plugins}
                      categories={pluginCategories}
                      categoryByPlugin={pluginCategoryByPlugin}
                      categoryOrder={pluginCategoryOrder}
                      expanded={pluginCategoryExpanded}
                      selectedPluginId={selectedId}
                      selectedCategoryId={selectedPluginCategoryId}
                      onSelectPlugin={handleSelectPlugin}
                      onSelectCategory={handleSelectCategory}
                      onToggleCategory={togglePluginCategoryExpanded}
                      onOpenCategoryMenu={handleOpenCategoryMenu}
                      onOpenPluginMenu={handleOpenPluginMenu}
                      removedBuiltins={restorableBuiltins}
                      emptyHint={isTauri ? t.pluginEmpty : t.pluginEmptyBrowser}
                      labels={{
                        categoryMenu: t.pluginCategoryMenu,
                        pluginMenu: t.pluginMoreActions,
                        defaultCategory: t.pluginDefaultCategory,
                        treeLabel: t.pluginModeTree,
                        statusEnabled: t.pluginStatusEnabled,
                        statusStopped: t.pluginStatusStopped,
                        statusDisabled: t.pluginStatusDisabled,
                        statusRemoved: t.pluginBuiltinUninstalled,
                        expand: t.pluginCategoryExpand,
                        collapse: t.pluginCategoryCollapse,
                      }}
                    />
                  </NavigatorModePane>
                  <NavigatorModePane active={navigatorMode === 'list'}>
                    {/* 列表模式：空态提示由 PluginList 铺满滚动区并居中；分类以分隔行呈现，
                        墓碑行与目录模式同源、固定挂在默认分类分组里。 */}
                    <PluginList
                      plugins={plugins}
                      categories={pluginCategories}
                      categoryByPlugin={pluginCategoryByPlugin}
                      categoryOrder={pluginCategoryOrder}
                      removedBuiltins={restorableBuiltins}
                      selectedPluginId={selectedId}
                      onSelectPlugin={handleSelectPlugin}
                      onOpenPluginMenu={handleOpenPluginMenu}
                      /* 列表模式把「分组」当分隔行：组序来自分类树、组内行序来自同级序列，
                         与目录模式同源，切换模式时条目不跳位。 */
                      groupByCategory
                      emptyHint={isTauri ? t.pluginEmpty : t.pluginEmptyBrowser}
                      labels={{
                        defaultCategory: t.pluginDefaultCategory,
                        statusEnabled: t.pluginStatusEnabled,
                        statusStopped: t.pluginStatusStopped,
                        statusDisabled: t.pluginStatusDisabled,
                        statusRemoved: t.pluginBuiltinUninstalled,
                        moreActions: t.pluginMoreActions,
                        listLabel: t.pluginModeList,
                        consentGranted: t.pluginConsented,
                        consentPending: t.pluginPendingConsent,
                      }}
                    />
                  </NavigatorModePane>
                </>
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
          {selectedRemoved ? (
            /* 选中的是「已卸载的内置插件」：主区只有一个居中的轻量「恢复」按钮，
               其余内容（含名称提示行）一律不渲染 —— 用户要求「什么都没有，只有这个按钮」。
               插件身份已在左侧树行与按钮的确认弹窗里表达。 */
            <div className="adl-plugin-removed" data-testid="plugin-removed-surface">
              <button
                type="button"
                className="adl-plugin-removed__restore"
                onClick={() => setPendingRestore(selectedRemoved.id)}
              >
                {t.pluginBuiltinRestore}
              </button>
            </div>
          ) : selected && selectedStatus ? (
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
                  <span className={`adl-plugin-archive__status ${selectedStatus.tone}`}>
                    <span className="adl-plugin-archive__status-dot" aria-hidden="true" />
                    {selectedStatus.label}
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
                    {pluginCategoryPath(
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
        </div>
      </div>

      {moreMenuPos ? (
        <ContextMenu
          items={moreMenuItems}
          position={moreMenuPos}
          onClose={() => setMoreMenuPos(null)}
        />
      ) : null}

      {pluginMenu && pluginMenuItems.length > 0 ? (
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
            : t.pluginClearDataConfirmTitle
        }
        message={
          pending?.kind === 'uninstall'
            ? t.pluginUninstallConfirmMessage
            : t.pluginClearDataConfirmMessage
        }
        details={
          pendingPlugin ? (
            <div style={{ fontWeight: 600 }}>
              {pendingPlugin.name} · v{pendingPlugin.version}
            </div>
          ) : undefined
        }
        confirmLabel={pending?.kind === 'uninstall' ? t.pluginUninstall : t.pluginClearData}
        cancelLabel={t.cancel}
        busy={busy}
        tone="danger"
        onConfirm={() => void confirmPending()}
        onCancel={() => setPending(null)}
      />

      <ConfirmDialog
        open={pendingRestore !== null}
        title={t.pluginBuiltinRestoreTitle}
        message={t.pluginBuiltinRestoreMessage}
        details={
          pendingRestoreEntry ? (
            <div style={{ fontWeight: 600 }}>
              {pendingRestoreEntry.name} · v{pendingRestoreEntry.version}
            </div>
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
  // 说明文案走 i18n 字典：`capabilityPurposeKey` 只给键，未知能力用兜底键。
  const purposeOf = (id: string) => {
    const key = capabilityPurposeKey(id);
    return key ? t[key] : t.pluginCapabilityPurposeUnknown;
  };
  // 可用性判定：桥接给出的「环境不支持」+ dev-only 的模拟警告（Q14，验收后可去掉）。
  const availability = capabilityAvailability(
    plugin.capabilities,
    (id) => simulatedWarningReason(id) ?? window.digitalLife.plugin.capabilityUnsupportedReason(id),
  );
  const path = pluginCategoryPath(categories, categoryByPlugin, plugin.id, t.pluginDefaultCategory);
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

      {/* 能力授权：四列 —— 能力标识 / 作用说明 / 可用性（仅异常时出现图标）/ 开关。
          可用性列在正常时留空：满屏「本环境可用」只是噪音，用户的注意力应该落在
          真正的异常上。异常时给一个可悬停的警告图标，点开/悬停能看到完整原因并复制。 */}
      <section className="adl-plugin-archive__section" aria-label={t.pluginDetailPermissionsTitle}>
        <h3 className="adl-plugin-archive__section-title">{t.pluginDetailPermissionsTitle}</h3>
        <div className="adl-plugin-archive__card">
          <div className="adl-plugin-archive__table adl-plugin-archive__table--caps" role="table">
            {availability.map((capability) => (
              <div key={capability.id} className="adl-plugin-archive__table-row" role="row">
                <span className="adl-plugin-archive__table-cell" role="cell">
                  {capability.id}
                </span>
                <span
                  className="adl-plugin-archive__table-cell adl-plugin-archive__table-cell--purpose"
                  role="cell"
                  title={purposeOf(capability.id)}
                >
                  {/* 省略号挂在真正承载文本的 span 上：单元格是 flex 容器，
                      `text-overflow` 直接挂它会变成硬裁剪（见 CSS 注释）。 */}
                  <span>{purposeOf(capability.id)}</span>
                </span>
                <span
                  className="adl-plugin-archive__table-cell adl-plugin-archive__table-cell--status"
                  role="cell"
                >
                  <CapabilityStatusLabel
                    available={capability.available}
                    reason={capability.reason}
                    capabilityId={capability.id}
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
                <CopyButton
                  text={plugin.id}
                  size={12}
                  className="adl-plugin-archive__id-copy"
                  tooltip={t.pluginCopyId}
                  tooltipCopied={t.pluginIdCopied}
                  nativeTooltip
                />
                <span className="adl-plugin-archive__id-text" title={plugin.id}>
                  {plugin.id}
                </span>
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

/** 详情区动作按钮：当前状态高亮（aria-pressed）。 */
function StatusActionButton({
  label,
  icon,
  active,
  disabled,
  onClick,
}: {
  label: string;
  icon: React.ReactNode;
  active: boolean;
  disabled?: boolean;
  onClick: () => void;
}) {
  const tone = active ? ' adl-btn--primary-soft' : ' adl-btn--neutral-soft';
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

/**
 * 能力可用性标注。
 *
 * 可用时**不渲染任何内容**：「本环境可用」这类正向文案在每一行重复出现只是噪音，
 * 用户的注意力该落在真正的异常上（用户 2026-12-08 要求）。
 *
 * 不可用时给一个圆形警告图标；悬停展开项目的「说明卡」（`HintCard`，与设置页的
 * `?` 提示同一个组件与版式，而不是轻量 tooltip），卡片内含完整原因、「复制说明」
 * 按钮，方便用户把诊断交给插件作者。
 */
function CapabilityStatusLabel({
  available,
  reason,
  capabilityId,
}: {
  available: boolean;
  reason: CapabilityAvailability['reason'];
  /** 仅用于无障碍名称与复制内容里指明是哪条能力。 */
  capabilityId?: string;
}) {
  const { t } = useTCopy();
  if (available) {
    return null;
  }
  const detail = reason
    ? reason === 'NOT_SUPPORTED_IN_BROWSER'
      ? t.pluginUnavailableNotSupportedInBrowser
      : t.pluginUnavailableGeneric
    : t.pluginUnavailableGeneric;
  const copyText = capabilityId ? `${capabilityId}: ${detail}` : detail;
  const ariaLabel = capabilityId
    ? `${capabilityId}: ${t.pluginCapabilityWarningTitle}`
    : t.pluginCapabilityWarningTitle;
  return (
    <HintCardTrigger
      placement="right"
      content={
        <div className="adl-capability-warning">
          <div className="adl-capability-warning__title">{t.pluginCapabilityWarningTitle}</div>
          <div className="adl-capability-warning__body">{detail}</div>
          {/* 能力标识与复制按钮同一行：标识吃掉剩余宽度，复制固定在最右端。 */}
          <div className="adl-capability-warning__idrow">
            {capabilityId ? (
              <span className="adl-capability-warning__id">{capabilityId}</span>
            ) : null}
            <CopyButton
              text={copyText}
              size={12}
              className="adl-capability-warning__copy"
              tooltip={t.pluginCapabilityCopyDetail}
              tooltipCopied={t.pluginIdCopied}
              nativeTooltip
            />
          </div>
        </div>
      }
    >
      <span className="adl-plugin-archive__table-warning" role="img" aria-label={ariaLabel}>
        <IconAlertCircle size={14} decorative />
      </span>
    </HintCardTrigger>
  );
}
