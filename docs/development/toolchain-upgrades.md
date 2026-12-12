# 升级 pnpm / 包管理器版本

> 触发：改 `packageManager` pin（pnpm / Corepack）、升 pnpm 大版本，或排查「升级后 CI / 工作树工具报错」。
> 这是按需清单；步骤不要复制进 `AGENTS.md`（上下文预算已接近上限）。

## 1. 定版本与校验和

1. 查目标版本：`npm view pnpm@<tag> version dist.integrity`。注意 npm 的 `latest` 曾指向 11 线，升 12 用 `latest-12` 这类明确的 tag。
2. `dist.integrity` 是 base64，Corepack pin 用 hex，格式为 `pnpm@<版本>+sha512.<hex>`：

   ```powershell
   $b64 = (npm view pnpm@12.29.0 dist.integrity) -replace '^sha512-',''
   [Convert]::ToHexString([Convert]::FromBase64String($b64)).ToLowerInvariant()
   ```

3. 自检换算：对**当前** pin 的版本跑同样换算，结果应与现有 pin 的 hex 一致（忽略大小写）。

**完成条件**：拿到目标版本与 hex 校验和，且换算方法已用旧 pin 验证过。不要手搓 hash。

## 2. 同步两处 pin

- 仓库根 `package.json`：CI 的 `pnpm/action-setup@v4` 从这里读版本，**不要**在 action 上传 `version`（会触发 multiple versions 校验失败）。
- `adlo/package.json`：`adlo/` 工作区的版本源。

两处必须同版本同 hash。可用 `corepack use pnpm@<版本>` 自动生成带 hash 的 pin，或按第 1 步算好后用 `edit` 改。

**完成条件**：仓库根与 `adlo/` 下 `pnpm --version` 都输出目标版本。Corepack 首次下载可能超过 2 分钟，长命令直接后台跑，不要重复启动第二个。

## 3. 刷新锁文件

1. 先在仓库根和 `adlo/` 各跑 `pnpm install --frozen-lockfile`。
2. 若报 `Cannot update packageManagerDependencies with "frozen-lockfile" because the lockfile is not up to date`，在对应目录跑 `pnpm install --lockfile-only --no-frozen-lockfile`，再重跑冻结安装。

pnpm 12 会在锁文件顶部加一段独立的 `packageManagerDependencies` YAML 文档（含各平台 `@pnpm/exe` 可选包），原有依赖段保留。这段是 `--frozen-lockfile` 在 CI 继续工作的必要条件，不要手动删。

任何按行解析 `pnpm-lock.yaml` 的脚本必须取**最后一个** `snapshots:` 块：前置的 `packageManagerDependencies` 文档也有 `snapshots:`（pnpm 自身平台包），取第一个会把项目 npm 依赖截断（2026-12-13 实测 notices 生成物丢失 `react` / `css-value` / `@visx/vendor`）。`third-party-notices-lib.mjs` 的 `parsePnpmLock` 已按此实现并有双文档回归用例。

**完成条件**：两处冻结安装均通过，且 `git diff --stat` 里锁文件只多出这段前置文档。

## 4. 第三方声明

锁文件变化会让生成物过期。跑 `pnpm --dir adlo run notices:generate`（缺元数据时它会联网补全）；只有确认元数据已在本地缓存时才加 `--offline`，不要用 `--allow-partial` 掩盖缺失。随后 `pnpm --dir adlo run notices:check`。

pre-commit 与 CI 的 `repo` job 都会跑离线 `notices:check`；CI job 在其前面加了 `cargo fetch --locked` 以补齐全平台 crate 源码。

**完成条件**：`notices:check` 通过，生成的 `thirdPartyNotice*.generated.ts` 与 npm 元数据缓存一并入库。

## 5. 文档与规则镜像

1. 搜当前版本痕迹：`grep '11\.5\.2|pnpm ?11|pnpm@11'`（换成实际旧版本号）。
2. 更新**当前有效**的要求文档：`README.md`、`README.en.md`、`.agents/rules/project-overview.md`。
3. 跑 `pnpm --dir adlo run agents:mirror` 同步 `.opencode/rules` 与 `.trae/rules`。
4. 历史计划（`docs/plans/`）与历史环境记录（`docs/knowledge-base/toolchain/*-eval-*.md`）保持原样，它们是当时的事实记录。

**完成条件**：再搜旧版本号只剩历史文档；`check:skills` / 镜像一致性检查通过。

## 6. worktree deps 兼容

pnpm 12 的 `packageManagerDependencies` 文档只写在 `pnpm-lock.yaml`，不会镜像到 `node_modules/.pnpm/lock.yaml`。`adlo/scripts/worktree-registry.mjs` 的 `depsState` 因此改为“锁文件以 `---` 开头时按行边界比较尾部”（pnpm 11 仍逐字节比较），并配了回归测试。未来包管理器若再改锁文件布局，先更新这个比较逻辑与测试，再看 `pnpm --dir adlo run worktree:env` 的结果。

改 `scripts/**` 前按 `parallel-branch-development` 技能 §4.1 在会话注册表登记 `contractFiles`。

**完成条件**：`worktree:env` 的 `deps` 为 `ok`，相关单测全绿。

## 7. 验证与提交

`pnpm --dir adlo run check:repo` 必须通过。全量 `check:all` 需先获用户批准。提交走常规 pre-commit 门禁，不用 `--no-verify`。

**完成条件**：`check:repo` 退出码 0，提交后工作树干净。

## 查版本变更（调研入口）

- 可用：`pnpm.io/blog/releases/<版本>`（如 `12.0`、`12.29.0`）、`pnpm.io/blog/whats-different-in-pnpm-12`。
- 不要用升级提示里的 `pnpm.io/v/<版本>` 做调研：它会跳到 GitHub release tag 页，`webfetch` 报 transport error（2026-12-12 实测）。
- 12.0 的关键事实：Rust 重写，但命令、参数、配置与锁文件格式沿用 11；升级不是迁移。
