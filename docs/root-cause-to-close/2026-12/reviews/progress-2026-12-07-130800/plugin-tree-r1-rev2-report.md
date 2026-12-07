## 范围

- scope：plugin-tree
- phase：r1
- rev：2
- 文件：`manifest-rev2.md` §plugin-tree (30) 全部 `*-rev2.diff` 快照 + 工作区源码；未复核 rev1 快照，未审 `docs/**`。
- 实跑（单文件级）：`FlatEntryList.test.tsx`、`usePluginTreeDnd.test.tsx`、`nestedAnchor.test.tsx`、`PluginTree.test.tsx`、`PluginsPanel.test.tsx`、`PluginList.test.tsx`、`fileTree.test.tsx`；另跑 `plugins + tree + file-tree + multi-workspace + styles` 共 45 个文件 370 条（全绿）。未起 dev server，无占用端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 已关闭。** `entries.findIndex((e) => e.key === selectedKey)` 取代行内序号；新用例选 `k100`（真实下标 104），改回序号会切掉该行、`getByText` 失败。
- **F2 未关闭 → 本轮已修。** 组内行序已按 `siblingKeysFor`，但**组序**仍按插件登记表首次出现推导。已改为与 `buildPluginTree` 同源：默认分类在前 → 顶层分类按分类表顺序 → 子目录按同级序列深度优先；归属悬空的插件归并进默认分类。新增 `__tests__/PluginList.test.tsx` 四条用例（组序、嵌套组序、悬空归属、同名分类不撞 key），删除性推演：把组序改回登记表顺序有 2 条变红（已实跑）。
- **F3 已关闭（本组件）。** `SectionHeader` 名称固定 + `aria-expanded` + `title`。
- **F4 未关闭 → 本轮已修。** 插入分支的环校验已上提为 `isSelfOrDescendant`，「放入（into）」中间带此前完全没有校验。现已覆盖：分类拖到自身 / 后代分类行中央 → `invalid` 且不产生 move。新增用例「rejects dropping a category onto the middle of itself or a descendant」，删除性推演：短路该校验后变红（已实跑）。
- **F5 未关闭 → 本轮已修。** 7 处注释全部改准：吸顶头→段头、「完全一致」→「定为基线、有意改两处」、`PluginsPanel` 状态行限定为「主区内」、「chevron 才负责展开」→「行本体也会切换」、`SectionTreeShell` 共用面板清单收敛为文件/变更、`MultiWorkspaceTreeShell` 删掉「终端面板」、`computeTopLevelInsert` 删掉「只有分类能走这条路径」。
- **F6 已关闭。** 外层 `role="group"` + `labels.treeLabel`。
- **F7 已关闭。** 缝隙用例改为真实 rect（0–40 / 46–86）并断言 `kind` / `categoryId`；段头断言属性在自身；`seedStore` 用混合键；两条新增用例（分类行只有分类菜单、占位原因顺序）均成立。

## 新增发现

### F1 [severity: medium] [category: 正确性]（rev1 F2 未关闭的部分）

- 位置：`adlo/frontend/src/app/features/plugins/PluginList.tsx:142-150`（旧实现）
- 描述：组序按 `plugins` 登记表首次出现推导，两模式切换时分组位置跳变；注释却写「组序与组内行序都跟随 `categoryOrder`」。
- 已修复：组序改为与 `buildPluginTree` 同源（默认分类 → 顶层分类表顺序 → 子目录同级序），并用同一 `siblingKeysFor` 派生；注释同步。新增 4 条用例，删除性推演通过。

### F2 [severity: medium] [category: 正确性]（rev1 F4 未关闭的部分）

- 位置：`adlo/frontend/src/app/features/plugins/usePluginTreeDnd.ts:242-253`
- 描述：「放入（into）」中间带对分类 payload 完全不校验环，拖到自身 / 后代分类行中央会亮「放入」高亮但被 store 静默拒绝。
- 已修复：抽出 `isSelfOrDescendant`，插入与放入两条路径共用；中间带命中自身/后代时返回 `invalid`。新增用例并实跑删除性推演（短路校验即变红）。

### F3 [severity: medium] [category: 正确性]（本轮修复引入的回归）

- 位置：`adlo/frontend/src/app/features/plugins/usePluginTreeDnd.ts:328-351`
- 描述：rev1 新增的「缝隙 → 最近行」兜底在最近行算出**非法落点**（无 move）时丢弃结果、继续落到「树外空白」，把嵌套分类静默 `new-root` 提升到顶层。
- 已修复：改为 `if (computed) return computed;`——非法也原样返回指示器，不回落。新增用例（嵌套分类拖到自身行旁缝隙 → 不产生 move）并实跑删除性推演。

### F4 [severity: medium] [category: 设计]（rev1 F3 的共享原语残留）

- 位置：`adlo/frontend/src/app/features/file-tree/TreeNodeRow.tsx:107-120`
- 描述：展开按钮 `aria-label={isExpanded ? collapseLabel : expandLabel}` 与 `aria-expanded` 并存，违反仓库 a11y 约束；`PluginTree` 本轮成为该原语的消费方，插件树每个嵌套子分类行都命中。
- 已修复：`aria-label` 固定为 `expandLabel`，状态交 `aria-expanded`，视觉提示走 `title`。新增 `fileTree.test.tsx` 用例断言展开/折叠前后 `aria-label` 恒为 `Expand`、`aria-expanded` 与 `title` 正确切换；实跑删除性推演（改回按状态取名即变红）。

### F5 [severity: low] [category: 文档]（rev1 F5 未删干净的部分）

- 位置：`pluginTreeModel.ts:25`、`pluginTreeModel.ts:49`、`PluginsPanel.tsx:889`、`fileTree.utils.ts:55`、`SectionTreeShell.tsx:7-10`、`MultiWorkspaceTreeShell.tsx:25-26`、`usePluginTreeDnd.ts:44-49`
- 描述：7 处注释与实现/事实不符（吸顶头已不存在、「完全一致」与「空分类刻意保留」自相矛盾、「全界面只有这一处」、chevron 独占展开、共用面板清单多列两项、终端面板不经过该包装、函数内就有插件分支却说「只有分类」）。
- 已修复：逐条改为实际行为。

### F6 [severity: low] [category: 正确性]（本轮修复引入）

- 位置：`adlo/frontend/src/app/features/plugins/PluginList.tsx:144-151、171-177`
- 描述：分隔行 key 用展示路径 `sep:${path}`，同层同名分类 / 不同层同路径会撞 React key；悬空归属回落成「默认分类」与真正的默认分组同名。
- 已修复：key 改用分类 id（`sep:${categoryId}`）；分组前把未知归属归并进默认分类（与 `buildPluginTree` 同源）。新增「同名兄弟分类不撞 key」用例。

## 记录不修

- `PluginTree.tsx:372-379` 的 `role="group"` + 模式名标签无回归用例锁定：属测试补强，非行为缺陷，本轮未补（已由 rev1 的删除性推演说明结构正确）。
- `PluginList.tsx` 同时传 `baseClassName` / `rootClassName` 为同一字符串，根节点重复类名（无害，rev1 已记录）。
- `PluginTree.tsx:55-56` 与 `PluginsPanel.tsx:55-65` 两份手写选择器清单（Duplicated Code），可后续共用。
- `usePluginTreeDnd.ts` 自有 25% 阈值与共享 `rowZone` 的 20% 刻意分开；注释已写明差异，保留。
- `PluginsPanel.tsx` 的 `plugins.length === 0` 分支会让新建的空分类不可见（rev1 已记录，既有分支，未改）。

## 结论

- 需修复项：0（F1–F6 均已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
