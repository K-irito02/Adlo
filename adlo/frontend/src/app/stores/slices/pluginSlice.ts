import type { BuiltinPluginEntry, PluginSummary } from '@shared/ipc/plugin';
/** 插件登记表的只读镜像：面板列表与 tab 徽标共用同一份数据。 */
export interface PluginSlice {
  plugins: PluginSummary[];
  pluginsLoading: boolean;
  /** 每宿主的工具栏可见性；键 = 插件 id，缺省视为都不显示。 */
  pluginToolbarVisible: Record<string, { center: boolean; panel: boolean }>;
  /** 标签页 → 已激活插件 id；运行时状态，不持久化。 */
  pluginTabActivation: Record<string, string[]>;
  /** 内置插件目录（含已卸载的），供「恢复」入口使用。 */
  pluginBuiltins: BuiltinPluginEntry[];
}

export const createPluginSlice = (): PluginSlice => ({
  plugins: [],
  pluginsLoading: false,
  pluginToolbarVisible: {},
  pluginTabActivation: {},
  pluginBuiltins: [],
});
