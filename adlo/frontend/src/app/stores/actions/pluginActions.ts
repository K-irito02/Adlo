import type { StoreState } from '../StoreState';
import type { StoreApi } from 'zustand';
import type { IpcResult, PluginSummary } from '@shared/ipc/plugin';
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

const SCOPE = 'plugin';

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
      set({ pluginsLoading: true });
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.list();
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        set({ pluginsLoading: false });
        return;
      }
      set({ plugins: result.data, pluginsLoading: false });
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
     * @reads pluginSlice.plugins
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
     * [recordPluginConsent - 记录用户同意的能力集合]
     * @reads 无
     * @writes pluginSlice.plugins
     * @see shared/ipc/plugin.ts → plugin.recordConsent
     * @see mock-bridge.ts → plugin.recordConsent
     * @see preview-bridge/index.ts → plugin.recordConsent
     */
    recordPluginConsent: async (
      id: string,
      grants: string[],
    ): Promise<IpcResult<PluginSummary>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.recordConsent(id, grants);
      if (!result.ok) {
        captureError(get, result.error, SCOPE);
        return result;
      }
      await get().refreshPlugins();
      return result;
    },

    /**
     * [setPluginGrants - 逐项撤销插件授权]
     * @reads pluginSlice.plugins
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
     * [reconsentPlugin - 手动「重新确认权限」：清授权 + 置禁用，副本与存储保留]
     * @reads 无
     * @writes pluginSlice.plugins
     * @see shared/ipc/plugin.ts → plugin.reconsent
     * @see mock-bridge.ts → plugin.reconsent
     * @see preview-bridge/index.ts → plugin.reconsent
     */
    reconsentPlugin: async (id: string): Promise<IpcResult<PluginSummary>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.reconsent(id);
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
     * [uninstallPlugin - 卸载插件并刷新列表]
     * @reads 无
     * @writes pluginSlice.plugins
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
      await get().refreshPlugins();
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
     * 未选中分类 → 顶层目录；选中分类 → 该分类下的嵌套子目录。新增后自动展开并选中。
     * @reads selectedPluginCategoryId
     * @writes pluginCategories（持久化 adl:plugins.categories）、pluginCategoryExpanded
     */
    addPluginCategory: (name: string): PluginCategory => {
      const trimmed = name.trim();
      const parent = get().selectedPluginCategoryId;
      // 归属：选中一个非默认分类时作为其嵌套子目录，否则作为顶层目录。
      const parentId = parent && parent !== DEFAULT_PLUGIN_CATEGORY ? parent : null;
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
  };
}
