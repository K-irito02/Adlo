import type { StoreState } from '../StoreState';
import type { StoreApi } from 'zustand';
import type { IpcResult, PluginSummary } from '@shared/ipc/plugin';
import { persistField } from '../persisted/apply';
import { persist } from '../persisted/persist';
import { DEFAULT_PLUGIN_CATEGORY, type PluginStatusFilter } from '../slices/pluginCategorySlice';
import {
  applyPluginCategoryMove,
  type PluginCategoryMove,
  type PluginCategoryMoveError,
} from '../slices/pluginCategoryOrder';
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
  };
}
