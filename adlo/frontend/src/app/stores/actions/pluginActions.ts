import type { StoreState } from '../StoreState';
import type { StoreApi } from 'zustand';
import type { IpcResult, PluginSummary } from '@shared/ipc/plugin';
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
  };
}
