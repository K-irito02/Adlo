---
description: Agent interaction workflow, code modification rules, terminal command execution, and decision-making protocol
alwaysApply: true
---

# 代理交互与执行规则

## 决策前置

在修改代码前，先评估任务是否合理可行。若存在不合理、无法实现或基于错误理解的情况，先指出并说明，而非直接执行。

## 结束验收流程

代码变更完成后，**必须自动触发结束验收流程**。流程与命令清单以 [quality-gates.md](./quality-gates.md) 为唯一真源（默认只跑受影响范围；全量需用户批准），分层与修复约束见 [mandatory-testing.md](./mandatory-testing.md)。

- 命令基准：在 `adlo/` 执行时直接写 `pnpm run <script>` / `cargo ...`；在仓库根写 `pnpm --dir adlo run <script>`，或用根包装 `pnpm run adlo -- <script>`。
- 全量/发布门禁（`check:all`、`cargo test --workspace`、`cargo clippy --workspace`）执行前必须通知用户并获批准。
- 脚本格式化/检查以 `adlo/scripts/` 与 `adlo/package.json` 为准；不要引用已删除的 `adlo/frontend/scripts` 或 `check:changed`。
- **提交遇 `.git/index.lock`**：pre-commit 会在 hook 内 `git add` 规范化后的文件，Windows 上偶发锁释放滞后。不要删锁文件；等待 3–5 秒重试同一提交，连续 3 次仍失败再报告用户。
- 不要 `--no-verify`；hook 无步骤名地 exit 1 时先跑 `git hook run pre-commit` 验证 hook 本身再重试。

## 询问卡片机制

遇到以下情况时，主动弹出询问卡片：

| 触发条件 | 示例 |
|----------|------|
| 需求模糊 | 优化性能 → 具体优化哪个模块，目标是什么 |
| 多方案并存 | 合并方式：squash / rebase / merge |
| 潜在风险 | 修改共享模块影响多个功能 |
| 理解不确定 | 需求中的术语所指不明确 |
| 测试材料不足 | 无法从现有类型定义推断出合理测试数据 |

询问需列出选项与利弊，明确需要用户决策或补充的信息。

## 终端命令规则

1. **超时基线**：`cargo test --workspace` / `cargo clippy --workspace` 冷跑预留 ≥600s；`check:repo` 秒级到分钟级；`e2e:rune` 首次构建预留数分钟。长命令一律显式设 timeout，长驻 dev 用后台模式。
2. **安装源回退**：`pnpm install` 遇网络错误（`error 23` / `ECONNRESET`）时加 `--registry=https://registry.npmmirror.com` 重试。
3. **退出码判断**：长命令 / 测试不要用 `Select-Object` 等管道判断结果（管道会吞掉原命令退出码）；重定向到文件后读 tail，并用 `$LASTEXITCODE` 判定成败。
4. **文件操作走专用工具**：列目录用 `glob`、读文件用 `read`、文本检索用 `grep`、写文件用 `write`/`edit`；`Get-Content`、`Select-String`、`Get-ChildItem -Recurse` 会被 shell 规则拒绝并中断命令。
5. **编辑锚点**：`edit` 用短唯一锚点；大块 Rust/Rune/转义文本分步小改，勿整块复制；`edit` 报 `oldString` 不存在时先 `read` 当前片段再重试，不要凭记忆猜。

## 代码修改规则

### 核心原则

所有修改不得破坏现有功能以及 UI/UX。

### i18n 全覆盖

所有 UI 展示文本必须走 i18n 词表（`adlo/rune-app/i18n/catalog.json` 中英成对），禁止硬编码中英文：
- 按钮标签、Tooltip、aria/role 标签、占位符、空状态、加载状态、错误提示
- 过滤器标签、卡片内容、相对时间、日期格式
- 静态模板用 `text` / `raw_text` 或命名 key；动态用户数据（路径、文件名、标题、补丁、剪贴板、编辑器行等）用 `dynamic_text`，不参与翻译
- 新增/修改词表后运行 `node scripts/gen-rune-i18n.mjs` 生成 `i18n_catalog.rs`；`check-rune-i18n` 与 `gen-rune-i18n --check` 会拦截漂移

### 空状态文本格式

- **禁止句号结尾**：所有空状态文字提示结尾不得有句号 "。" 或英文句点 "."
- **居中显示**：空状态文字必须在各自显示区域内水平居中
- 复用现有共享组件/样式模式，不在单个面板另造一套

### 影响评估

变更前：
1. 识别涉及模块与依赖
2. 设计完整测试用例，覆盖相关功能路径
3. 评估对双端一致性（Rune 桌面 / Web 模式）的影响

### 风险把控

确保变更是经充分论证的正向改进，满足以下至少一项：
- 提升性能
- 增强安全性
- 改善可维护性
- 优化用户体验

满足条件后方可实施。

## 问题排查规范

### 根因优先

排查问题时，**先定位根本原因**，不要急于添加预防措施/防御性代码/解决方案。使用 `systematic-debugging` 技能进行根因调查，找到根因后用 `root-cause-to-close` 技能进行方案设计、验证与清理。仅在确认不存在根本因素（或无法定位）后，方可补充预防措施。所有新增的预防/防御/解决方案必须**真实有效**，杜绝任何无效或不必要的措施。

### 常见根因速查

| 现象 | 常见根因 | 检查方法 |
|------|---------|---------|
| 桌面壳界面不刷新/卡顿 | Rune 状态更新未唤醒重渲染或阻塞调用 | 检查 `Latest`/队列驱动与主线程阻塞；用 `--scene <scene> --tree` 核对结构与状态 |
| 后端接口 500/前端显示连接失败 | `adl-server` 未启动、`ADL_SERVER_URL` 不一致或 handler 错误 | 看 `[rune-dev] server=`、`/health`、`adl-server` 日志与 `AppError` 映射 |
| CEF 浏览器无画面 | 引擎未安装/启动失败或帧回读失败 | 查 `env-hosted/cef`、`ADLO_BROWSER_ENGINE_SOCKET`、引擎日志与 `--cef-smoke` 报告 |
| NSIS 安装钩子探针误杀宿主进程 | 默认 `ADL_SIDECAR_IMAGE` 执行 taskkill | 用 `scripts/nsis-hook-probe.mjs`（传假进程名）运行探针 |

### 无法定位根因时的调试手段

无法定位根因时，不要凭空猜测。按以下优先级执行：

1. **无头场景树**：`adlo-rune --scene <scene> --tree <json>` 或 `pnpm run e2e:rune`，核对渲染结构与状态。
2. **日志文件**：`adl-server` 日志（debug `<worktree>/adlo/.adl-logs/`；dev 启动器临时数据根 `logs/`；release `<data_root>/logs/`），用 `log:tail` 或 `read` 查看；详见 [日志手册](../../docs/development/logs.md)。
3. **端点/数据取证**：`/app/info`、`/health`、`/env/status` 与数据根文件；CEF 浏览器数据在 `<data_root>/browser/rune-profile*`。
4. **其他调试手段**：在前述方式不可行时，采用合适的替代调试方案（例如对照测试或最小复现脚本）。

详见 [adlo/AGENTS.md](../../adlo/AGENTS.md#调试工具) 与 [session-evidence.md](../../docs/agents/session-evidence.md)。

## 编码风格规范

### Rust 与脚本
- 遵循 `rustfmt` 默认配置；**禁止 `unwrap()`**（测试外），使用 `?` 运算符或模式匹配
- 错误类型使用 `thiserror` + `AppError` 统一处理；禁止裸 `String` 错误跨边界
- Node 脚本（`adlo/scripts/*.mjs`）遵循现有脚本风格与 `check-script-lint`；禁止新增 `as any` 型弱化或未登记的死导出
- Rune 客户端 `text(...)` 只接受静态字面量；动态文本走 `raw_text` / `dynamic_text` 并用 `i18n-allow:` 说明原因

### 注释与断言

注释只写代码与测试能证明的事实。写范围、极值、唯一性时给出证据：数字直接引常量或用「当前实现…」表述；确需保留绝对措辞时在该行加 `claim-allow: <证据>`。`check:comment-claims` 会对「必然 / 总是 / 永远 / 唯一 / 全部…都 / 一律」一类措辞要证据。

**可枚举清单不复述**：不要写「三种构建方式 / 四项检查 / 五个成员」这类会随实现变化的清单，改为指向定义处（见对应模块 / 测试）。两份清单会逐渐漂移，并在复审里变成低价值的逐轮措辞修正。

### Commit 与分支规范
- **分支命名**：kebab-case，最多 3 个单词，禁止斜杠/类型前缀
- **Commit 信息**：`type(scope): summary`（feat/fix/docs/chore/refactor/test）
- Scope 选项：`core` / `rune` / `rust` / `browser` / `terminal` / `ipc` / `docs` / `deps`
- **含特殊字符的提交信息**：用 `write` 工具把消息写到临时文件（UTF-8 无 BOM），再 `git commit -F <文件>`；shell 内联写文件（`Set-Content` / `WriteAllText` / here-string）会被权限拒绝。
- **多行或含中文标点的提交信息也走 `-F`**：这类 `git commit -m` 偶发被 shell 扫描器以
  `invalid-structure` 拒绝。被拒后不要反复重试同一条
  `-m`，直接改临时文件提交。

### 并行工作树约束
- **隔离单位**：一分支 = 一工作树 = 一会话；并发会话各自在 `SourceWorkspace-worktrees/` 下的独立工作树中开发，禁止两个会话共用同一目录
- **不跨树编辑**：禁止直接修改其他工作树的文件；跨分支协作只通过提交与合并
- **不共享构建目录**：禁止共享 `CARGO_TARGET_DIR`
- **契约单写者**：HTTP/WS 端点与类型、CEF 线协议、i18n 词表、依赖与构建配置同时只允许一个会话修改
- **记忆不落分支**：分支工作树内禁止写 `.workbuddy/memory/**`（该目录被 git 跟踪，多分支并行必然冲突）
- **保留优先**：工作树默认保留（含合并后），清理须用户明确要求

完整流程（开工自检、新建 / 复用槽位、异常处置）见技能 [parallel-branch-development](../skills/parallel-branch-development/SKILL.md)（唯一真源）。

## 磁盘清理与 target 治理

构建产物由 `.cargo/config.toml` 统一治理。P6 收尾用 `clean-target.ps1 -WhatIf` 干跑；`target/debug` 超 30 GB 才全量清理；dev 实例状态在 `adlo/.adl-instance/`，`cargo clean` 不碰它（要连状态删需显式 `-IncludeInstanceState`）。完整规则与 `worktree:disk` / `worktree:sessions` 开关见 [adlo/AGENTS.md](../../adlo/AGENTS.md#磁盘空间管理)；所有清理均为**永久删除**。

## 相关文件

- [mandatory-testing.md](./mandatory-testing.md) — 测试要求 / 结束验收流程
- [quality-gates.md](./quality-gates.md) — 质量门禁
- [error-handling.md](./error-handling.md) — 错误处理
