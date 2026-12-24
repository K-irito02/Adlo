## 范围

- scope：ordering
- phase：r2
- rev：2
- 本轮 rev2 仅在 rev1 基础上改动 1 个归属文件：`adlo/frontend/src/app/stores/slices/__tests__/pluginCategoryOrder.test.ts`（其余 16 个 ordering 文件 rev2 diff 与 rev1 逐字节相同，已用 `Get-FileHash` 核对）；仍对完整 rev2 ordering diff 的相关上下文做了清理复核（死代码、冗余守卫、失效注释/日志、接线可达性）。
- 审阅文件：manifest-r2-rev2 `Scope ownership` → ordering 共 17 个文件（完整 `*-r2-rev2.diff`）。
- 需求真源（只读）：`docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md`（事项 1/3/5 与决策：后端默认序为唯一真源、新建项按默认顺序插入同类区域而非追加末尾）。
- 只读上下文：`pluginCategoryOrder.ts`、`customOrder.ts`、`pluginCategorySlice.ts`、`pluginTreeModel.ts`、`pluginDropResolver.ts`、`childOrder.ts`、`browserBookmarkOrder.ts`、`workspaceTreeOrder.ts`、`workspaceTreeRename.ts`、`mock-shared-workspace.ts`、`dev/previewWorkspaceService/files.ts`。
- 仅静态只读审查：未运行 git diff/log/show，未改源码/配置，未启动后台进程/端口，未运行测试套件（F1 修复仅为注释，未改任何代码/断言；用例有效性以删除性推演核对）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`pluginCategoryOrder.test.ts:221` 测试注释与断言/实现不符）→ **已关闭**。
  - 当前注释（`:221-222`）：「存过顺序但后来新增了成员：本夹具未拖拽混合顺序，新子目录按默认序落回子目录区域（仍在插件前），新插件 b 按登记表序排在已列 c 之前（均不再追加到末尾）。」
  - 逐句核对夹具与实现：夹具 `pluginCategoryOrder.tools = [plugin:c]`、`categories` 含 `sub(parent='tools')`、`pluginIds = ['a','b','c']`、`pluginCategoryByPlugin.b/c = 'tools'`；`defaultSiblingKeys` 得 fallback `[category:sub, plugin:b, plugin:c]`；`mergeCustomOrder`（`customOrder.ts:31-97`）先保留 `[plugin:c]`，插入未列 `sub`（kind 0、rank 0）到插件前得 `[sub, c]`，再插入未列 `b`（kind 1、rank 1）：同类锚点 `c`（rank 2）不早于 `b`，落点 `sameKindIndices[0] = 1`（`lastLowerKindIndex=0` 取 max 仍为 1），得 `[category:sub, plugin:b, plugin:c]`，与断言 `:226-230` 完全一致。
  - 「未拖拽混合顺序」：夹具顺序表仅含单个插件 `c`，非混合顺序，属实；「新子目录 … 子目录区域（仍在插件前）」：`sub` 位于插件 `b/c` 前，属实；「新插件 b 按登记表序排在已列 c 之前」：插件默认序来自 `state.pluginIds`（生产由 `state.plugins.map(p => p.id)` 登记表镜像生成），fallback 中 `b` 先于 `c`，属实；「均不再追加到末尾」：旧实现输出 `[c, sub, b]`（两者均追加末尾），新输出中两者均不在末尾，属实。
  - 删除性推演：将 `pluginCategoryOrder.ts` 回退为旧「已列 + 未列追加末尾」实现，输出 `[c, sub, b]`，断言 `:226-230` 变红；修复未改断言与实现，用例回归保护未削弱。测试标题 `:220`「inserts newly discovered siblings by default order instead of appending after plugins」与断言一致。
  - 修复仅改动注释两行（rev1→rev2 diff 仅此文件变更），未引入新漂移/回归。

## 新增发现

- 无。R2 清理复核：ordering 相关文件无新增死代码/冗余守卫/失效注释/接线断点；`browserBookmarkOrder.ts` / `pluginCategoryOrder.ts` 的 `BookmarkChildRef` / `BookmarkMoveResult` / `PluginCategoryMoveResult` 改为模块内类型后无残留导入（grep 仅本文件命中）；`mergeCustomOrder` 三个生产调用方（`childOrder.ts`、`browserBookmarkOrder.ts`、`pluginCategoryOrder.ts`）均可达；`pluginCategoryOrder.ts:161`、`pluginTreeModel.ts:88,182`、`pluginCategorySlice.ts:27` 注释与最终行为一致；ordering 范围内无遗留 `localeCompare` 默认排序（`dev/previewWorkspaceService/git.ts` 等处为 git 列表排序，非树默认序）。

## 记录不修

- 纯风格/可选：rev1 记录的 `childOrder.ts` 空 names 提前返回与 `customOrder.ts` 首守卫重复、`result.length === 0` 分支等价、`compareTreeNameOrder` 导出用于单测等可选项，均无行为缺陷，维持 rev1 口径。
- 文档漂移（留 P5）：`docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md` 不在 R1/R2 审查范围，由主代理在 P5 统一同步。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0。
