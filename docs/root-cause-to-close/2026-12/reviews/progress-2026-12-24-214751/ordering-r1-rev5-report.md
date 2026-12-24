## 范围

- scope：ordering
- phase：r1
- rev：5
- 审阅文件（manifest-r1-rev5 `Scope ownership` → ordering 共 17 个文件，完整 rev5 diff）：本轮相对 rev4 仅 `adlo/frontend/src/app/features/plugins/__tests__/pluginDropResolver.test.ts` 有改动（manifest `Scope changes`：`right-panel-mode`、`workspace-tree-dnd` 与 rev2 逐字节相同，沿用 rev2 零问题报告；ordering 其余 16 个文件与 rev4 相同，沿用 `ordering-r1-rev4-report.md` 零问题结论）。rev5 diff 仅 3 个 hunk：`:241` index 0→1、`:312-313` 注释更新与 `:330` index 1→2、`:373` index 1→2；实现文件 `pluginDropResolver.ts` 未改。
- 只读上下文：`pluginDropResolver.ts` 全文、`pluginCategoryOrder.ts` 全文、`customOrder.ts` 全文、`pluginCategoryOrder.test.ts`、`nestedAnchor.test.tsx`、`topLevelReorder.test.tsx`、`siblingMatrix.test.ts`、`docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md`（需求真源）、`ordering-r1-rev4-report.md`、`tests-ack-r1-rev5.md`。
- 只读审查：未运行 git diff/log/show，未修改源码/配置，未启动后台进程/端口。唯一运行的单测试文件：`pnpm --dir adlo/frontend run test:one -- src/app/features/plugins/__tests__/pluginDropResolver.test.ts`（1 file / 23 tests 全过）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上轮（rev4）主表无 finding，结论为零问题；rev4 已关闭项 F1（`pluginTreeModel.ts:182` 旧语义注释）对应文件在 rev5 未变，保持关闭，无回归。

## 新增发现

- 无。三处期望更新的逐条复核：
  - `:238-242`（`reorders a plugin before another plugin row in the same category`）：`baseState()` 下 `defaultSiblingKeys(tools)` = `[category:sub, plugin:a, plugin:b]`，`storedKeys=[plugin:a, plugin:b]` 经 `mergeCustomOrder` 将未列入的 `category:sub`（kind 0）按类型边界插到最前，得混合序列 `[sub, a, b]`；`resolveNestedInsert` 锚点 `plugin:a` 下标 1、`after=false` → `baseIndex=1`，`indexAfterRemoving` 中 `movingIndex(2) < 1` 为假 → `index=1`，与断言一致，且 `applyPluginCategoryMove` 在该下标重插得 `[sub, b, a]`（b 在 a 前）。
  - `:311-332`（`corrects the insertion index...`）：夹具 `order.tools=[a,b,c]`、未列入 `sub` → `siblingKeysFor` 得 `[sub, a, b, c]`，与新增注释一致；锚点 `b` 下标 2、`after=true` → `baseIndex=3`，`movingIndex(a)=1 < 3` → 修正为 2；注释「不做修正会落到 3」成立（下标 3 会重插为 `[sub, b, c, a]`）。删除 `indexAfterRemoving` 修正该用例会变红。
  - `:360-376`（`resolves dropping a plugin back on its own row edge...`）：混合序列 `[sub, a, b]`，`b` 当前下标 2；`before` 得 `baseIndex=2`（`2<2` 假 → 2），`after` 得 `baseIndex=3`（`2<3` → 2），两区均返回 2，与「回到当前位置」及断言一致；若 `siblingKeysFor` 退回旧 `[a, b]` 或移除 `after` 修正，该用例会变红，未掩盖 bug。
  - 漏更新排查：该测试文件其余 `index` 断言（`:265` 0、`:270` 1、`:307` 0、`:356` 0、`:409` 1、`:456` 2）所依赖夹具的 `tools` 无子目录或非混合同级序列，逐条复算均与实现一致；仓内其他引用 `resolvePluginDrop` / `siblingKeysFor` 的既有测试（`nestedAnchor.test.tsx` 7 例、`topLevelReorder.test.tsx`、`siblingMatrix.test.ts`、`pluginCategoryOrder.test.ts`）逐例复算均不受新语义影响。三处改动仅更新期望值与注释，不触碰实现/导出/类型，无新回归。
  - 注释 `:312-313` 与实现一致（非绝对化空承诺），未引入需要 `claims-ack` 的新绝对断言。

## 记录不修

- 文档漂移（留 P5）：进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-24-214751.md` 不在 R1/R2 审查范围。
- 沿用 rev4「记录不修」的可选项（`pluginTreeModel.ts:182` 措辞、`pluginCategoryOrder.test.ts:221` 注释等）本轮未触及，保持记录不修。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0。
