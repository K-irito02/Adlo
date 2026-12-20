## 范围

- scope：frontend-search
- phase：r1
- rev：2
- owner 文件（5）：
  - adlo/frontend/src/app/regions/right-panel/FileNavigatorShell.tsx
  - adlo/frontend/src/app/regions/right-panel/searchSettings.test.ts
  - adlo/frontend/src/app/stores/slices/__tests__/searchPersistence.test.ts
  - adlo/frontend/src/shared/ipc/__tests__/searchIgnore.test.ts
  - adlo/frontend/src/shared/ipc/searchIgnore.ts
- 核对方式：读 r1 rev2 最终完整 diff 快照与源码；以 rust-workspace（`gitignore.rs` / `tree.rs`）与 preview-workspace（`dev/previewWorkspaceService/search.ts`）及 kernel `WorkspaceTreeNode`、`searchSlice.ts`、`registry.ts` 作上下文对照（不产出其 finding）。未实跑任何测试；测试有效性用删除性推演判定。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（rev1 low：`searchSettings.test.ts` 新用例只断言标识符，删调用仍绿）— 已关闭。rev2 新增 `filename-search gitignore chain matches Rust/preview order and builtin exclusion`（searchSettings.test.ts:112-119）现断言实际调用形态 `collectGitignorePathsFromTree(roots).slice(0, 64)` 与 `createGitignoreMatcher(sortGitignoreRuleSets(sets))`，并用 `indexOf` 锁定 `if (isBuiltinSearchIgnoredPath(path)) {` 存在且早于 `if (isSearchPathExcluded(path,`。删除性推演：删掉 FileNavigatorShell.tsx:303 的收集调用、:325 的 `sortGitignoreRuleSets(sets)` 包裹或 :367 的 builtin guard 分支任一，对应断言均变红（这三处字符串仅在调用点出现，import 行只含裸标识符，无法再满足 `toContain`）；若把 builtin guard 移到 manual guard 之后，`manualGuard > builtinGuard` 变红。用例标题承诺的「order / builtin exclusion」都有会失败的断言支撑（tests-ack 第 9 行表述与代码一致）。
- F2（rev1 low：注释写「按目录深度排序」，实现按 `baseDir` 字符串长度）— 已关闭。`searchIgnore.ts:298-301` 与 `FileNavigatorShell.tsx:301-302` 注释均已改为「按 `baseDir` 相对路径长度从短到长排序（祖先路径必为后代严格前缀，故更短），根在前、深层覆盖浅层，与 Rust/preview 排序键一致」；对照 rust `gitignore.rs:343-344`（`sort_by_key(base_dir.len())`）与 preview `search.ts:71-72`（`baseDir.length`）一致。字面「深度」已消除，语义说明（祖先前缀必更短、沿同一路径链长度序等价于深度序）由实现可证。

## 新增发现

- 无。

## 记录不修

- FileNavigatorShell.tsx:303：`collectGitignorePathsFromTree(roots)` 先字典序收集全量再 `.slice(0, 64)`，而 Rust/preview 在 DFS 遍历中满 64 即停；仅当工作区存在 >64 个 `.gitignore` 时保留集合可能不同（最终规则覆盖顺序仍按祖先链长度一致）。属病态输入下的细节差异，沿用 rev1 记录。
- FileNavigatorShell.tsx:308-324：文件名范围经 `readFileForWorkspace` 读取 `.gitignore` 后交给共享 matcher，未复刻 Rust/preview 的单文件 >64KB 跳过与单行 >1024 字节跳过；既有行为，非本轮需求点（searchIgnore.ts:11-12 文件头已把端特有差异指向 Rust 文件头）。
- searchIgnore.ts:303：局部比较变量仍命名 `depth`（实际取 `baseDir` 路径长度），属纯命名风格问题；注释已如实说明长度语义，Rust/preview 侧同义，建议后续顺手改 `pathLength`，不阻塞收口。
- searchIgnore.ts:278-296：`collectGitignorePathsFromTree` 对树中符号链接目录（`kind: 'directory'`）会向下遍历收集；Rust/preview 以 `DirEntry` 不跟随链接，不收集链接别名下的 `.gitignore`。属极端混合场景（Rust 检索本身也跳过链接），且 rev1 旧内联实现已如此，非 rev2 回归。
- searchSettings.test.ts:105-110：旧用例 `applies gitignore to file-name scope too` 仍只做标识符包含断言，其对 `readFileForWorkspace` / `gitignoreMatchers` 的接线断言较宽；新用例已锁定关键调用与顺序，该旧用例仅覆盖面偏宽，不单列需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
