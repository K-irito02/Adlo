## 范围

- scope：plugin-stores
- phase：r2
- rev：2
- 文件：`manifest-rev2.md` §plugin-stores（10）全部 `*-rev2.diff` 快照 + 工作区源码。
- 实跑（单文件级）：`pluginCategoryDelete.test.ts`、`pluginCategoryOrder.test.ts`、`pluginCategoryPlacement.test.ts`、`siblingMatrix.test.ts`、`pluginActions.test.ts` 共 63 条全绿（`node scripts/run-vitest.mjs run …`）。未起 dev server，无遗留进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 F1（`removedPluginKeys` 无用例锁）在 R1 已由新增「drops the plugin keys of a removed category from unrelated sibling orders」关闭；本轮核对 rev2 未回退：`pluginCategoryDelete.ts:85-107` 仍按 `category:<id>` / `plugin:<id>` 前缀过滤，用例仍构造「被删分类插件键残留在其它表」场景。删除性推演：去掉 `!removedPluginKeys.has(entry)` 后该用例变红（R1 已实跑）。
- R1 F2（`pluginCategorySlice.ts:15` 摘要「同级混合顺序」）已关闭，rev2 未改回「分类内插件顺序」。
- R1 F3（删 `parseSiblingKey`）、F4（`pluginCategoryPlacement.test.ts` 选中断言）均未回退：全仓 `parseSiblingKey` 零命中；`pluginCategoryPlacement.test.ts:29` 仍断言 `selectedPluginCategoryId === category.id`。

## 新增发现

- 无。rev2 该 scope 的 diff 与 rev1 相同（`pluginCategoryDelete.ts` / `pluginCategorySlice.ts` / `StoreState.ts` 无新增改动），不存在修复引入的回归。

## 记录不修

- `removedPluginKeys` 只覆盖 `pluginCategoryByPlugin` 中仍映射到被删分类的插件；「映射已清但顺序表仍残留 `plugin:<id>`」的脏数据极端情形不覆盖，沿用 R1。
- `siblingKeysFor` 对同一节点键重复不去重（正常写入路径产不出重复），沿用 R1。
- `movePluginCategoryNode` 对插件移动也 `persistField('adl:plugins.categories', …)`（值未变），纯冗余，沿用 R1。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
