# 开发操作手册

命令默认在 `adlo/` 执行；从仓库根加 `pnpm --dir adlo ...`。运行锁定、最低硬件与工作树选择以 [根 README](../README.md)和 [并行分支技能](../../.agents/skills/parallel-branch-development/SKILL.md)为准；详细命令表在 [commands 规则](../../.agents/rules/commands.md)，不在这里另画一份。

## 开发运行

| 命令 | 用途与限制 |
| --- | --- |
| `pnpm run dev` / `dev:rune` | Rune 桌面开发：`run-rune-surface.mjs --mode desktop` 构建并启动隔离 `adl-server`（临时数据根、随机端口、独立日志目录），打印 `[rune-dev] server=http://127.0.0.1:<port>` 后以 `ADL_SERVER_URL` 运行 `adlo-rune`；退出时清理子进程与临时目录 |
| `pnpm run dev:web` / `dev:both` | Rune 浏览器预览 / 双端同时：`--mode web` 或 `--mode both` 在同一隔离后端上启动 wasm32 预览（`[rune-dev] web=http://127.0.0.1:<port>/`），`dev:both` 另开桌面窗口；支持 `--log-level` / `--log-mode` / `--log-dir` / `--keep-logs` 等日志参数，每工作树独立数据/端口/日志 |
| `cargo check -p adlo-rune --target wasm32-unknown-unknown` | 校验 Web 端同源编译；桌面/Web 共用 `rune-app/src/` |
| `pnpm run e2e:rune` | 构建 `adlo-rune` 后跑 7 个无头场景（`shell/ready/wizard/workspace/terminal/browser/error`）并校验 `--tree` 渲染树非空；`-- --skip-build` 或 `ADLO_RUNE_BIN` 复用二进制 |
| `cargo run -p adlo-rune -- --scene <scene> --tree <json>` | 直接运行单个无头场景；`--snap <png> --scene ready --settle` 可导出快照 |

启动器在系统临时目录创建数据根（`ADL_STORAGE_LOCATOR_PATH` / `ADL_LOG_DIR` 指向其中），不要手工并行启动第二个共用数据的 server。本地资料是否应同步另由 [本地工作树](local-worktrees.md)决定。长驻输出和重启使用后台/重定向入口，敏感令牌只在本地定位，不入文档。

## 环境、日志与本地状态

| 位置 | 入口 | 注意 |
| --- | --- | --- |
| 依赖模型/运行目录 | [环境依赖](../architecture/current/env-dependencies.md) | 已装、系统、受管来源与具体落点；CEF 只读宿主依赖；开发数据根在临时目录 |
| 日志的开关、目录和动态开关 | [日志手册](logs.md) | CLI > `ADL_*` > config > 默认；`RUST_LOG` 是硬上限；dev 与安装版可能写不同目录 |
| 现场排查 | [会话取证](../agents/session-evidence.md) | 先取实例与真实日志；Rune 原壳无 WebView DOM，不依赖 CDP |
| 本地资料、参考仓 | [本地工作树](local-worktrees.md) | 跟踪项目内容与本地副本不同，不能同步全 `docs/`、忽略产物或凭据 |
| DSH 状态卡与恢复 | [内置浏览器](../architecture/current/builtin-browser.md) | 两个 harness 共用版本 UI，进程恢复是宿主行为 |
| Git 恢复与冲突 | [工作区与检索](../architecture/current/workspace-and-retrieval.md#工作区git-与预览) 与 [合并技能](../../.agents/skills/finishing-a-development-branch/SKILL.md) | 诊断前先读当前操作的效果，不把失败归于陈旧版本 |

运行环境检查遇到缺失、坏文件或网络失败时，按诊断标识定位来源；环境向导可重试，不跳过后伪造成功。测试/服务要隔离日志、数据和进程时先设置规定的变量及临时路径，再在结束时回收自己的实例。凭据/模型选择不归环境检测，所以模型引导行不计入就绪。

## 测试、发布与源码定位

- 日常 `pnpm run check:fast`，仓库不变量 `pnpm run check:repo`，脚本单测 `pnpm run test:scripts`；完整 `check:all`/打包/发布属于用户批准的流程，先看 [质量门禁](../../.agents/rules/quality-gates.md)及执行范围。检查失败以实际日志定位原因，不跳过 hook。
- 长命令用 `pnpm run check:repo:log` / `check:all:log` + `wait:logged` 或重定向到临时文件，再用 `pnpm run log:tail -- --file <路径> --grep <模式> --tail <行数>` / 日志读取工具；不靠进程未结束的输出判断失败。若工具作用域看不到 ignored 日志，直接读明确绝对路径。
- 发布见 [发布技能](../../.agents/skills/adlo-release/SKILL.md)；更新机制与钩子见 [应用更新](../architecture/current/update.md)。测试用例应说明输入与验证目标，不把通过次数伪造成质量证明；结构化运行证据见[测试模式](../analysis/adlo/patterns/testing.md)。
- 查代码优先 [CodeGraph](../../.agents/skills/codegraph-knowledge-graph/SKILL.md)（符号/调用链/影响面），字面量用 grep，单文件用 read。每工作树独立 `.codegraph/`；常规修改前按 [并行技能](../../.agents/skills/parallel-branch-development/SKILL.md) 检查树、占用和依赖。入口到源码的索引见 [源码地图](../analysis/README.md)。

## 开发工具链维护

pnpm / Corepack 的 pin 是包装器的行为契约，不是一次安装命令的快照。升级按以下顺序执行，每一步以实际命令结果决定是否继续：

| 步骤 | 核对点 | 权威配置或操作 |
| --- | --- | --- |
| 目标与完整性 | 从目标 tag/版本读真实版本与 `dist.integrity`；用现有 pin 校验换算方法。Corepack 的 `sha512` 是 hex，不是原 base64 | 两处 `package.json` 的 `packageManager`；npm 元数据与 Corepack |
| 双锁文件、依赖 | 仓库根与 `adlo/` 均做冻结安装；锁文件对不齐时只更新应有的 pnpm lock 区段，再冻结安装；pnpm 12 的 `packageManagerDependencies` 是新的前置 YAML 文档，分析器不能误读前段 | 两份现行 `pnpm-lock.yaml`、工作区生产脚本 |
| 声明与版本文实 | `notices:generate` 后离线检查；只更新有效基线说明、同步规则镜像，旧实验/历史计划保留 | `adlo/rune-app/notices/third-party-notices.json`、[规则镜像](../../.agents/rules/project-overview.md)、[声明说明](../analysis/adlo/operations.md#源码证据读法) |
| 工作树兼容 | 锁文件段布局变化才需要改 `worktree-registry.mjs` 的 `depsState`，有匹配回归再判通过 | `worktree:env`、`check:repo`、[本地工作树](local-worktrees.md) |

pnpm 12 的原生实现仍用既有命令、配置和 lock 概念；命令/锁文件的精确流程以 [pnpm 12 发布说明](https://pnpm.io/blog/whats-different-in-pnpm-12)和目标版本的官方发布页为准。升级后如环境工具报告 `deps: stale`，按脚本提示重装；不要凭缓存名删目录。提交和范围检查按 [贡献说明](../../adlo/CONTRIBUTING.md)与规则入口执行。

## 技能与上下文治理

- [技能维护与同步机制](skills.md)负责引入/更新第三方技能、overlay、三镜像和跨工作树补副本；当前命令及说明以工具可读输出为准。
- 注入上下文按根说明、目录专页与自动应用规则计算，规则快照不直接写进架构页。预算和技能判定从[上下文治理](context.md)和 [门禁实现](../../adlo/scripts/check-context-budget.mjs)核实；改预算要显式评审，不把文档瘦身变相变成规则放宽。
- 核对跨工作树变更要分“已提交的内容”与“本地副本”；本地同步工具不会替入口判断所有不可入库的文件。查看 [同步清单](local-worktrees.md#仓库内外的资料与核验步骤)和校验结果，再决定合并。
