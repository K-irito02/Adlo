import type { PluginSummary } from '@shared/ipc/plugin';
import type { StoreState } from '../StoreState';

/** 插件登记表的只读镜像：面板列表与 tab 徽标共用同一份数据。 */
export interface PluginSlice {
  plugins: PluginSummary[];
  pluginsLoading: boolean;
  setPlugins: (plugins: PluginSummary[]) => void;
  setPluginsLoading: (loading: boolean) => void;
}

export const createPluginSlice = (
  set: (partial: Partial<StoreState> | ((state: StoreState) => Partial<StoreState>)) => void,
): PluginSlice => ({
  plugins: [],
  pluginsLoading: false,

  setPlugins: (plugins) => set({ plugins }),
  setPluginsLoading: (loading) => set({ pluginsLoading: loading }),
});
