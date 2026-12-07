## 范围

- scope：plugin-stores
- phase：r1
- rev：2
- 文件：`adlo/frontend/src/app/stores/slices/{pluginCategoryOrder,pluginCategorySlice,pluginCategoryDelete}.ts`、`adlo/frontend/src/app/stores/actions/pluginActions.ts`、`adlo/frontend/src/app/stores/StoreState.ts` 及其 `__tests__`（本轮只看 rev2 快照 + 工作区源码）。
- 未运行全量测试套件；测试有效性用删除性推演，并对本轮新增/修改的单文件用例实跑确认（`pluginCategoryDelete.test.ts` 9 条通过）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`pluginCategoryDelete.ts:85-107` 按节点键清理——`removedCategoryKeys` 覆盖级联内全部 `category:<id>`，`removedPluginKeys` 覆盖当前归属落在被删分类里的 `plugin:<id>`，两者在父级同级序列里一并剔除。本轮补齐了此前缺的回归保护：新增「drops the plugin keys of a removed category from unrelated sibling orders」（`pluginCategoryDelete.test.ts`），构造被删分类的 `plugin:<id>` 残留在 `other` 表里的场景。删除性推演：去掉 `!removedPluginKeys.has(entry)` 后该用例变红（已实跑，9 条用例在 8 通过 / 1 失败）。
  - 误删核对：`removed` 只含被删分类自身 + 后代（`pluginCategoryCascadeIds`），`category:other`、`plugin:other` 均不在两个移除集合内，未被删分类的条目保留。
  - 嵌套删除核对：删父 `tools` 时 `removedCategoryIds = ['tools','api','deep']`，三条自有顺序表整体丢弃、父级 `category:*` 全部摘除、归属清空，无死键残留。
- F2 已关闭：`pluginCategorySlice.ts:23-29`、`pluginCategoryDelete.ts:22`、`pluginCategoryOrder.ts:11-17` 均为「同级混合序列」口径；本轮把 `pluginCategorySlice.ts:15` 的**接口摘要注释**也改成「同级混合顺序（子目录 + 插件）」，与该字段注释一致。
- F3 已关闭：`parseSiblingKey` 已删除；全仓（含测试）检索零命中。`CATEGORY_NODE_KEY_PREFIX` / `PLUGIN_NODE_KEY_PREFIX` 保留导出且已有真实消费方（`pluginCategoryDelete.ts:3,91,97`），不再是死导出。
- F4 已关闭：`pluginCategoryPlacement.test.ts:21-30` 的用例注释已改为「建完会主动选中新分类（既有行为），因此这里不声称『不改写选中』」，并补 `expect(store.getState().selectedPluginCategoryId).toBe(category.id)`（`:29`）。删除性推演：删掉 `pluginActions.ts:375` 的 `selectedPluginCategoryId: category.id`，选中值会停在 `'tools'` → 断言变红。

## 新增发现

### F1 [severity: low] [category: 测试]（已修）

- 位置：`adlo/frontend/src/app/stores/slices/__tests__/pluginCategoryDelete.test.ts`
- 描述：`removedPluginKeys`（被删分类里的插件键）这条清洗此前没有用例触发——删掉它不会变红，属 F1 修复的一半未锁住。
- 证据：原有夹具里 `tools` / `deep` 两张表因键命中 `removed.has(key)` 被整体丢弃，`other` 表的插件未被删，过滤始终为空操作。
- 已修复：新增「drops the plugin keys of a removed category from unrelated sibling orders」，构造 `other` 表里残留被删分类插件 `plugin:<id>` 的场景。删除性推演：去掉 `!removedPluginKeys.has(entry)` 后该用例变红（已实跑）。

### F2 [severity: low] [category: 文档]（已修）

- 位置：`adlo/frontend/src/app/stores/slices/pluginCategorySlice.ts:15`
- 描述：接口摘要注释仍写「分类内插件顺序」，与字段的混合节点键语义不符。
- 已修复：改为「同级混合顺序（子目录 + 插件）」，与同文件字段注释及 `pluginCategoryOrder.ts` 模块头口径一致。

## 记录不修

- `pluginTreeModel.ts:53`「分类内插件按 `categoryOrder` 排序」属 plugin-tree scope；该句只描述插件子集，与混合序列不冲突，留待该 scope 判断是否补「子目录亦按同一序列」。
- `siblingKeysFor` 对「表里同一节点键重复」不去重（`kept` 可能带重复项）。`reinsert` 先摘除再插入，正常写入路径产不出重复，属损坏数据边界，沿用 rev1 保留。
- `movePluginCategoryNode` 对插件移动也一并 `persistField('adl:plugins.categories', …)`（值未变），多一次同值写盘；纯冗余，保留。
- `uiSlicePersistence.test.ts:52` 仍用裸 `'dev.example.demo'` 作为顺序表值，与本轮混合键格式不一致；`readStringArrayRecord` 只校验字符串数组，水合用例断言的是透传而非格式语义，故不构成错误，但后续可换成 `pluginNodeKey(...)` 保持一致。

## 结论

- 需修复项：0（F1/F2 已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
