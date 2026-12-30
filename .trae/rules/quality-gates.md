---
description: 测试、格式、lint、迁移与合并前质量门禁（Rune + Rust workspace）
globs: adlo/**
alwaysApply: false
---

# 质量门禁

> 命令默认在 `adlo/` 执行；在仓库根执行时用 `pnpm --dir adlo run ...`，或用根包装 `pnpm run adlo -- <script>`。完整命令索引见 [commands.md](./commands.md)。

## 结束验收流程

代码变更后的自动验收入口与层级划分见 [mandatory-testing.md](./mandatory-testing.md)（触发条件、L1/L2/L3、测试材料与禁止行为）；本文是验收执行步骤、命令、修复约束、失败处理与测试补充约定的唯一真源。

## 合并前必检

| 检查项 | 命令 |
|--------|------|
| Rune 快速门禁 | `pnpm run check:fast`（comment-claims / rune-i18n / gen-rune-i18n --check / rust-dead-code / vendored-pristine / rust-pub-docs / script-lint） |
| 仓库不变量 | `pnpm run check:repo`（docs-links / doc-source-paths / docs-index / readme-parity / brand / stale-terms / deleted-crates / tracked-ignored / context-budget / rust-platform-cfg / rust-pub-docs / gen-rune-i18n / kb-counts / kb-index / skills / script-lint / test:scripts / test:plugin-sdk / test:builtin-plugins / check:plugin-kernel） |
| Rust 格式 | `cargo fmt --all -- --check`（修复用 `cargo fmt --all`） |
| Rust Lint | `pnpm run cargo:clippy`（`cargo clippy --workspace --all-targets -- -D warnings`） |
| Rust 编译 | `pnpm run cargo:check`（`cargo check --workspace`） |
| Rust 测试 | `pnpm run cargo:test`（`cargo test --workspace`，全量需批准）或 `cargo test -p <crate> [filter]` |
| 脚本与插件测试 | `pnpm run test:scripts`、`test:plugin-sdk`、`test:builtin-plugins`、`check:plugin-kernel` |
| 双端一致性验证 | 桌面与 Web 共享 `rune-app/src`；行为变更按 `pnpm run e2e:rune` + 受影响单测验证，Web 降级路径用真实 `adl-server` 验证 |
| 合并前（非快进 / 无门禁证据） | 先跑 `node scripts/check-all.mjs --from cargo:clippy`（覆盖 Rust 全量腿）；红了先修，**别先建 merge commit**。合并后再跑完整 `check:all`（需批准） |

> 双端一致性验证细节见 [desktop-ui-verification.md](./desktop-ui-verification.md) 与 [dev-rules.md](./dev-rules.md)。

## 执行范围（默认受影响，全量需批准）

| 场景 | 命令 | 说明 |
|------|------|------|
| 中间修复轮 | `pnpm run check:fast` + 定向 `cargo test -p <crate>` / `test:scripts` | 秒级静态门禁与受影响用例；避免每轮重跑全量 |
| 仓库不变量 / 提交前 | `pnpm run check:repo` | 秒级仓库卫生聚合；pre-push 共用 |
| 最终候选 / 合并前 | `pnpm run check:all:log` → `pnpm run wait:logged -- --name check-all` | **全量必须先通知用户并获批准**；步骤表见 `scripts/check-all.mjs`（check:repo / local-docs / local-worktrees / skills-worktrees / cargo fmt / clippy / check / notices:check / test） |
| Rust 单 crate | `cargo test -p <crate> [filter]` | 手动补跑集成测试或特定过滤用例 |
| 桌面无头 E2E（可选） | `pnpm run e2e:rune` | 7 个无头场景 + `--tree` 非空断言；**不属于** `check:all` |
| 改完再验一次仓库不变量 | `pnpm run check:repo:log` → `pnpm run wait:logged -- --name check-repo` | 仓库级聚合（非 `check:all`） |
| 远程 CI 失败 | `pnpm run ci:status` / `pnpm run ci:logs -- --run <id>` | 失败会自动开 `ci-failure` issue；通知与修复流程见 [docs/agents/ci.md](../../docs/agents/ci.md) |

> 只改文档时仍需 `check:repo`（包含文档链接、源码路径、索引、README 对等与技能/规则镜像校验）。`check:repo:log` / `check:all:log` 的日志默认写 `%TEMP%\adl-logs\<name>.log`；修复循环改完再跑 `check:repo`。不要在前台用管道缓冲长门禁输出。

> `check:repo` 是合并门禁与 pre-push 的**共用**仓库级聚合（pre-push 直接调用它），其组成以 `adlo/package.json` 的 `check:repo` 字段为准；pre-push 不得另写一套。

**禁止**在未获用户批准时执行全量测试、`check:all` 或整个 Rust workspace 的 clippy/构建。

## 高风险改动

| 改动类型 | 必须覆盖 |
|----------|----------|
| `adl-server` HTTP/WS 端点 | Rust handler 测试 + Rune `transport.rs`/模型解析 + 文档同步 |
| CEF 线协议 / 浏览器引擎 | `browser-engine` 单测（`--features cef` 可用时） + Rune `browser.rs` 解析 + `--cef-smoke`/手动证据 |
| 存储迁移 | 迁移/存储相关测试（`crates/kernel`、`crates/storage`） |
| 内核/类型契约 | Rust 单测 + 服务端/客户端形状一致性测试 |
| Rune 状态/界面 | `cargo test -p adlo-rune --lib` + 无头场景 `e2e:rune` + 人工视觉验收 |
| 打包/签名/发布脚本 | `test:scripts` + `notices:check` + `check-release-guards`/`rune:*` 单测 |

## SQLite 规则

- Schema 变更必须带迁移脚本；迁移脚本位置：`crates/migration/`
- 查询必须参数绑定，禁止拼接 SQL；`rusqlite` 连接不跨线程滥用

## 重构门禁

重构后必须执行完整验收流程（L3 全量级），命令清单见上方「合并前必检」表，并额外确认：
- [ ] 行为回归：关键用户路径无退化
- [ ] 双端一致性：Rune 桌面与 Web 模式下功能行为一致（或明确降级）

## 验收执行流程

按依赖关系先轻量后重量：

```
步骤 1（并行）：
├── 脚本/文档层：check:fast、check:repo
└── Rust：cargo fmt --all、cargo clippy、cargo check
步骤 2：受影响 crate 测试 + pnpm run test:scripts；收口时 cargo test --workspace（获批）
步骤 3（可选）：pnpm run e2e:rune；Rune 无头场景/快照
```

日常无需全量测试，只跑受影响部分；全量执行前必须取得用户批准。

### 修复约束

Clippy 的 `--fix` 自动修复和人工修复必须：不破坏现有功能与 UI/UX；修复前评估涉及模块与依赖；是经充分论证的正向改进（性能、安全、可维护性或体验）；只修工具报告的问题，不做无关代码变更；修复后重跑相关检查和测试确认无回归。

### 结果处理

失败时：记录失败步骤/错误/用例名 → 区分实现 bug 与测试过时 → 按修复约束修复 → 从失败步骤重新执行完整流程 → 修复尝试 3 次仍失败向用户报告并等待指示。

### Flaky Test 处理

| 判定 | 处理 |
| --- | --- |
| 连续运行 5 次，偶发失败 ≤ 2 次 | 标记为 flaky，记录日志，不阻塞验收 |
| 连续运行 5 次，失败 > 2 次 | 视为真实失败，按失败流程处理 |
| 已知 flaky test | 在对应测试或进度文件中登记现象与规避方式 |

## 测试用例强度与变异自检

| 场景 | 最低强度 |
| --- | --- |
| 计时 / 防闪烁（延迟、最短展示、去抖） | 跨过阈值两侧断言；断言「不应出现」时也越过阈值再断 |
| 资源生命周期（缓存淘汰、后台任务、句柄） | 断言退出/清理被调用；覆盖取消与已被新请求取代的路径 |
| 缓存命中 | 同时断言「未重复解析/渲染」与越过窗口后的状态 |
| 状态机/输入（焦点、键盘、IME） | 用事件级测试覆盖组合键、AltGr、隐藏/恢复路径 |
| 回归修复 | 以修复前代码/数据形态作输入，先在修复前确认变红；不预置修复后的状态 |
| 分支切换 / 竞态 | 模拟旧请求晚于新文档返回，断言旧结果不落到新视图 |

新增或修改行为用例后先自做变异：删除或反转被测实现/关键分支，运行用例确认变红（可用 `review:red-proof` 隔离推演）；同一断言多处重复时保留一处。

## 测试补充约定

- **异步拉取后读状态**：`Latest`/队列异步结果写回前必须验证当前请求/代际，冷启动用例覆盖初始为空的情形。
- **测试临时目录隔离**：测试创建的临时目录必须进程唯一（`std::process::id()` + 计数器或 `mkdtemp`）；禁止固定名目录，`check-source-hygiene` 对新增行给出 warning。
- **真实端点**：服务端测试用独立 `ServerState`/临时数据根，不触碰真实 `%APPDATA%` locator；HTTP 断言走真实 handler/端点。
- **i18n/模型测试**：Rune 双语测试显式设置 `state.lang` 并断言 en-US 无 CJK 与动态名称原样；不翻译用户数据。
- **询问机制**：需要外部服务 mock、复杂业务数据编排或无法从现有类型推断测试数据时询问用户，不自行生成。
- **无头场景**：`e2e:rune` 只断言渲染树非空/关键节点，不替代真实窗口的视觉与交互验收。

## 相关文件

- [mandatory-testing.md](./mandatory-testing.md) — 结束验收流程（核心入口）
- [commands.md](./commands.md) — 命令速查
- [dev-rules.md](./dev-rules.md) — 执行规则
