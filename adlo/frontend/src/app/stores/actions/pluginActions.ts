import type { StoreState } from '../StoreState';
import type { StoreApi } from 'zustand';
import type { IpcResult, PluginSummary } from '@shared/ipc/plugin';
import { captureError, clearError } from '../shared';

const SCOPE = 'plugin';

export function createPluginActions(set: StoreApi<StoreState>['setState'], get: () => StoreState) {
  return {
    /** 从登记表刷新插件列表（面板挂载与导入后调用）。 */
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
     * 从本地目录导入插件；成功后就地刷新列表。
     *
     * 返回值原样交给调用方，供面板显示行内错误（例如清单不合法）。
     */
    importPlugin: async (sourcePath: string): Promise<IpcResult<PluginSummary>> => {
      clearError(get, SCOPE);
      const result = await window.digitalLife.plugin.importFolder(sourcePath);
      if (!result.ok) {
        return result;
      }
      set({ plugins: [...get().plugins, result.data] });
      return result;
    },
  };
}
