---
description: Tests, typecheck, lint, format, migration, and pre-merge quality gates
globs: adlo/tests/**,adlo/frontend/**,adlo/crates/**,adlo/src-tauri/**
alwaysApply: false
---

# 质量门禁

> 命令默认在 `adlo/` 执行；在仓库根执行时，前端命令用 `pnpm --dir adlo/frontend ...`，adlo 脚本用 `pnpm --dir adlo run ...`。完整命令索引见 [commands.md](./commands.md)。

## 结束验收流程

代码变更后的自动验收入口与层级划分见 [mandatory-testing.md](./mandatory-testing.md)（触发条件、L1/L2/L3、测试材料与禁止行为）；本文是验收执行步骤、命令、修复约束、失败处理与测试补充约定的唯一真源。

## 合并前必检

| 检查项 | 命令 |
|--------|------|
| 前端 Lint + 格式 | `pnpm --dir frontend run lint` + `pnpm --dir frontend run format:check`（检查模式；修复用 `lint:fix` + `format`） |
| 前端类型 | `pnpm --dir frontend run typecheck` |
| 前端类型（dev 工具链） | `pnpm --dir frontend run typecheck:dev` |
| 前端 i18n 覆盖 | `pnpm --dir frontend run check:i18n` |
| 前端 i18n 孤儿回归（差异感知） | `pnpm --dir frontend run check:i18n:orphans:changed`（pre-commit 与 `check:changed` 已自动执行） |
| 源码字符串断言 | `node scripts/check-source-assertions.mjs`（断言只命中 import/interface 时删除实现用例仍绿；`check:changed` / pre-commit / `check:repo` 自动执行） |
| vendored 源码补丁登记 | `node scripts/check-vendored-pristine.mjs`（改动 vendored 上游源文件须先在对应 `VENDORED.md` 记录并登记 `PATCH_ALLOWED`；`check:fast` / `check:changed` / pre-commit / `check:repo` 自动执行） |
| Rune 动态文本 i18n | `node scripts/check-rune-i18n.mjs --base <ref>`（新增动态 `text(...)` 须改 `raw_text` + i18n 前缀，静态模板加 `i18n-allow:`；`check:fast` / `check:changed` / pre-commit 自动执行） |
| Rust `allow(dead_code)` 理由 | `node scripts/check-rust-dead-code.mjs --base <ref>`（无条件 `dead_code` 豁免须加 `dead-code-allow:`；`check:fast` / `check:changed` / pre-commit 自动执行） |
| 前端测试 | `pnpm --dir frontend run test` |
| Rust 格式 | `cargo fmt --all -- --check`（检查模式；修复用 `cargo fmt --all`） |
| Rust Lint | `pnpm run cargo:clippy`（= `stage:sidecar` + `cargo clippy --workspace --all-targets -- -D warnings`） |
| Rust 编译 | `pnpm run cargo:check`（= `stage:sidecar` + `cargo check --workspace`） |
| Rust 测试 | `pnpm run cargo:test`（= `stage:sidecar` + `cargo test --workspace`） |
| **重构验证** | `pnpm --dir frontend run typecheck` + `pnpm --dir frontend run test` + `pnpm run cargo:check` + `pnpm run cargo:test` |
| **双端一致性验证** | **分别在 Tauri 桌面和浏览器模式下验证功能一致** |
| **合并前（非快进 / 无门禁证据）** | 先跑 `node scripts/check-all.mjs --from cargo:clippy`（约 2 分钟，只覆盖最容易长期坏掉的 Rust 全量腿）；红了先修，**别先建 merge commit**。合并后再跑完整 `check:all` |

> 双端一致性验证项详情见 [desktop-ui-verification.md](./desktop-ui-verification.md) 和 [tauri-shell.md](./tauri-shell.md)。

## 执行范围（默认受影响，全量需批准）

| 场景 | 命令 | 说明 |
|------|------|------|
| 日常改动 / 提交前 | `pnpm --dir frontend run check:changed` | 变更文件 lint/format + 类型/契约不变量（含 `check-rune-i18n`、`check-rust-dead-code`、`check-vendored-pristine`）+ `vitest related` 受影响用例；检测到 Rust 变更（含 `browser-engine` / `rune-app`）时自动追加受影响 crate 的 fmt/clippy/单测（普通 crate `--lib`，bin-only crate 跑 `--bins`；`browser-engine` 变更追加 `--features cef` clippy）；依赖清单 / 锁文件变化时追加 `notices:check` 离线漂移检查；无 `src/` 变更则跳过前端测试 |
| 修复循环（未提交） | `pnpm --dir frontend run check:changed --base HEAD` | 只检查工作区本轮改动；工作区干净且 base=HEAD 时直接失败（防止提交后假绿） |
| 修复循环（已提交 / checkpoint） | `pnpm --dir frontend run check:changed --base merge-base` | 覆盖「分支分叉点..工作区」；`check:review` 默认即此口径 |
| 审查后续轮次 | `pnpm --dir adlo/frontend run check:review:since -- --since-state "<out>/state-<phase>-rev<N>.json"`（已提交迭代可用 `-- --base <last-rev-sha>`） | 只覆盖上一轮快照以来的改动；中间 rev 另只跑定向 `test:one`，退出 P4 前仍跑完整 `check:changed` |
| Rust 单 crate | `cargo test -p <crate>` | 手动补跑集成测试或特定过滤用例（`cargo test -p <crate> --tests`） |
| 桌面-only 交互改动（可选） | `pnpm run e2e:build` → `pnpm run e2e` | opt-in 桌面冒烟（真实窗口/IPC）；**不属于** `check:all`，规则见技能 `desktop-e2e-wdio` |
| 发布打包 Tauri 前 | `pnpm run check:all:log` → `pnpm run wait:logged -- --name check-all` + 双端验证 | **必须先通知用户并获批准**，不得自行执行；长命令输出落盘，只读尾部摘要 |
| 改完再验一次仓库不变量 | `pnpm run check:repo:log` → `pnpm run wait:logged -- --name check-repo` | 秒级仓库不变量聚合（非 `check:all`）；同样归档上一轮证据，避免重跑前台缓冲 |
| 远程 CI 失败 | `pnpm run ci:status` / `pnpm run ci:logs -- --run <id>` | 失败会自动开 `ci-failure` issue（含失败 job/step 与运行链接）；通知、`gh auth` 前置与修复流程见 [docs/agents/ci.md](../../docs/agents/ci.md) |

> `check:changed` 检测到 Rust 变更时会调用 `scripts/check-rust-changed.mjs`：`cargo fmt --all -- --check` 总是执行，clippy 与受影响 crate 的单测仅在 Rust 变更时执行（普通 crate 跑 `--lib`；bin-only 的 `src-tauri`/`adlo` 跑 `--bins`，否则 `-p adlo --lib` 会以「no library targets」失败）；`--skip-test` 只用于排查脚本本身。前端解析后的 base 会透传给 Rust 检查；已提交的检查用 `--base merge-base`。`check:changed` 运行中不要并发 `check:rust:changed` 或手动 `cargo test`：直接单跑 `check:rust:changed` 会检测到同工作树活动 `check-changed` 任务并退出 2 提示先 `wait:logged`（`check:changed` 自己的子进程带 `ADL_CHECK_CHANGED_CHILD=1`，不受影响）。
>
> **仅文档增量的测试缓存**：`check:changed` 在 `<adlo>/.adl-instance/check-changed-tests.json` 记录上一次含测试完整通过的非文档代码摘要；相对 base 的代码摘要未变时（仅 `docs/**`、`.md`、治理文档、进度文件、原型等变化）自动跳过 vitest 与 Rust 测试，仍跑静态与文档检查，结束打印 `tests skipped (... docs-only delta)`。任何代码、配置或脚本变更都会改变摘要并照常跑测试；缓存损坏/过期按未命中处理；`--skip-tests` 仍可手动只跑静态项。代码摘要复用 `changedFiles(git, base, { detailed: true })` 返回的同一份 changed-set / `statusEntries`（含删除项），不再单独重跑 git 查询。
>
> **变更类别单一来源**：`check:changed` 的类别/步骤/测试计划与 `.husky/pre-commit` 的 `HAS_*` 谓词均由 `adlo/frontend/scripts/changed-gate-plan.mjs` 分类器派生（pre-commit 经 `pre-commit-plan.mjs` 输出 shell 赋值后 `eval`），不再在 hook 里手写正则。diff 门禁的 git 环境清理、基线解析、changed-set 与 added-lines 解析统一走 `adlo/scripts/lib/git-scope.mjs`；`changedFiles` 默认保持既有 `--name-only --diff-filter=ACMR` 口径，`{ detailed: true }` 返回给缓存摘要的 `statusEntries`；CSS 样式锁发现按当前前端前缀查询 `${prefix}src/**/*.css.test.ts` 并追加 `src/styles`；未显式传 `--base` 的 diff 脚本默认 `merge-base(origin/HEAD|origin/main, HEAD)` 并在缺失时回落 `HEAD`（保留 `check:changed` 的 base=HEAD 空改动 guard）；显式 `--base` 必须能解析，未知参数按各脚本用法报错。

> `check:changed` 先跑秒级检查（`check:comment-claims` 注释断言 / i18n / 术语表 / 文档链接），失败即停；Rust 与 vitest 放在最后，避免一处措辞错误让整条门禁重跑。修复循环的 `lint:changed:fix` 也会同步执行 eslint --fix + prettier --write，并顺带跑注释断言门禁提前报错。新增代码注释里的绝对/计数断言应改写为可验证表述，或在行尾加 `claim-allow: <证据>`。**写「反例说明」时**（`注意不要写成 X，那样 Y 不生效`）同样会被判为断言：这类句子确实要保留「为什么不能那样写」的信息，最省事的出路是行尾 `claim-allow: 反例说明，非行为断言`，而不是把句子改得读不出警示意图。测试文件里的软词（`不得`/`必须`/`不会`/`统一`/`都会`/`所有…都`）、带 hedge 前缀的软词（如「可能都会触发」）以及「统一格式/命名」这类普通搭配不按绝对断言拦截，强断言词与数字断言仍生效。该检查只覆盖产品代码；`.agents/skills/`、`.opencode/skills/`、`.trae/skills/` 的第三方/治理内容由 `check-agent-dirs` 与 `check-context-budget` 治理，不参与注释断言门禁。

> `check:repo` 的 e2e 类型检查经 `adlo/scripts/e2e-typecheck.mjs` 包装：Windows 上 `tsc --noEmit` 偶发进程级崩溃（`0xC0000409`，stdout/stderr 全空），同一命令重跑即过；包装只在「非零退出且没有任何输出」时自动重试一次，带诊断输出的真实类型错误原样失败。

> **共享 test setup**：`frontend/src/test-setup.ts` 变更会让 `vitest related` 扩到全量。修复循环用 `check:changed -- --skip-tests` + 定向用例，最终快照再跑全量并预留 1800s；多轮审查前先提交 checkpoint，可用 `--base HEAD` 只查本轮。

## 浏览器模式真实 UI/样式验证（隔离实例）

需要读取 `getComputedStyle` 或验证真实拖拽/样式时，用隔离实例，不要占用用户正在运行的 `dev:tauri` 端口：

1. `pnpm --dir adlo run serve:server -- --no-build`：打印临时数据目录上的 ad-server URL。
2. 另开终端：`$env:VITE_ADL_SERVER_URL='<上一步 URL>'; pnpm --dir adlo/frontend exec vite --host 127.0.0.1 --port 5178 --strictPort`。
3. 浏览器打开 Vite 地址验证；结束后终止 Vite 与 ad-server，删除临时数据目录。
4. 审查子代理自行启动的服务也必须在返回前关闭（见 `review-brief.md`）。

**聚合门禁**：`pnpm run check:all`（在 `adlo/` 执行）= `check:repo`（`check:css-globals` / `check:brand` / `check:stale-terms` / `check:tracked-ignored` / `check:context-budget` / `check:ui-manual` + `test:scripts` + `scripts:format:check` + `e2e:typecheck`）+ Rust fmt/clippy/check + `notices:check`（第三方声明与锁文件漂移，离线；需要全平台 crate 源码，先 `cargo fetch --locked`）+ cargo test + 前端 `check:full`（`check:static` + 全量测试）。合并后必须跑它；它是语义冲突的唯一兜底，但不替代日常的受影响范围检查。

> `check:repo` 是合并门禁与 pre-push 的**共用**仓库级聚合（pre-push 直接调用它），其组成以 `adlo/package.json` 的 `check:repo` 字段为准；pre-push 不得另写一套。

**禁止**在未获用户批准时执行全量测试、`check:full`、`check:all` 或 `cargo tauri build`。

## 高风险改动

| 改动类型 | 必须覆盖 |
|----------|----------|
| Tauri Command / capability | Rust 单测或集成测试 + 文档同步 |
| 存储迁移 | 迁移/存储相关测试 |
| `kernel` 契约 | Rust 单测 + IPC 对齐 |
| UI 组件 | 前端测试 + 视觉验证 |

## SQLite 规则

- Schema 变更必须带迁移脚本
- 迁移脚本位置：`crates/migration/`

## 重构门禁

重构后必须执行完整验收流程（L3 全量级），命令清单见上方「合并前必检」表，并额外确认：
- [ ] 行为回归：关键用户路径无退化
- [ ] 双端一致性：Tauri 桌面和浏览器模式下功能一致

> 触发条件与层级划分见 [mandatory-testing.md](./mandatory-testing.md)；命令、修复约束与失败处理以本文为准。

## 验收执行流程

按依赖关系先轻量后重量，前后端可并行：

```
步骤 1（并行）：
├── 前端组：① ESLint 检测并修复 lint:fix ② Prettier 格式化 format ③ TypeScript 类型检查 typecheck
└── 后端组（Rust）：① rustfmt 格式化 ② pnpm run cargo:clippy --fix ③ pnpm run cargo:check
步骤 2（并行）：前端 pnpm --dir frontend run test；Rust pnpm run cargo:test
步骤 3（可选）：前端 coverage；Rust cargo llvm-cov --workspace（仅收集，不设硬性门禁）
```

日常无需全量测试，只跑受影响部分；全量执行前必须取得用户批准（见上文「执行范围」）。命令清单见 [commands.md](./commands.md#测试命令)。

### 修复约束

ESLint/Clippy 的 `--fix` 自动修复和人工修复必须：不破坏现有功能与 UI/UX；修复前评估涉及模块与依赖；是经充分论证的正向改进（性能、安全、可维护性或体验）；只修工具报告的问题，不做无关代码变更；修复后重跑类型检查和测试确认无回归。

### 结果处理

失败时：记录失败步骤/错误/用例名 → 区分实现 bug 与测试过时 → 按修复约束修复 → 从步骤 1 重新执行完整流程 → 修复尝试 3 次仍失败向用户报告并等待指示。

### Flaky Test 处理

| 判定 | 处理 |
| --- | --- |
| 连续运行 5 次，偶发失败 ≤ 2 次 | 标记为 flaky，记录日志，不阻塞验收 |
| 连续运行 5 次，失败 > 2 次 | 视为真实失败，按失败流程处理 |
| 已知 flaky test | 登记到 `adlo/frontend/scripts/flaky-tests.json`；`pnpm --dir frontend run test:flaky` 单独运行，`check:changed` 自动加 `--exclude` |

### 覆盖率收集

前端 `@vitest/coverage-v8`（lcov + text）、Rust `cargo llvm-cov`（lcov + html），仅参考，不设硬性门禁。

## 测试用例强度与变异自检

| 场景 | 最低强度 |
| --- | --- |
| 计时 / 防闪烁（延迟、最短展示、去抖） | 用 fake timers 跨过阈值两侧断言；断言「不应出现」时也越过阈值再断 |
| 资源生命周期（缓存淘汰、worker、object URL） | 断言 dispose/destroy 被调用；覆盖组件已卸载 / 已被新请求取代的路径 |
| 缓存命中 | 同时断言「未重复解析/渲染」且「越过延迟窗口后仍无加载占位」 |
| 仅 DOM 的交互（双击、触屏、焦点） | 用事件级别测试（必要时自造 `pointerType`），不只测回调 |
| 回归修复 | 以修复前代码/数据形态作输入，先在修复前确认变红；不预置修复后的状态 |
| 分支切换 / 竞态 | 模拟旧请求晚于新文档返回，断言旧结果不落到新视图 |

新增或修改行为/UI 用例后先自做变异：删除或反转被测实现/关键分支，运行用例确认变红（可用 `test:mutation`，见 [commands.md](./commands.md)）；同一断言多处重复时保留一处。

## 测试补充约定

- **异步拉取后读 store**：effect/action 先 `await` 拉取再读 store 时，必须有冷启动用例（store 初始为空，拉取后断言后续使用新数据）；只有「store 已有数据」的温路径不算覆盖。
- **Store 测试状态种子**：从真实 `useAppStore` 入口读写；不要照抄旧测试的 `as unknown as UISlice`（`check-no-new-any` 拦新增行），局部状态用 `satisfies Partial<StoreState>`。
- **Portal 组件测试**：`createPortal` 挂载的对话框/菜单/Toast 从 `document.body` 查，不用 `render()` 的 `container`。
- **询问机制**：需要外部服务/API mock、复杂业务数据编排、无法从现有类型推断测试数据时询问用户，不自行生成。
- **测试临时目录隔离**：测试创建的临时目录必须进程唯一（`uuid` 或 `std::process::id()` + 计数器）；禁止固定名目录，`check-source-hygiene` 对新增行给出 warning。
- **异步渲染与行为就绪**：内容就绪用 `findByText` / `findByRole`；行为就绪必须等焦点进入、按钮启用或 store 状态落定；单文件绿、全量红时先查此竞态。
- **设置卡片行律收边锁**：行律契约要求测量尺、portal 挂载点等非行空 div 不得出现在卡片内末位；结构测试锁定 `card.lastElementChild` 即末行本身（例 `HarnessVersionCard.structure.test.tsx`）。

## 注意事项

> **set-state-in-effect 修复规范**：禁止使用 `requestAnimationFrame` 等异步包装绕过 React 18/19 StrictMode 双重调用检测。正确做法是使用 `useRef` 守卫配合 cleanup 清理函数，或重构为不可变状态更新。`requestAnimationFrame` 反模式会导致时序竞争、测试 flaky 和内存泄漏。

## 相关文件

- [mandatory-testing.md](./mandatory-testing.md) — 结束验收流程（核心入口）
- [tauri-shell.md](./tauri-shell.md)
