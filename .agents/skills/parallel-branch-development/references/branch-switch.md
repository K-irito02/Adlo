# 特批：变更工作树绑定的分支（默认禁止）

> 由 `SKILL.md` §3.3 / §3.4 按需加载。没有用户明确批准不得执行。文中 §x 均指 `SKILL.md` 的章节。

获批后仍须过四道门槛，缺一不可：

| 门槛              | 验证                                     | 通过                       |
| ----------------- | ---------------------------------------- | -------------------------- |
| G1 工作树无人占用 | 查 `.sessions` 同目录且 `status: active` | 无                         |
| G2 无运行实例     | 见下方命令                               | 输出中无本工作树 exe       |
| G3 工作区干净     | `git -C "$WT" status --porcelain`        | 空                         |
| G4 旧分支已收口   | `git -C "$WT" branch --merged main`      | 旧分支在列，或用户明确放弃 |

```powershell
Get-Process adlo -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Path
```

任一不通过 → 改走 §3.1 新建，禁止自行 stash / clean / 强切。

获批后的操作：

```powershell
$WT = "$WT_ROOT/<name>"
$OLD = $(git -C "$WT" branch --show-current)          # 1 记录旧分支
git -C "$WT" status --porcelain                       # 2 确认干净（G3）
git -C "$WT" fetch origin --prune                     # 3 取远端（仅为同步，不用于起分支）
git -C "$WT" switch -c <new-branch> main              # 4 从本地 main 原地建新分支（用户指定了其他基准则用指定基准）
git -C "$WT" branch --show-current                    # 5 校验分支名
git -C "$WT" diff --stat "$OLD..<new-branch>" -- `  # 6 依赖是否变化
  adlo/Cargo.lock adlo/pnpm-lock.yaml `
  adlo/Cargo.toml adlo/.cargo/config.toml
# 7 更新注册表：branch=<new>，history 追加 $OLD，status=active
```

失败回滚：`git -C "$WT" switch "$OLD"`（新分支 ref 保留，未提交改动不会自动带走）。

若 App 正打开该工作树：优先用 App 内“新建分支/切换分支”（底层即 `create_git_branch`，脏则先 stash），或在 CLI 切换后于 App 内刷新工作区；否则 App 的文件树与快照已过期。

## 切换后必检

适用于 §3.3 特批换分支之后（“第 6 步”指上文的步骤 6）；§3.1 新建树没有第 6 步，依赖以 `pnpm install` 结果为准。

| 风险                      | 检查                                           | 处置                                                                    |
| ------------------------- | ---------------------------------------------- | ----------------------------------------------------------------------- |
| 依赖变了没重装            | 第 6 步含 `pnpm-lock.yaml`                     | `pnpm install`                                                          |
| 依赖变化引发大面积重编    | 第 6 步含 `Cargo.lock` / `Cargo.toml`          | 正常现象，重跑 `pnpm run cargo:check`                                   |
| **跑了 stale 可执行文件** | 是否直接运行 `target/debug/*.exe`              | 禁止；先 `pnpm run cargo:build` 或 `pnpm run dev:tauri`                 |
| 旧分支未跟踪残留          | `git -C "$WT" clean -nd`（干跑，不含 ignored） | 列给用户，由用户决定                                                    |
| 旧分支 stash 债           | `git -C "$WT" stash list`                      | 记入注册表 `notes`                                                      |
| CodeGraph 索引仍是旧分支  | `adlo/.codegraph` 存在且刚切过分支             | 删掉该目录后重跑 `pnpm --dir adlo run setup:worktree`（索引不自动跟随） |
