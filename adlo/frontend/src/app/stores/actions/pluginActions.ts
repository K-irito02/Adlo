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
  };
}
