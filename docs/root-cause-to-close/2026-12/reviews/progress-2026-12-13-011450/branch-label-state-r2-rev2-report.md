## 范围

- scope：branch-label-state（25 个文件）
- phase：r2，rev：2，base：`ccbb3f951`
- 证据来源：`.review-diffs/adlo_*-r2-rev2.diff`（本 scope 全部 25 个文件）+ 工作树源码（`crates/server/src/git_vis_branch_label_state.rs`、`crates/server/src/handlers/workspace_sidebar.rs`、`frontend/.../charts/BranchGraph.tsx`、`frontend/.../charts/BranchGraph.test.tsx`、`frontend/.../utils/branchLabelState.ts`、四端桥接 `tauri-bridge/index.ts` / `httpBridge.ts` / `preview-bridge/preview-git.ts` / `mock/mock-workspace.ts`）。
- **本轮改动面积**：25 个 scope 文件中只有 2 个相对 r2-rev1 有变化，其余 23 个与 r2-rev1 字节数一致且内容与 rev1 已核范围相同：
  - `adlo/crates/server/src/git_vis_branch_label_state.rs` 3192 B（rev1 3219 B）
  - `adlo/frontend/src/app/features/git-visualization/charts/BranchGraph.tsx` 11180 B（rev1 11050 B）
  两份 diff 逐 hunk 与 rev1 对照，差异仅落在下述两处修复（Rust `remove_workspace` 签名；BranchGraph 缺 `Get` 分支），无夹带改动。
- 未运行测试套件、未启动 dev server / 浏览器 / headless Chrome；无占用端口、无后台进程。
- 未使用 `git diff/log/show`；结论全部基于快照 diff 与工作树源码交叉核对。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 [low] `remove_workspace` 的 `Ok(bool)` 无消费方 → 已关闭。**
  `git_vis_branch_label_state.rs:54-59` 现为 `pub(crate) fn remove_workspace(db: &Database, workspace_id: &str) -> Result<(), AppError>`，实现为「有 bucket 才写回」：`if state.workspaces.remove(workspace_id).is_some() { write_state(db, &state)?; } Ok(())`——行为与 rev1 等价（命中才写盘，未命中早退不写），`bool` 语义全部消失。唯一调用点 `handlers/workspace_sidebar.rs:241` 是 `if let Err(error) = crate::git_vis_branch_label_state::remove_workspace(...)`，与新签名相容（丢弃 `Ok`，只处理 `Err`）。全仓 `remove_workspace` 仅 3 处命中：模块文档 `:4`、定义 `:48`、调用 `:241`，无残留消费方；`branch_label_state` 集成测试经 `/sidebar/remove` 公共入口直查库断言（`tests/git_vis_branch_label_state.rs:63-80`），不依赖返回值。
- **F2 [low] `BranchGraph.tsx` 桥接缺 `Get` 时仍 `setHydrated(true)` → 已关闭。**
  `BranchGraph.tsx:1048-1055` 现为：

  ```
  let cancelled = false;
  const bridge = window.digitalLife?.workspace;
  if (!bridge?.gitVisBranchLabelStateGet) {
    // 没有读取通道就不水合，避免把空基线当整表写回；
    // 当前四端桥接成对提供 Get/Set，此分支仅作防御。
    return;
  }
  ```

  即缺 `Get` 与读取失败同一处理——保持未水合，早退不再调用 `setHydrated(true)`。`persistLabelState`（`:1090-1107`）仍以 `hydrated` 为唯一门：该分支下 `hydrated === false`，`writeLabelState` 不会被触发，故「只含当前工作区的 map 当整表 POST」这条覆盖路径已关闭。
  - 注释事实核对（简报 §5.8 绝对断言）：「四端桥接成对提供 Get/Set」可证——`httpBridge.ts:1209/1211`、`preview-bridge/preview-git.ts:284/289`、`mock/mock-workspace.ts:702/709`、桌面端 `tauri-bridge/index.ts:86-92` 的 `workspace` 由 `...http.workspace` 继承这两个方法；「四端」口径与 `adlo/public/project-design-standard.md:165`（tauri / preview / http / mock）一致。
  - 无色标签回归核对：配色不依赖水合，`BranchGraph.tsx:1109-1115` 的 `workspaceLabelState` + `buildRefLabelColorMap(allBranchNames, {})` 仍给同集合确定性配色，该分支下标签照常着色。

## 新增发现

- 无。本轮修复未引入回归，逐项核对：
  - **异步状态（简报 §4.1）**：`result.ok` 在 `await` 之后判定，未用 await 前快照写回；失败/无读取能力两条路径都落到「未水合」，不会把不可信内容写成可信基线。
  - **容器生命周期（§4.2）**：本轮未新增/修改 `Map`/`buffer`/timer 的生命周期代码；`persistTimerRef`/`pendingPersistRef` 的卸载 flush 未变。
  - **契约/分层**：Rust 侧签名收紧属 crate 内部 `pub(crate)`，无跨 crate 导出、无 IPC 形状变化；前端四端桥接与 `shared/ipc/workspace.ts` 未变。
  - **注释漂移**：两处新增/修改注释与实现逐句相符（见上方关闭情况）。

## 记录不修

- **F2 修复无回归用例兜底**：`BranchGraph.test.tsx:40` 的 `setWorkspaceBridge` 共 5 处调用（`:488`/`:564`/`:592`/`:626`/`:638`）均为「只有 Get」或「Get+Set」，无「只有 Set」形态；把 `:1051-1055` 改回 `setHydrated(true)` 不会变红。该分支按设计不可达（四端成对），补测等于测不可达路径，且非本轮引入的回归，维持不加测；若后续出现单端桥接，需同时补「无 Get 时不落盘」用例。
- **read-modify-write 未包事务**：`git_vis_branch_label_state.rs:20-31`、`:48-51` 的 `read_state` → mutate → `write_state` 仍未进 `Database::transaction`。单进程、GET 仅挂载期、下一次剪枝收敛，维持记录。
- **预览服务不剪枝 + 整表替换**：`dev/previewWorkspaceService/index.ts` 无 `workspaces` 参照集可剪；`save` 与 dev POST 都是整表覆盖。demo 缓存、单写者，维持记录。
- **未用 `Object.hasOwn`**：`branchLabelState.ts:74`、`BranchGraph.tsx:1201-1204`、`:1214-1216` 仍按运行时 workspaceId 直接索引普通对象；id 由后端生成为 `workspace_<8hex>`，`__proto__` / `constructor` 不可达，维持记录。
- **整表替换语义**：`save` 写回整个 `GitVisBranchLabelState`，旧客户端省略其它 bucket 会覆盖；当前唯一写者为 BranchGraph 且始终带整表快照，维持记录。
- **`tests-ack-r2-rev2.md` 行号锚点偏移**：其中 `BranchGraph.tsx:1058` 指 `if (cancelled || !result.ok)`，现行代码为 `:1059`（快照生成时刻的行号）。属 gitignored 审查产物、不影响代码与断言，不修。
- **文档留 P5**：`.agents/rules/workspace-scoped-state.md`、ADR 0014、progress/plan/spec 的措辞与同步不在 R1/R2 范围。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
