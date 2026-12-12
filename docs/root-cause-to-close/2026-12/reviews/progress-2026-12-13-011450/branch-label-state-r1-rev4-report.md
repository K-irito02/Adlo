## 范围

- scope：branch-label-state（25 个文件）
- phase：r1，rev：4，base：`ccbb3f951`
- 证据来源：`.review-diffs/adlo_*-r1-rev4.diff`（本 scope 全部 25 个文件）+ 工作树源码（`crates/server/src/git_vis_branch_label_state.rs`、`handlers/workspace_git_vis.rs`、`handlers/workspace_sidebar.rs`、`crates/server/tests/git_vis_branch_label_state.rs`、`crates/types/src/types/git_visualization.rs`、`frontend/.../charts/BranchGraph.tsx`、`utils/branchLabelState.ts`、`preview-bridge/*`、`mock/*`）。
- 未启动 dev server / 浏览器 / headless Chrome，无占用端口、无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（rev3）主表为空，无待关闭项。

## rev4 复核记录

1. **快照与 rev3 逐字节一致（已实测，非仅凭说明）**：对本 scope 的 25 个文件逐个比对 `-r1-rev3.diff` 与 `-r1-rev4.diff` 的 SHA256，全部相同（无 `DIFF` 行输出）。因此本 scope 的 rev4 代码与 rev3 完全相同。
2. **新增提交与本 scope 无关**：`commits-r1-rev4.txt` 中位于 rev3 之前的 3 条（`b097ac0f8` / `faff79216` / `c99519c73`）均为 heavy-diff 前端范围；manifest 文件清单与 scope ownership 未变。
3. **工作树源码与快照一致（无生成后漂移）**：核对 `adlo/crates/server/src/git_vis_branch_label_state.rs:14-50` 与 `BranchGraph.tsx:1032-1083`，行号与内容同 diff 完全对应，快照可作证据。
4. **重点项抽查（承 rev3 结论，重新对当前源码核对）**：
   - 读取剪枝：`load`（`git_vis_branch_label_state.rs:33-39`）仅在 `prune_inactive` 返回 true 时写回；`prune_inactive:62-71` 在 `workspaces` 表为空时早退（构造期空表不清空状态）。用例 `branch_label_state_prunes_ghost_workspace_on_read:83-102` 用 `st.db.put_state` 绕过 POST 写入路径，同时断言响应与落盘两侧，删除性推演成立（删 `load` 的 if 段 → :100 变红；仅删 :36 写回 → :101 变红）。
   - 写入剪枝 / 删除即清：`save:42-45` 先剪后写；`remove_workspace:48-61` 在 `/sidebar/remove`（`workspace_sidebar.rs:241-249`）内即时清理，失败仅告警不中断删除主流程，符合「失败只中止目标操作」。
   - 双端桥接（四端齐备）：`shared/ipc/workspace.ts:657-660` 契约 → `httpBridge.ts:1209-1212`（Tauri/浏览器可达路径；`tauri-workspace.ts:10` 注释与 `Pick` 不重复实现一致）→ `preview-git.ts:284-289` + `preview-bridge/index.ts:138-145,155-161` 确实 spread 进 `workspace`（可达与回退两路径都有）→ `mock-workspace.ts:702-709`。无「接口声明了但某端缺失」。
   - 异步状态（§4.1）：水合前 `hydrated=false`，颜色分配 effect（`BranchGraph.tsx:1118`）与标签顺序合并 effect（:1285）及 `persistLabelState`（:1092）均以 `hydrated` + `workspaceKey` 双门禁拦住落盘；读取失败/异常时保持未水合，不会把空基线整表写回（`BranchGraph.tsx:1055-1068`）。水合后两个 effect 同时改写 `labelState` 的场景会自收敛（后一 effect 的写回触发重算，最终颜色与顺序一致，防抖窗口只落最后一次 `next`），非数据竞争回归。
   - 卸载落地：`BranchGraph.tsx:1074-1086` 在卸载时清防抖并立即写入 `pendingPersistRef`，避免最后一个拖拽窗口被 `clearTimeout` 丢弃；`pendingPersistRef` 只会在通过 `hydrated`/`workspaceKey` 校验的路径被设置，卸载 flush 不需要重复校验。
   - 输入/持久化安全：`sanitizeBranchLabelState` 丢弃非法 slot（`branchLabelState.ts:16-32`，上限取 `BRANCH_COLOR_SLOT_COUNT=12`，与 `assignBranchColorSlots` 一致）、非法 labelOrder 与畸形 bucket；dev 预览服务 `gitVisBranchLabelState.ts:33-42` 用 tmp+rename 原子落盘，GET 对缺失/损坏文件返回空状态，与后端 corrupt-JSON 行为一致（行为一致、策略可异）。
   - 注释/文案（§5.1/§5.8）：本 scope 新增注释均无绝对断言越界；`tauri-workspace.ts:10` 与 `preview-workspace.ts:41-42` 的指向性注释与最终 spread 位置相符；无 i18n 展示文案新增，无蓝色提示色使用。
   - 死代码：`BRANCH_COLOR_STORAGE_KEY` / `loadBranchColorSlots` / `prevMergeKeyRef` / `buildTagOrder` / `readJson`/`writeJson` 均已从 `BranchGraph.tsx` 移除（grep 零命中），无残留旧 localStorage 路径。
5. **回归面**：rev4 本 scope 无任何行级变化，故不存在「本次修复引入的回归 / 契约错误」；rev3 已核对的测试有效性结论继续成立（本轮未新增/改动用例）。

## 新增发现

- 无。

## 记录不修

- `remove_workspace` 返回 `Result<bool, AppError>`，唯一调用点（`workspace_sidebar.rs:243`）只取 `Err`，`Ok` 布尔无消费方；可简化为 `Result<(), AppError>`。纯签名收敛、不改行为，沿用 rev2/rev3 记录。
- 预览服务（dev）不按 `workspaces` 表剪枝、写入为整表替换；`BranchGraph` 的 Get/Set 建立在「单写者 + 启动水合一次」假设上。沿用 rev2 记录，本轮无相关改动。
- 测试夹具中 ghost bucket 的构造片段在两处重复（`tests/git_vis_branch_label_state.rs:40-44` 与 :88-92），5 行、语义不同，提取收益低。
- 文档类同步（`workspace-scoped-state.md`、ADR 0014、progress、plan/spec 措辞）留 P5，不进主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
