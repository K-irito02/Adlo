## 范围

- scope：frontend-search
- phase：r2
- rev：2

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`globToRegExpSource` 注释引用不存在 `crossSlash`）：已关闭。`adlo/frontend/src/shared/ipc/searchIgnore.ts:63` 现为「glob（`*`/`?`/`**`/`[...]`）转正则；`*` 不跨 `/`，`**` 跨分隔符。」，与实现 `:69-82`（`*` → `[^/]*`、`**` → `.*` / `**/` → `(.*/)?`）一致，已无 `crossSlash` 表述。
- F2（low，`fileNameHits` 注释称 `activeWorkspaceId` 且未提内置保护）：已关闭。`adlo/frontend/src/app/regions/right-panel/FileNavigatorShell.tsx:351-356` 已改写为「优先限定在检索目标工作区（`effectiveSearchWorkspaceId`：跟随模式为 `activeWorkspaceId`，固定模式为 pinned；均缺失时回退全部可见工作区）。内置保护（.git / Adl 日志）先于手动忽略名单与 `.gitignore` 生效；目录隐含后代」。与 `:219-222`（`effectiveSearchWorkspaceId` 解析）、`:624-646`（进入检索模式按 follow/pinned 设置目标）、`:367-379`（builtin → 手动名单 → `.gitignore` 开关/matcher，忽略目录剪枝即隐含后代）一致。

## 新增发现

- 无。rev2 仅改动上述两处注释，未引入新行为或注释漂移；测试文件与其余源码与 rev1 已审快照相同，未发现回归。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
