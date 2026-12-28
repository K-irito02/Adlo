# Adlo - 项目治理规则

本仓库是 Adlo 的单一仓库：根目录承载规划与治理，`adlo/` 是基于 Rust + Tauri 2.x 的桌面应用实现工作区。

## 双根结构

| 目录       | 职责                                                                                            |
| ---------- | ----------------------------------------------------------------------------------------------- |
| 仓库根目录 | 规划与治理：`AGENTS.md`、`docs/`、`CONTRIBUTING.md`、`GLOSSARY.md`、`CONTEXT.md`、`SECURITY.md` |
| `adlo/`    | 实现工作区：Rust + Tauri 桌面应用 + WebView 前端                                                |

> `references/`（本地，未入库）：`ghostty`、`bklit-ui` 参考源码在三个工作树中对齐；新参考项目先向用户确认范围。详见 [local-worktrees.md](./docs/development/local-worktrees.md)。

> **媒体仓**：`E:\AI-DIGITAL-LIFE\MediaWorkspace`（独立 Git 仓）——宣传物料技能/产物/文档均在其仓内（规则见其 `AGENTS.md`）；本仓用 `.agents/skills/` junction 引用（如 `video-shotcraft`），`pnpm --dir adlo run setup:worktree` 会建好。

## 项目形态

当前形态：**桌面应用宿主**（工作区、编辑器、终端、浏览器、存储与系统能力）。技术栈与功能清单见 [adlo/AGENTS.md](./adlo/AGENTS.md)；范围边界见 [phase-boundary.md](.agents/rules/phase-boundary.md)。

## 代码知识图谱

**先判检索类型，再选工具：**

- **符号 / 调用链 / 影响面 → `codegraph_explore`**：跨 ≥3 个调用点或 Rust / TS 边界时一次拿源码与调用路径（技能 `codegraph-knowledge-graph`，`maxFiles: 3`）；不要先 grep 再逐个 read。它是 OpenCode 顶层直接工具（插件 `.opencode/plugins/codegraph-explore/`），直接调用 `codegraph_explore({ query, maxFiles: 3 })`；索引在 `adlo/.codegraph/`（CLI 兜底：`pnpm --dir adlo run codegraph:explore -- "<符号>"`）。
- **字面量 → `grep`**：i18n key、UI 文案、CSS 类名 / 选择器、菜单 / 命令键值、配置键；图谱按词法召回，会把文案搜成无关符号。
- **单文件细节 → `read`**。
- **外部参考代码直接复用**须标注 MIT 来源；渐进式源码索引见 [docs/analysis/adlo/](./docs/analysis/adlo/)。

## 并行开发（多会话 / 多 agent）

并发会话在 `SourceWorkspace-worktrees/` 下独立工作树开发：**一分支 = 一工作树 = 一会话**。流程（开工自检、新建 / 复用槽位、保留策略、异常处置）以 [parallel-branch-development](.agents/skills/parallel-branch-development/SKILL.md) 为唯一真源。

**开工铁律：** 改任何文件前，先输出该技能 §2 的 `[ENV]` 快照并经用户选定工作树（`pnpm --dir adlo run worktree:env`）。新工作树先跑 `pnpm --dir adlo run setup:worktree`（hooks + CodeGraph 索引）。

**跨工作树对齐**：分支提交/对齐后跑 `local-docs:sync` / `skills:worktrees:sync`，并用 `check:local-docs` / `check:skills-worktrees` 校验（未提交的 tracked 技能改动会报冲突）；详见 [skill-updates.md](docs/development/skills.md)。

## 问题排查与调试

**先定位根本原因，再修复**；无法定位时用调试手段代替猜测。全流程用 [root-cause-to-close](.agents/skills/root-cause-to-close/SKILL.md) 技能。调试工具见 [adlo/AGENTS.md#调试工具](./adlo/AGENTS.md#调试工具)，排查规范见 [dev-rules.md](.agents/rules/dev-rules.md#问题排查规范)。排查具体功能前先读 [docs/knowledge-base/README.md](./docs/knowledge-base/README.md) 对应域；桌面壳 UI 的 localStorage 用 `adlo/scripts/read-webview-state.mjs` 只读读取。

## 工具选择（Agent）

- **文件枚举 / 读取 / 检索**：列文件用 `glob` / `git ls-files`，读文本用 `read`，写文件用 `write` / `edit`，检索用 `grep`；shell 只跑命令（`Select-String` / `rg -n` / `findstr` / `Get-Content` / `Get-ChildItem -Recurse` / `writeFileSync` / `git grep` 等被拒，清单见 `.opencode/opencode.json`，产品差异见 [agent-products.md](./docs/agents/agent-products.md)）。临时日志/长输出用 `>` 重定向到 `$env:TEMP` 后用 `read`/`grep`（不用 `Out-File`/`Tee-Object`）。
- **短输出**用工具参数（如 `--reporter=dot`）；**长门禁 / 开发服务器**先落盘再读 tail（管道会缓冲到进程退出，看似挂起）；长驻 dev server 的启动与收尾见 [commands.md](.agents/rules/commands.md#开发命令adlo)。
- **多候选 / 长重构按项收口**：每项用 `pnpm --dir adlo/frontend run check:slice`（未提交改动，`--base HEAD --skip-tests`）+ 定向 `test:one`；完整 `check:changed`（merge-base）只在轮次收口跑一次。长门禁走 `check:changed:log` + `wait:logged`，不要前台等。
- **批量改源码 / 文档**用 `edit` / `write`；同一文件并行 `edit` 前确保 `oldString` 唯一（多处用 `replaceAll`）；shell 内联改写会破坏 CJK，提交信息含这些字样时用 `git commit -F <文件>`（见 [shell-encoding.md](.agents/rules/shell-encoding.md)）。
- **上下文阶段边界**：跨阶段 / 新请求或 P4 每 2 个 review rev 时，先把决策落盘，再 handoff / 开新会话（不等 token 压缩；见 `ask-matt` PHASE-BOUNDARIES）。
- **站点元数据**、**外部调研**、**长文档取证**：入口与命令见 [commands.md#调试与取证入口](.agents/rules/commands.md#调试与取证入口)。

## 禁止项

> 「自动校验」由 pre-commit 强制执行，保留门禁（`--no-verify` 不是常规出口）。

拦截项与规则以 `adlo/package.json` 的 `check-*` 脚本为唯一真源（脚本自打印规则与修复提示，此处不复制）。常用命令见 [commands.md](.agents/rules/commands.md)。

判断项（审查判断，不自动拦截）：见 [review-judgements.md](.agents/rules/review-judgements.md)（按需加载，审查代理逐条核对越权、分层、凭据、单端、i18n、iframe/WebView、面板归属计数等）。

## 双端一致性

所有功能必须在 **Tauri 桌面应用** 和 **浏览器模式** 中保持**功能行为一致**；实现策略可因环境而异（Tauri 有 Rust 后端 + SQLite，浏览器仅 WebView + Web API）：

- **行为一致，策略可异**：用户可感知的输入→输出、交互与结果相同；存储后端（SQLite vs IndexedDB）、系统能力（原生对话框 vs Web API）可不同。
- **统一接口隔离差异**：经 `TerminalOutputStore`、`PreviewBridge` 等抽象，消费端不感知实现。
- **新增 IPC 方法必须同步实现** `tauri-bridge.ts` / `preview-bridge/` / `mock-bridge.ts`

> **桌面 E2E（opt-in）**：在 `adlo/` 下运行 `pnpm run e2e`，用 `@wdio/tauri-service` 驱动真实 Tauri 窗口，作为桌面-only 交互的补充冒烟；**不替代**双端人工验证，不属于 `check:all`。入口见技能 `desktop-e2e-wdio`。

## 编码规范

- 分支命名：kebab-case，最多 3 个单词（不带斜杠 / 类型前缀；示例：`session-recovery`）
- Commit：`type(scope): summary`，常用 scope：`core`、`frontend`、`rust`、`stores`、`browser`、`terminal`、`ipc`、`docs`、`deps`
- TypeScript/Rust 风格、Commit 与分支细则见 [dev-rules.md](.agents/rules/dev-rules.md)；测试规范见 [mandatory-testing.md](.agents/rules/mandatory-testing.md)

## Agent skills

- **加载方式**：技能唯一入口是 `.agents/skills/<name>/SKILL.md`。宿主技能工具里查不到某个技能时（用户说“用 X 技能”、工具报 not found），直接 `read` 该文件，别改去猜别的路径——注册方式因宿主而异，`SKILLS.md` §加载入口 只承诺路径。
- **Issue tracker**：GitHub Issues（`K-irito02/Adlo`，`gh` CLI）；五个 triage 标签（`needs-triage` / `needs-info` / `ready-for-agent` / `ready-for-human` / `wontfix`）见 `docs/agents/triage-labels.md`。
- **术语 / 决策**：术语表 `GLOSSARY.md`；决策记录 [docs/adr/](docs/adr/)（按域索引 `docs/adr/README.md`）。行为、术语或契约变化时用 `domain-modeling` 同步两者（P5 强制项）。
- 详见 `docs/agents/`。

## 相关文档

- [adlo/AGENTS.md](./adlo/AGENTS.md) — 实现工作区治理；[commands.md](.agents/rules/commands.md) — 常用命令
- [parallel-branch-development](.agents/skills/parallel-branch-development/SKILL.md) / [run-project-surfaces](.agents/skills/run-project-surfaces/SKILL.md) / [root-cause-to-close](.agents/skills/root-cause-to-close/SKILL.md) — 并行开发 / 双端启动 / 根因排查与收尾
- [RULES.md](./RULES.md) / [SKILLS.md](./SKILLS.md) — 规则 / 技能索引
- [GLOSSARY.md](./GLOSSARY.md) — 术语；[CONTEXT.md](./CONTEXT.md) — 架构；[RELEASE-CHECKLIST.md](./RELEASE-CHECKLIST.md) — 发布清单
- [project-engineering-constraints.md](docs/development/constraints.md) · [adding-an-ipc-domain.md](./docs/development/adding-an-ipc-domain.md) · [knowledge-base/README.md](./docs/knowledge-base/README.md) · [session-evidence.md](./docs/agents/session-evidence.md) — 工程约束 / IPC 接线 / 经验教训 / 会话证据与已运行实例取证
