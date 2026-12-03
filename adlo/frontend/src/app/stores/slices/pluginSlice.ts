import type { PluginSummary } from '@shared/ipc/plugin';
/** 插件登记表的只读镜像：面板列表与 tab 徽标共用同一份数据。 */
export interface PluginSlice {
  plugins: PluginSummary[];
  pluginsLoading: boolean;
}

export const createPluginSlice = (): PluginSlice => ({
  plugins: [],
  pluginsLoading: false,
});
