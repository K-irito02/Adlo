/** 插件分类（目录模式树节点）。默认分类固定存在、不可删除。 */
export interface PluginCategory {
  id: string;
  name: string;
  /** 父分类 id；`null` 表示顶层分类。 */
  parent: string | null;
}

/** 默认分类 id：始终存在，删除流程不可移除（见票 14）。 */
export const DEFAULT_PLUGIN_CATEGORY = 'default';

/** 插件状态筛选档位（票 13，多选）。 */
export type PluginStatusFilter = 'enabled' | 'stopped' | 'disabled';

/** 插件目录模式的树模型：分类 + 插件归属 + 展开态 + 同级混合顺序（子目录 + 插件）。持久化见 `adl:plugins.*`。 */
export interface PluginCategorySlice {
  /** 用户创建的分类（不含默认分类；默认分类由宿主始终合成）。顺序即顶层分类顺序。 */
  pluginCategories: PluginCategory[];
  /** 插件 → 分类归属；缺省视为默认分类。 */
  pluginCategoryByPlugin: Record<string, string>;
  /** 分类展开态（键 = 分类 id）；缺省按展开处理。 */
  pluginCategoryExpanded: Record<string, boolean>;
  /**
   * 同级顺序（键 = 分类 id，值 = `category:<id>` / `plugin:<id>` 混合节点键序列）。
   *
   * 子目录与插件共用一条顺序，拖拽可让插件排到子目录之上。没有该键时按默认顺序：
   * **子目录在前、插件在后**；存在顺序表时未列入的同级项按 `siblingKeysFor` 的规则
   * 以默认顺序插入同类区域（插件按登记表顺序定位；已拖拽混合顺序保持不变）。
   */
  pluginCategoryOrder: Record<string, string[]>;
  /** 搜索模式的状态多选筛选（票 13）；空集表示不筛选。持久化见 `adl:plugins.statusFilter`。 */
  pluginStatusFilter: Set<PluginStatusFilter>;
  /** 搜索模式的查询串（瞬态，不持久化；按名称或标识过滤）。 */
  pluginSearchQuery: string;
  /** 目录模式下选中的分类（瞬态，不持久化；决定「添加插件/新建分类」的归属）。 */
  selectedPluginCategoryId: string | null;
}

export const createPluginCategorySlice = (): PluginCategorySlice => ({
  pluginCategories: [],
  pluginCategoryByPlugin: {},
  pluginCategoryExpanded: {},
  pluginCategoryOrder: {},
  pluginStatusFilter: new Set<PluginStatusFilter>(),
  pluginSearchQuery: '',
  selectedPluginCategoryId: null,
});
