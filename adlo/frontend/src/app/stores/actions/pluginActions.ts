import type { StoreState } from '../StoreState';
import type { StoreApi } from 'zustand';
import type { IpcResult, PluginSurface, PluginSummary, ActivationReport } from '@shared/ipc/plugin';
import { createId } from '@adlo/kernel';
import { persistField } from '../persisted/apply';
import { persist } from '../persisted/persist';
import {
  DEFAULT_PLUGIN_CATEGORY,
  type PluginCategory,
  type PluginStatusFilter,
} from '../slices/pluginCategorySlice';
import {
  applyPluginCategoryMove,
  type PluginCategoryMove,
  type PluginCategoryMoveError,
} from '../slices/pluginCategoryOrder';
import {
  deletePluginCategory,
  type PluginCategoryDeleteError,
} from '../slices/pluginCategoryDelete';
import { captureError, clearError } from '../shared';
import { pluginsZh } from '../../i18n/zh-CN/plugins';
import { pluginsEn } from '../../i18n/en-US/plugins';
import { resolveAppLanguage } from '../../i18n/resolveLanguage';

const SCOPE = 'plugin';

/**
 * 插件列表请求的代际计数（模块级，按频道分开）。
 *
 * 两个频道独立计数：`plugins`（登记表）与 `pluginBuiltins`（内置目录）。
 * 合并刷新 `refreshPluginLists` 会同时推进两个频道，因此它是「两个频道都更新」的请求。
 *
 * 守卫的目的：较早发出的 `plugin.list` 若晚于一次合并刷新落地，会把已卸载的插件行
 * 写回、而 `pluginBuiltins` 保持新值 —— 正好复现「插件行 + 同名墓碑」的中间态。
 * 共用同一个计数时两个频道会互相把对方判旧，因此这里按频道分开。
 */
let pluginListGeneration = 0;
let builtinListGeneration = 0;
/**
 * `refreshPlugins` 的在途请求数：`pluginsLoading` 直接由它派生。
 *
 * 不能「每个响应各自 set(false)」：旧响应被代际守卫丢弃时若顺手置 false，
 * 更新的请求还在路上，加载行会提前消失；反之若丢弃时不置 false，加载行会永久停留。
 */
let pluginListPending = 0;

/** 开始一次新的登记表请求，返回本次频道内代际。 */
function beginPluginListRequest(): number {
  pluginListGeneration += 1;
  return pluginListGeneration;
}

/** 该次登记表请求是否仍是最新一次。 */
function isLatestPluginListRequest(generation: number): boolean {
  return generation === pluginListGeneration;
}

/** 开始一次新的内置目录请求，返回本次频道内代际。 */
function beginBuiltinListRequest(): number {
  builtinListGeneration += 1;
  return builtinListGeneration;
}

/** 该次内置目录请求是否仍是最新一次。 */
function isLatestBuiltinListRequest(generation: number): boolean {
  return generation === builtinListGeneration;
}

/** 浏览器模式没有注入通道：把桥接的技术诊断换成用户能照做的句子（错误卡共用）。 */
function notSupportedMessage(get: () => StoreState): string {
  const dict =
    resolveAppLanguage(get().appInfo?.config?.language) === 'en-US' ? pluginsEn : pluginsZh;
  return dict.pluginUnavailableNotSupportedInBrowser;
}

export function createPluginActions(set: StoreApi<StoreState>['setState'], get: () => StoreState) {
  return {
    /**
     * [refreshPlugins - 从登记表刷新插件列表]
     * @reads 无
     * @writes pluginSlice.plugins, pluginSlice.pluginsLoading
     * @see shared/ipc/plugin.ts → plugin.list
     * @see mock-bridge.ts → plugin.list
     * @see preview-bridge/index.ts → plugin.list
     */
    refreshPlugins: async () => {
      const generation = beginPluginListRequest();
      pluginListPending += 1;
      set({ pluginsLoading: true });
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.list();
      // 无论本次响应是否被丢弃，都要结算在途计数：loading 只反映「还有请求在路上」。
      pluginListPending = Math.max(0, pluginListPending - 1);
      // 旧响应晚到：丢弃数据，避免把已卸载的插件行写回。
      if (!isLatestPluginListRequest(generation)) {
        set({ pluginsLoading: pluginListPending > 0 });
        return;
      }
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        set({ pluginsLoading: pluginListPending > 0 });
        return;
      }
      set({ plugins: result.data, pluginsLoading: pluginListPending > 0 });
    },

    /**
     * [importPlugin - 从本地目录导入插件并刷新列表]
     * @reads 无
     * @writes pluginSlice.plugins
     * @see shared/ipc/plugin.ts → plugin.importFolder
     * @see mock-bridge.ts → plugin.importFolder
     * @see preview-bridge/index.ts → plugin.importFolder
     */
    importPlugin: async (sourcePath: string): Promise<IpcResult<PluginSummary>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.importFolder(sourcePath);
      if (!result.ok) {
        return result;
      }
      await get().refreshPlugins();
      return result;
    },

    /**
     * [setPluginStatus - 变更插件生命周期状态]
     * @reads 无
     * @writes pluginSlice.plugins
     * @see shared/ipc/plugin.ts → plugin.setStatus
     * @see mock-bridge.ts → plugin.setStatus
     * @see preview-bridge/index.ts → plugin.setStatus
     */
    setPluginStatus: async (
      id: string,
      status: PluginSummary['status'],
    ): Promise<IpcResult<PluginSummary>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.setStatus(id, status);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return result;
      }
      await get().refreshPlugins();
      return result;
    },

    /**
     * [setPluginGrants - 逐项授予 / 撤销插件授权]
     * @reads 无
     * @writes pluginSlice.plugins
     * @see shared/ipc/plugin.ts → plugin.setGrants
     * @see mock-bridge.ts → plugin.setGrants
     * @see preview-bridge/index.ts → plugin.setGrants
     */
    setPluginGrants: async (id: string, grants: string[]): Promise<IpcResult<PluginSummary>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.setGrants(id, grants);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return result;
      }
      await get().refreshPlugins();
      return result;
    },

    /**
     * [clearPluginData - 清空某插件的私有存储（保留登记项、授权与副本）]
     * @reads 无
     * @writes 无（插件数据在宿主持久层，下一次 refresh 读回）
     * @see shared/ipc/plugin.ts → plugin.clearStorage
     * @see mock-bridge.ts → plugin.clearStorage
     * @see preview-bridge/index.ts → plugin.clearStorage
     */
    clearPluginData: async (id: string): Promise<IpcResult<number>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.clearStorage(id);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
      }
      return result;
    },

    /**
     * [refreshPluginLists - 并发拉取「登记表 + 内置目录」并一次性写入]
     *
     * 卸载 / 恢复会同时改动这两份数据：分两次顺序 set 时，两次渲染之间会短暂出现
     * 「登记表已空但墓碑还没来」（左侧树闪成空态）或「插件已回来但墓碑还在」
     * （同一插件显示成两行）的中间帧——用户可见的闪烁。这里两个请求并发发出，
     * 结果合并进**一次** `set`，渲染层只看到最终形状。
     *
     * 刻意不置 `pluginsLoading`：卸载最后一个插件后 `plugins` 会变空，
     * 置 loading 会让 `loading && plugins.length === 0` 的分支把整棵树换成加载行。
     * 这里只做数据写入，loading 语义归 `refreshPlugins`（首屏加载用）。
     * @reads 无
     * @writes pluginSlice.plugins, pluginSlice.pluginBuiltins
     * @see shared/ipc/plugin.ts → plugin.list
     * @see shared/ipc/plugin.ts → plugin.listBuiltin
     */
    refreshPluginLists: async (): Promise<void> => {
      // 合并刷新同时推进两个频道：它之后落定的旧单频道响应应当被丢弃。
      const pluginsGeneration = beginPluginListRequest();
      const builtinsGeneration = beginBuiltinListRequest();
      clearError(get, SCOPE);
      const [pluginsResult, builtinsResult] = await Promise.all([
        window.digitalLife.plugin.list(),
        window.digitalLife.plugin.listBuiltin(),
      ]);
      // 两边都失败时保持原状并报错；单边失败只更新成功的那一份，避免误清空。
      if (!pluginsResult.ok && !builtinsResult.ok) {
        captureError(get, pluginsResult.error, SCOPE);
        return;
      }
      const patch: Partial<StoreState> = {};
      if (pluginsResult.ok) {
        patch.plugins = pluginsResult.data;
      }
      if (builtinsResult.ok) {
        patch.pluginBuiltins = builtinsResult.data;
      }
      // 两个频道各自判最新：任一频道已被更新的请求接管就跳过该频道的写入，
      // 但另一频道仍可落地（单边失败语义与代际守卫互不干扰）。
      if (!isLatestPluginListRequest(pluginsGeneration)) {
        delete patch.plugins;
      }
      if (!isLatestBuiltinListRequest(builtinsGeneration)) {
        delete patch.pluginBuiltins;
      }
      if (!pluginsResult.ok) {
        captureError(get, pluginsResult.error, SCOPE);
      }
      if (!builtinsResult.ok) {
        captureError(get, builtinsResult.error, SCOPE);
      }
      if (Object.keys(patch).length === 0) {
        return;
      }
      set(patch);
    },

    /**
     * [uninstallPlugin - 卸载插件并刷新列表]
     *
     * 内置插件卸载后要在登记表里留下墓碑，界面据此提供「恢复」入口。墓碑状态住在
     * `pluginBuiltins` 里，因此这里必须**同时**刷新内置目录：只刷 `plugins` 会让
     * 卸载后的内置插件从界面彻底消失、没有任何恢复入口（用户反馈）。
     *
     * 两份数据经 `refreshPluginLists` 一次性写入：分两次 set 会让左侧树闪一下空态。
     * @reads 无
     * @writes pluginSlice.plugins, pluginSlice.pluginBuiltins
     * @see shared/ipc/plugin.ts → plugin.uninstall
     * @see mock-bridge.ts → plugin.uninstall
     * @see preview-bridge/index.ts → plugin.uninstall
     */
    uninstallPlugin: async (id: string): Promise<IpcResult<void>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.uninstall(id);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return result;
      }
      await get().refreshPluginLists();
      return result;
    },

    /**
     * [togglePluginCategoryExpanded - 展开/折叠单个分类（目录模式，票 10）]
     * @reads pluginCategorySlice.pluginCategoryExpanded
     * @writes pluginCategorySlice.pluginCategoryExpanded（持久化 adl:plugins.categoryExpanded）
     */
    togglePluginCategoryExpanded: (categoryId: string) => {
      const current = get().pluginCategoryExpanded;
      const next = { ...current, [categoryId]: !(current[categoryId] ?? true) };
      set(persistField('adl:plugins.categoryExpanded', next));
    },

    /**
     * [setAllPluginCategoriesExpanded - 全部展开/折叠（含嵌套目录，票 10）]
     * @reads pluginCategorySlice.pluginCategories
     * @writes pluginCategorySlice.pluginCategoryExpanded（持久化 adl:plugins.categoryExpanded）
     */
    setAllPluginCategoriesExpanded: (expanded: boolean) => {
      const byCategory: Record<string, boolean> = {};
      // 默认分类始终参与；用户分类逐个写入，缺省的嵌套目录按同一值展开。
      byCategory[DEFAULT_PLUGIN_CATEGORY] = expanded;
      for (const category of get().pluginCategories) {
        byCategory[category.id] = expanded;
      }
      set(persistField('adl:plugins.categoryExpanded', byCategory));
    },

    /**
     * [movePluginCategoryNode - 应用一次拖拽重排（票 11），返回错误码或 null]
     * @reads pluginCategories, pluginCategoryByPlugin, pluginCategoryOrder, plugins
     * @writes 分类/归属/顺序三条持久化键
     */
    movePluginCategoryNode: (move: PluginCategoryMove): PluginCategoryMoveError | null => {
      const state = get();
      const result = applyPluginCategoryMove(
        {
          pluginCategories: state.pluginCategories,
          pluginCategoryByPlugin: state.pluginCategoryByPlugin,
          pluginCategoryOrder: state.pluginCategoryOrder,
          pluginIds: state.plugins.map((plugin) => plugin.id),
        },
        move,
      );
      if (!result.ok) {
        return result.error;
      }
      // 分类与顺序分别落盘；归属键只在插件移动时变化。
      set({
        ...persistField('adl:plugins.categories', result.state.pluginCategories),
        ...persistField('adl:plugins.categoryByPlugin', result.state.pluginCategoryByPlugin),
        ...persistField('adl:plugins.categoryOrder', result.state.pluginCategoryOrder),
      });
      return null;
    },

    /**
     * [renamePluginCategory - 重命名分类（票 16）]
     * @writes pluginCategories（持久化 adl:plugins.categories）
     */
    renamePluginCategory: (categoryId: string, name: string): boolean => {
      const trimmed = name.trim();
      const categories = get().pluginCategories;
      if (!trimmed || categoryId === DEFAULT_PLUGIN_CATEGORY) {
        return false;
      }
      if (!categories.some((category) => category.id === categoryId)) {
        return false;
      }
      const nextCategories = categories.map((category) =>
        category.id === categoryId ? { ...category, name: trimmed } : category,
      );
      set(persistField('adl:plugins.categories', nextCategories));
      return true;
    },

    /**
     * [deletePluginCategoryNode - 删除分类及其所有嵌套子目录（票 16）]
     *
     * 分类下的插件不删除，移入默认分类（清掉归属映射）；操作不可撤销。
     * @reads pluginCategories, pluginCategoryByPlugin, pluginCategoryOrder
     * @writes 分类/归属/顺序三条持久化键，选中分类按需清空
     */
    deletePluginCategoryNode: (categoryId: string): PluginCategoryDeleteError | null => {
      const state = get();
      const result = deletePluginCategory(
        {
          pluginCategories: state.pluginCategories,
          pluginCategoryByPlugin: state.pluginCategoryByPlugin,
          pluginCategoryOrder: state.pluginCategoryOrder,
        },
        categoryId,
      );
      if (!result.ok) {
        return result.error;
      }
      // 被删除的分类若正处于选中态，清空选中避免指向不存在的节点。
      const selected =
        state.selectedPluginCategoryId &&
        result.removedCategoryIds.includes(state.selectedPluginCategoryId)
          ? null
          : state.selectedPluginCategoryId;
      set({
        ...persistField('adl:plugins.categories', result.state.pluginCategories),
        ...persistField('adl:plugins.categoryByPlugin', result.state.pluginCategoryByPlugin),
        ...persistField('adl:plugins.categoryOrder', result.state.pluginCategoryOrder),
        selectedPluginCategoryId: selected,
      });
      return null;
    },

    /**
     * [togglePluginStatusFilter - 切换一个状态筛选档（票 13，多选可取消）]
     * @reads pluginCategorySlice.pluginStatusFilter
     * @writes pluginCategorySlice.pluginStatusFilter（持久化 adl:plugins.statusFilter）
     */
    togglePluginStatusFilter: (filter: PluginStatusFilter) => {
      const next = new Set(get().pluginStatusFilter);
      if (next.has(filter)) {
        next.delete(filter);
      } else {
        next.add(filter);
      }
      // Set 不能直接 JSON 序列化；落盘为数组（与读侧 readStringSet 成对）。
      persist('adl:plugins.statusFilter', [...next] as never);
      set({ pluginStatusFilter: next });
    },

    /**
     * [setPluginSearchQuery - 搜索模式的查询串（瞬态，不持久化）]
     * @writes pluginCategorySlice.pluginSearchQuery
     */
    setPluginSearchQuery: (query: string) => {
      set({ pluginSearchQuery: query });
    },

    /**
     * [selectPluginCategory - 选中目录模式下的分类（瞬态，票 14 归属依据）]
     * @writes pluginCategorySlice.selectedPluginCategoryId
     */
    selectPluginCategory: (categoryId: string | null) => {
      set({ selectedPluginCategoryId: categoryId });
    },

    /**
     * [addPluginCategory - 新建分类（票 14）]
     *
     * 父级来源，按优先级：
     * 1. `explicitParentId` 显式给出（`null` = 强制顶层）；调用方已经知道该建在哪，
     *    不应依赖（也不应改写）当前的树选中态；
     * 2. 否则取当前选中分类 → 在其下建嵌套子目录（**含默认分类**：默认分类也是用户
     *    可见的顶层文件夹，必须能在它下面建子目录）；
     * 3. 没有任何选中 → 顶层目录。
     * 新增后自动展开并选中。
     * @reads selectedPluginCategoryId
     * @writes pluginCategories（持久化 adl:plugins.categories）、pluginCategoryExpanded
     */
    addPluginCategory: (name: string, explicitParentId?: string | null): PluginCategory => {
      const trimmed = name.trim();
      // undefined = 未指定，回退到当前选中；null = 调用方明确要求顶层。
      const candidate =
        explicitParentId !== undefined ? explicitParentId : get().selectedPluginCategoryId;
      // 悬空父级（分类已被删除）不能让新分类凭空消失：退回顶层。
      const parentId =
        candidate === null || candidate === DEFAULT_PLUGIN_CATEGORY
          ? candidate
          : get().pluginCategories.some((category) => category.id === candidate)
            ? candidate
            : null;
      const category: PluginCategory = {
        // 当前实现复用 kernel `createId` 生成 id（与既有工具同源）。
        id: createId('cat'),
        name: trimmed,
        parent: parentId,
      };
      const nextCategories = [...get().pluginCategories, category];
      const nextExpanded = { ...get().pluginCategoryExpanded, [category.id]: true };
      if (parentId) {
        // 展开父分类，确保新子目录可见。
        nextExpanded[parentId] = true;
      }
      set({
        ...persistField('adl:plugins.categories', nextCategories),
        ...persistField('adl:plugins.categoryExpanded', nextExpanded),
        selectedPluginCategoryId: category.id,
      });
      return category;
    },

    /**
     * [assignPluginToCategory - 把插件归入某分类（票 14：导入后落到选中分类）]
     * @writes pluginCategoryByPlugin（持久化 adl:plugins.categoryByPlugin）
     */
    assignPluginToCategory: (pluginId: string, categoryId: string) => {
      // 默认分类不落盘（缺省即默认）；未知分类直接忽略，避免写入悬空归属。
      if (categoryId === DEFAULT_PLUGIN_CATEGORY) {
        return;
      }
      const known = get().pluginCategories.some((category) => category.id === categoryId);
      if (!known) {
        return;
      }
      const nextByPlugin = { ...get().pluginCategoryByPlugin, [pluginId]: categoryId };
      set(persistField('adl:plugins.categoryByPlugin', nextByPlugin));
    },

    /**
     * [setPluginToolbarVisible - 切换某宿主（中栏 / 右侧面板）的插件工具栏可见性]
     * @reads pluginToolbarVisible
     * @writes pluginToolbarVisible（持久化 adl:plugins.toolbarVisible）
     */
    setPluginToolbarVisible: (pluginId: string, surface: PluginSurface, visible: boolean) => {
      // 缺省视作两个宿主都不显示；只覆盖被点的那一处，另一处保持原值。
      const current = get().pluginToolbarVisible[pluginId] ?? { center: false, panel: false };
      const next = {
        ...get().pluginToolbarVisible,
        [pluginId]: { ...current, [surface]: visible },
      };
      set(persistField('adl:plugins.toolbarVisible', next));
    },

    /**
     * [togglePluginTabActivation - 切换某标签页对该插件的激活状态]
     *
     * 后端返回该标签页当前激活插件的全量列表，前端据此整表覆盖（不做增量），
     * 避免两端各自加减导致漂移。浏览器模式桥接返回 NOT_SUPPORTED：
     * 按本文件既定模式 captureError 后返回，不抛异常；面板据错误卡展示。
     * @reads pluginTabActivation
     * @writes pluginTabActivation[tabId]
     * @see shared/ipc/plugin.ts → plugin.toggleActivation
     */
    togglePluginTabActivation: async (
      pluginId: string,
      tabId: string,
    ): Promise<IpcResult<ActivationReport>> => {
      const list = get().pluginTabActivation[tabId] ?? [];
      const active = !list.includes(pluginId);
      const result = await window.digitalLife.plugin.toggleActivation(pluginId, tabId, active);
      if (!result.ok) {
        // 浏览器模式的 NOT_SUPPORTED 是技术诊断，先换成可操作文案再入错误卡；
        // 其余错误保留后端原文。所有消费方共用这一处映射。
        const error =
          result.error.code === 'NOT_SUPPORTED'
            ? { ...result.error, message: notSupportedMessage(get) }
            : result.error;
        captureError(get, error, SCOPE);
        return result;
      }
      set({
        pluginTabActivation: {
          ...get().pluginTabActivation,
          [tabId]: result.data.plugins,
        },
      });
      return result;
    },

    /**
     * [syncTabActivation - 从后端重读某标签页的激活列表]
     *
     * 挂起会销毁 WebView 并清掉后端激活表；标签恢复重建后必须回读一次，
     * 否则前端仍显示"已激活"图标而实际没有生效的插件。
     * 读失败静默忽略——这是对齐动作，不值得弹错误卡。
     * @writes pluginTabActivation[tabId]
     * @see shared/ipc/plugin.ts → plugin.activePluginsForTab
     */
    syncTabActivation: async (tabId: string) => {
      const result = await window.digitalLife.plugin.activePluginsForTab(tabId);
      if (!result.ok) {
        return;
      }
      set({ pluginTabActivation: { ...get().pluginTabActivation, [tabId]: result.data } });
    },

    /**
     * [pruneTabActivation - 标签被销毁/关闭时丢弃其激活条目]
     *
     * 挂起（browserPool.destroyTab → browser_destroy_tab）已让后端清掉激活，
     * 前端若不删就会留下指向不存在激活的陈旧图标。
     * @writes pluginTabActivation（移除 tabId 键）
     */
    pruneTabActivation: (tabId: string) => {
      if (!(tabId in get().pluginTabActivation)) {
        return;
      }
      const { [tabId]: _removed, ...rest } = get().pluginTabActivation;
      set({ pluginTabActivation: rest });
    },

    /**
     * [refreshBuiltinPlugins - 拉取内置插件目录（含墓碑状态）]
     * @writes pluginBuiltins
     * @see shared/ipc/plugin.ts → plugin.listBuiltin
     */
    refreshBuiltinPlugins: async () => {
      const generation = beginBuiltinListRequest();
      const result = await window.digitalLife.plugin.listBuiltin();
      // 旧响应晚到：丢弃，避免把已被恢复掉的墓碑写回。
      if (!isLatestBuiltinListRequest(generation)) {
        return;
      }
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return;
      }
      set({ pluginBuiltins: result.data });
    },

    /**
     * [restorePlugin - 恢复被卸载的内置插件，并刷新插件与目录列表]
     *
     * 与卸载同理：两份数据必须一次性写入，否则会先出现「墓碑 + 插件同名两行」的
     * 中间帧（用户可见的闪烁）。
     * @writes pluginSlice.plugins, pluginSlice.pluginBuiltins
     * @see shared/ipc/plugin.ts → plugin.restore
     */
    restorePlugin: async (id: string): Promise<IpcResult<PluginSummary>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.restore(id);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return result;
      }
      await get().refreshPluginLists();
      return result;
    },
  };
}
