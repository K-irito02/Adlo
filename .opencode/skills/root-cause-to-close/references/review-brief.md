# 审查子代理共享简报（R1 / R2）

> **历史流程说明：** 本文中的 `check:changed` / `check:review` / `check:review:since` / `test:one` / 四端桥接 / Tauri/WebView2 事实属于 Tauri/React 时期记录；当前仓命令以 `check:fast` / `check:repo` / `test:scripts` / `cargo test -p <crate>` / `e2e:rune`（全量 `check:all` 获批）为准，前端作用域示例按当前 Rune 改动目录圈 scope。

派发审查子代理时，先让它读本文件，再只给「本轮范围 / 要验证的上轮项 / 报告路径」。不要把本文件内容重复粘进每个提示词。

> 本简报是 P4 审查的唯一契约；`SKILL.md` 只讲流程与门控。两者冲突时，以 `SKILL.md` 的阶段门控与本简报的审查细则为准。

## 1. 快照与只读约束

**主代理每轮命令（子代理不执行；workdir = 仓库根；不确定 cwd 可用 `pnpm run adlo -- <script>`）：**

```powershell
# 修复循环先跑秒级前置：注释断言 + vendored 补丁登记 + 死代码（含类型重导出/测试文件/既有死导出）+ 新 Rust pub 文档 + 脚本 lint
pnpm --dir adlo run check:fast
# 长门禁先落盘再读尾部，不前台阻塞（commands.md 同口径）
# 每个 rev：check:review = 静态项 + Rust fmt/clippy（无 vitest / cargo test）
# 脚本默认 `--base merge-base`；若手工跑 check:changed 且改动已提交，也必须用 `--base merge-base`，
# 否则 base=HEAD 且工作区无改动时门禁会直接失败（防止假绿）。
pnpm --dir adlo run check:review:log
pnpm --dir adlo run wait:logged -- --name check-review --tail 120
# 同一阶段后续 rev（中间修复轮）：只覆盖上一 rev 快照以来的改动；state 路径由上一份快照打印
pnpm --dir adlo/frontend run check:review:since -- --since-state "<out>/state-<phase>-rev<N>.json"
# 已提交的迭代也可用 `-- --base <last-rev-sha>`；纯 TS 轮次不会再跑 Rust clippy。
# 中间 rev 只跑本轮相关的定向 `test:one -- <files>`；不要每轮跑全量 related `review-tests`。
# 仅当本轮所有 scope 零问题（P4 收尾候选 / 准备进 R2）：受影响测试或完整门禁（含 vitest + Rust tests）
pnpm --dir adlo run review-tests:log
pnpm --dir adlo run wait:logged -- --name review-tests --tail 120
pnpm --dir adlo run check:changed:log
pnpm --dir adlo run wait:logged -- --name check-changed --tail 120
# 快照按阶段命名；R1 用默认 --phase r1，R2 起传 --phase r2
node adlo/scripts/review-snapshot.mjs --phase r1 --rev <N> [--scopes <json|file>]
```

**审查代理类型（硬性）**：R1/R2 必须派发可写报告的 general-purpose / general 子代理，并先用
`pnpm --dir adlo run review:report -- create <报告路径> --scope <scope> --phase <r1|r2> --rev <N>`
生成骨架；子代理只填空。当前环境只有只读代理时，允许其返回完整报告由主代理按同一契约落盘；Explore / 检索代理只返回代码片段，不得作为审查代理。
单 scope 双轴模式（architecture-deepening）例外：两轴子代理先用 `pnpm --dir adlo run review:report -- create-findings <findings 路径> --axis <Standards|Spec> --phase <r1|r2> --rev <N>` 各建自己的 findings 骨架并只填自己的文件；主代理用 `review:report -- merge <报告路径> --scope <scope> --phase <r1|r2> --rev <N> --standards <file> --spec <file> [--count <N>]` 合并为唯一报告（保留两轴分节，默认计数为两轴之和、跨轴重复用 `--count` 确认），再 `review:report -- check` 校验。其余报告契约相同。
结论行写 `- 需修复项：N` 或 `- 需修复项：N（说明）`；正文复述历史结论（如
“上一轮结论「需修复项：0」”）不算结论行。派发只给 crafted context（本简报路径 + 本轮 manifest + scope + 要验证的上轮项 + 报告路径），不给完整会话历史或主代理推理；不要自审 diff 代替派发。
**报告自检**：子代理填完报告后先用 `pnpm --dir adlo run review:report -- check <报告路径>` 验证（退出码 0 才返回）；主代理收到后仍须再核验一次。

**完整门禁只跑一次**：只有“本轮所有 scope 都零问题、准备进 R2 / 退出 P4”的那个 rev 才跑 `check:changed` / `review-tests`；其余 rev 一律 `check:review`（或后续 rev 的增量 `check:review:since -- --since-state ...`）+ 定向 `test:one`。2026-11-22 实测：完整门禁单次 230–237s；2026-11-24 的 13 个 rev 中在多数 rev 重复跑完整门禁，白耗约 30–40 分钟；2026-12-24 retro 进一步把中间 rev 的全量 related 测试改为定向 `test:one`。

- **范围归属**：派发前写一份 `--scopes <json|file>`（可传内联 JSON 或 JSON 文件路径，形状见下），快照会生成 `## Scope ownership` 并拒绝同一文件归入多个 scope。省略 `--scopes` 时依次读取 `.review-diffs/scopes.json`、`.review-scopes.json`；都不存在时使用内置默认 scope 预设（按 `diff-viewer` / `changes-panel` / `telemetry` / `scripts` / `frontend` / `rust` / `repo` 兜底顺序归属，不要求空 scope）。显式传入 scope 时，**每个 review 文件都必须有 owner**；存在未归属文件时快照直接失败并给出 `dir/**` 建议；确有人工例外才用 `--allow-unowned`。每个文件只有一个 owner；其他 scope 只读上下文、不产出 finding。
  - **小 diff 合并**：同一 rev 内，若某个 scope 的 diff < 40 行且文件不与其它 scope 重叠，可把 2–3 个 scope 合并给同一审查代理；每个 scope 仍各自一份报告、结论独立。这样小修复不必按 scope 数线性增加代理。
  ```json
  {
    "browser-injection": ["adlo/crates/browser/src/**", "adlo/crates/browser/src/webview2_*.rs"],
    "downloads-lifecycle": ["adlo/src-tauri/src/commands/download_commands.rs"],
    "tooling-hooks": ["adlo/scripts/**", "adlo/frontend/scripts/**", ".husky/**"]
  }
  ```
  路径支持 `dir/**` 与 `*` 通配（`matchesScopePattern`），**按目录圈 scope**，不要逐文件枚举：修复轮新增的文件会漏归属，快照直接失败，白跑一次快照。改动根级钩子/配置（如 `.husky/pre-commit`）时必须把 `.husky/**` 纳入某个 scope；有未归属文件时快照会直接打印可粘贴的 `--scopes` JSON 片段。前端从 rev1 起把共享目录（如 `adlo/frontend/src/styles/**`、`adlo/frontend/src/app/components/settings/**`、`adlo/frontend/src/app/stores/**`）归入唯一 scope，避免修复轮改到共享文件时反复补归属。

- 仓库根：以主代理在提示词里给出的工作树为准。
- **scope 文件位置**：显式 `--scopes <file>` 请放在 `.review-diffs/` 之外（如 `$env:TEMP\opencode\scopes-<round>.json`）；`review-snapshot.mjs` 会拒绝指向 `outDir/scopes.json` 的显式 `--scopes`（该文件由快照自己维护，首轮落盘供后续 rev 自动复用）。省略 `--scopes` 时会按 `scopes.meta.json` 的会话归属复用本会话的 `scopes.json`。
- 快照目录：`.review-diffs/`；本轮清单：`manifest-<phase>-rev<N>.md`（由 `review-snapshot.mjs` 生成）。快照会临时 `git add -N` 未跟踪文件，并在退出时恢复索引；若手工生成快照，提交前自行 `git reset -- <untracked>`，否则 `lint-staged` 会拒绝 intent-to-add。
  - **目录消失降级**：若 `.review-diffs/` 在生成后消失（观察到的环境清理/同步现象），不要重复生成覆盖证据；改用 `node adlo/scripts/review-snapshot.mjs --phase <r1|r2> --rev <N> --out "$env:TEMP\opencode\review-diffs-<phase>-rev<N>"` 生成稳定快照，报告也写入同一目录，并在 `check-review-gate` / `archive-review-reports` 传 `--dir <该目录>`。在进度文件记录实际快照目录与现象。
  - **跨会话残留**：`.review-diffs/` 是 gitignored 且 P6 才删；起步有旧报告就先移走或用 `--out` 会话目录。门控/归档按最新 manifest 的 scope 过滤，但别依赖这层兜底。
  - **gitignored 读取**：`read`/`grep` 可能受 `.gitignore` 影响漏读快照/报告；定位用 `Get-ChildItem -LiteralPath <dir> -Force`，读取用 `pnpm --dir adlo run log:tail -- --file <abs> --tail <n>`（UTF-8 安全）。
- 快照文件命名：仓库相对路径中的 `/` 和 `.` 换成 `_`，后缀 `-<phase>-rev<N>.diff`（R1 / R2 各自一套 rev，互不覆盖）。
- **只看本轮 rev**，不要复用旧快照、不要看增量 diff。派发时读 `manifest-<phase>-rev<N>.md`；`check-review-gate` 只校验每个文件在本阶段的最新 rev，历史 rev 不参与新鲜度判断。**复审按 scope 增量派发**：快照会打印/写入手 `## Scope changes`——与上一 rev 逐字节相同的 scope 无需重派，沿用其最新零问题报告；有变化的 scope 才复审。rev1 没有可比基线，全部复审。
- **跨 scope 修复确认：** finding 修复位于其它 scope 归属文件、本 scope 最新 diff 未变时，主代理仍须在最新 rev 为该 scope 生成定向确认报告（`review-snapshot` 会把这类 unchanged scope 标为 `targeted confirmation required` 并打印创建命令）；否则门控仍读取旧的非零报告而阻断。
- 子代理禁止运行 `git diff/log/show`，禁止修改源码/配置；只允许写自己的报告文件。
- **自行启动的 dev server / 浏览器 / headless Chrome 必须在返回前终止**，使用临时端口与临时数据目录；报告需列出用过的端口并确认已关闭，禁止留下后台进程。
- 临时脚本、复算输出、重定向文件只能写到 `$env:TEMP` 或 `.review-diffs/tmp/`；禁止写进源码树（快照会拒绝纯数字等临时文件名）。
- 需要上下文时读取工作区源码（绝对路径）。
- **不运行测试套件**：不跑 `check:changed`、多文件/全量 vitest、`cargo test --workspace`。判断测试有效性用删除性推演：读用例 + 读实现，说明删掉修复后哪个断言会变红。只有「必须实跑才能判定」时才跑单个测试文件，并在报告里注明跑了哪个；最终门禁由主代理执行。
- `review-snapshot.mjs` 现在会为新增注释中的绝对断言生成 `claims-ack-<phase>-rev<N>.md`，并写出 `state-<phase>-rev<N>.json` 供下一 rev 的 `check:review:since -- --since-state ...` 使用；未逐条标 `[x]` 时快照命令以非零退出，先核对代码/测试再放行。
- `review-snapshot.mjs` 为新增/改名的 JS·TS 用例与 Rust `#[test]` / `#[tokio::test]` 函数生成 `tests-ack-<phase>-rev<N>.md`；每条写清「删掉哪行修复会变红」，未填满非零退出（`--allow-tests` 可放行）。默认 `--base`：工作区有未提交改动时自动按 `HEAD`（只审本轮差异，manifest 的 `base policy` 会注明；需含已提交分支改动时显式传 `--base merge-base`），干净工作区才走 merge-base。
  - **先跑回退验证再填 ack：**
    - 批量：`pnpm --dir adlo run review:red-proof -- --from-tests-ack <out>/tests-ack-<phase>-rev<N>.md [--record-ack]` 一次跑 ack 里全部新增/改名用例；加 `--record-ack` 会把实跑结果（隔离回退范围、退出码与失败断言）自动回填未勾选的 ack 行，已人工勾选的行保留原文，未变红/报错项仍留 `[ ]`。默认按同目录 manifest 的 scope ownership 回退该测试文件同 scope 内的同语言非测试源文件（JS/TS 排除 `*.test.*` / `__tests__/`；Rust 排除 `tests/*.rs` 集成测试；Rust 内联测试与生产代码同文件时需显式 `--revert-hunk`），base 取同目录 `state-<phase>-rev<N>.json` 的 `base`；失败或缺少归属时会在运行前给出明确错误。可用显式 `--revert <source-file>` / `--revert-hunk <file>:<hunk|start-end>` 覆盖全部用例的回退目标。
    - 单条：`--test <test-file> --revert <source-file> [--revert-hunk <file>:<hunk|start-end>] [--name <用例名子串>]` 在隔离临时副本里把选中文件/差异 hunk 回退到 `--base`（默认 `HEAD`）、跑单条前端 vitest / Node 测试 / Rust `cargo test`，要求失败（RED）；不改活工作树，并输出实际回退行范围。Rust 验收看 `test result: FAILED` + `N failed`，编译错误或 `no tests` 不算 RED。
    - 行为/UI 用例优先用定向 `test:mutation` 或单条 `--test ... --name` 写出精确的删改证据；批量 `--record-ack` 仅作兜底，加 `--concise-ack` 可把回退详情收敛为最多前 3 个路径 + 总数（默认仍保留完整范围）。
    - 把实际失败断言与回退行范围写进 ack（批量 `--record-ack` 可直接回填未勾选行）。只在口头上写「删掉 X 会红」但未实跑过回退的 ack 按不成立处理（审查代理可据删改推演反驳）。仅改标题、断言与正文未变的既有用例由 `isTitleOnlyRename` 自动标 `[x]` 并写「既有用例仅改名」，批量模式会跳过这类条目。
  - 参数化 `it.each` / `test.each`（含多行表）按模板标题收录，`%s` 等占位符在 red-proof `-t` 过滤中转为 `.*`；修复前工作树中间态回归无法用 base 回退复现时，ack 该行 evidence 写 `manual-red-proof：<删掉哪行 + 修复前实跑断言>`，批量脚本跳过它、审查代理逐条核对。
  - 中间 rev 的定向测试只跑触碰文件（`pnpm --dir adlo/frontend run test:one -- <files>`）；全量 related 测试留给零问题候选轮。
  - `--verbose` 可打印逐文件 diff 名；默认只打印摘要与 manifest/缺失 ack，完整清单在 manifest 中。

## 2. 规约来源（先读再判断）

- 仓库根 `AGENTS.md`、`adlo/AGENTS.md`
- `.agents/rules/`（按范围选读）：`review-judgements.md`（判断项必读）、`dev-rules.md`、`mandatory-testing.md`、`quality-gates.md`、`phase-boundary.md`、`hint-color-usage.md`、`rust-patterns.md`、`shell-encoding.md`
- `docs/development/project-engineering-constraints.md`
- `docs/design-system/`（UI 变更）
- Tauri capability / internals 事实：`docs/knowledge-base/tauri-backend/tauri-capability-window-webview-remote.md`（改链接、ACL、`__TAURI_INTERNALS__` 相关注释前先核对）
- `GLOSSARY.md`、`CONTEXT.md`
- 需求真源：进度文件 `docs/root-cause-to-close/YYYY-MM/progress-*.md`、Matt 流程的 spec / issue / 工单（`docs/agents/issue-tracker.md`）、相关 ADR。
- 工具：审查「关于 → 第三方声明」数据时，用 `pnpm --dir adlo run notices:inspect`（`-- --package <name>` 看单包明细）复算重复正文 / 未覆盖 id / 来源分布，不要自写复算脚本。

**审查范围**：代码与其注释、i18n 文案、测试、配置。**不审文档**：`docs/**`（含 `docs/operations`、`docs/knowledge-base`、`docs/design-system`、`docs/root-cause-to-close`、`docs/superpowers`）、`.scratch/**`、issue 规格 / 工单正文、`GLOSSARY.md`、根与 `adlo` 的治理/说明文档（`AGENTS.md`、`README.md`、`CONTRIBUTING.md`、`RULES.md`、`SKILLS.md`、`SECURITY.md` 等）、`.agents|.opencode|.trae/**` 规则与技能——这些由主代理在 P5 统一同步并逐项表态，快照默认也不生成它们的 diff。发现文档问题不要写进「需修复项」，可在「记录不修」注明留给 P5；代码注释/i18n 与实现不符仍必须报（属代码范围）。

仓库明文规约优先于下面的气味基线；气味基线只做启发式判断，工具已强制的不重复列出。

## 3. 气味基线（Fowler ch.3，启发式，非硬性违规）

- **Mysterious Name**：名称不揭示用途 → 重命名。
- **Duplicated Code**：同一逻辑形状出现在多个 hunk/文件 → 提取共享。
- **Feature Envy**：方法过度访问别的对象数据 → 移到数据所在处。
- **Data Clumps**：多个字段/参数总是结伴出现 → 合成一个类型。
- **Primitive Obsession**：原始类型/字符串承担领域概念 → 建小类型。
- **Repeated Switches**：同一类型上的 switch/if 级联反复出现 → 多态或共享映射。
- **Shotgun Surgery**：一个逻辑变更要散改多文件 → 聚合。
- **Divergent Change**：一个文件因多个不相关原因被改 → 拆分。
- **Speculative Generality**：为不存在的需求加抽象/参数/钩子 → 删除。
- **Message Chains**：长链 `a.b().c().d()` → 隐藏在一层方法后。
- **Middle Man**：只做转发的类/函数 → 去掉，直接调用。
- **Refused Bequest**：子类忽略/覆盖大部分继承 → 改用组合。

## 4. 本仓库专项检查

- 未发布产品：禁止数据格式兼容 / 旧版本迁移分支、兼容注释、双格式解析器；外部格式（OS `NO_PROXY`、npm 包名）属外部契约。
- **守卫优先行为测试**：能用导出的纯函数或公共入口行为测试锁住的契约，优先写行为测试；确需检查源码结构时用 AST/类型级断言，不写跨全文源码正则，并确认删掉修复后用例变红。
- `Option<T>` / `T | null`：区分 `None`、空值、真实值，并有测试。
- 双端一致：Tauri 与浏览器 mock 行为一致；新增 IPC 同步四端桥接。
- i18n：不得硬编码展示文本；语言切换必须有稳定 fallback。
- 切换按钮 a11y：名称随状态变化时不得再加 `aria-pressed`/`aria-expanded`；使用状态属性时名称必须恒定——两者只能取其一。
- 颜色：不得擅自用蓝色（`--accent` 系）作提示/填充色。
- 分层：低层 crate 不依赖高层；WebView 不直接触达系统能力。
- 未发布阶段：不要保留「仅为旧导入路径」的兼容层或无调用方的 `pub` 包装。
- **依赖既有行为**：若本轮实现依赖某条既有行为，而上游 ADR 对该行为有明文决定，必须核对该 ADR 与代码是否一致（不限于本轮 diff 行）。
- **跨 IPC 错误哨兵**：Tauri 命令 `Err(CommandError)` 经 `AppError` 的 Display 会带前缀（如 `Internal error: downloads_active`），且 `invoke` reject 的是普通对象而非 `Error`。消费者用 `===` 比对裸哨兵在真实链路永不命中：必须从 plain-object rejection 显式取 `.message` 并用 `includes` 匹配；仅当前端自己生成的 message（如 `REFRESH_FAILED`）可用严格相等。
- **复用记录开新一轮**：DB 记录被 reset 复用为新一次尝试时，所有被下游当作查找键的字段（url / file_path / tab id 等）必须一并刷新，否则按旧键查找的完成事件、原生 operation 与缓存会失配。
- **跨域 iframe / DevTools 隔离**：凡为规避 React DevTools 遍历跨域/opaque-origin iframe `contentWindow` 而改用 closed shadow DOM host，回归测试必须断言 host 存在、`shadowRoot ?? __adlShadowRoot` 内含目标 iframe、light DOM 无直系 iframe（`querySelector('.host iframe') === null`）；删除 shadow 包装后测试必须变红。参考 `docs/knowledge-base/browser/webview-embed/safe-iframe-shadow-dom-fix-2026-06-17.md`。

### 4.1 异步状态变更专项（R1 必查）

凡 diff 涉及 `await`、保存/写盘、缓存或受控编辑器，逐条核对：

- 每个 `await` 落定后是否重新读取决定分支的状态（草稿、选中路径/工作区、当前上下文）；不得用 await 前的快照写回。
- 失败路径与「外部内容」路径是否会把不可信内容写入之后被当作可信基线的缓存。
- 受控输入是否可能被 store 基线更新反向覆盖；识别同时充当「持久值 + 编辑值」的字段。
- 同一资源的并发写是否有串行/代际守卫；旧响应是否可能晚到落地并清掉新状态。
- 失败是否只中止目标操作，而不是全局阻塞所有文件/入口。
- **一次性初始化守卫**（`initializedRef` 等）：是否按领域键（workspace / chart / tab）作用域化，或能证明 effect 自身收敛（写入后判据立即为假）；全局布尔守卫会把「第一次不巧」固化成永久缺省（2026-11-26 实证：默认时间范围只写首个 workspace，三个图表的时间范围控件消失）。

### 4.2 Session-keyed 容器生命周期专项（R1 必查）

凡 diff 新增或修改按 session/key 分桶的 `Map`/`Set`/buffer/timer，逐条核对：

- create/acquire、rekey/rename、release/detach、drop/dispose、miss/error、teardown 路径是否都清理或转移该 key 的状态；新增容器必须与同文件既有容器（如 `pendingOutput`、`writeBuffers`）保持同等生命周期覆盖。
- 异步 flush buffer（rAF/microtask/timer）必须有上限与明确溢出策略；rekey 前同步落地或安全转移待 flush 数据，避免旧 key 回调 no-op 导致静默丢失。

### 4.3 托管运行时 / reconcile 专项（R1 必查，判断项）

涉及宿主管理的 CLI/runtime（env/home 重定向、shim/wrapper、live 路径导入、版本对账）时，逐条核对：

- **real-home 缺失兜底**：设置 `HOME` / `XDG_CONFIG_HOME` / `OPENCODE_TEST_HOME` 等重定向时，若无法解析真实 home，必须有显式兜底（例如回退到受管目录并告警），不能静默跳过设置——否则下游工具会回退到不可控默认位置。
- **reconcile 元数据不一致不可静默**：导入/对账时若 selected/installed/live 指纹元数据不一致或缺失，不能直接 `return` 假装无事；应按可证明的状态分支处理（导入、告警、或明确失败），并只在能确认旧版本目录确实存在时删除旧版本。

## 5. 每轮必查的强制项（R1/R2 通用）

**R1 双轴（源自 `code-review`）：** 同时按 **Spec**（对照需求真源：缺失 / 部分实现、未要求的行为 / 范围蔓延、实现错位）与 **Standards**（明文规约 + 气味基线 + 本仓专项 + 判断项）审查，分开汇报、不互相抵消；每个 finding 在 `新增发现` 标注 `轴：Standards / Spec`，硬违规与判断项分开。

- **注释与实现漂移**：diff 里每个被改动函数/组件，其相邻注释都要与最终行为对照；注释承诺得比实现多，按需修复项处理（不是风格问题）。
- **用户推翻旧决策**：用户中途改变的交互/策略若未同步对应代码、代码注释或 i18n，按 medium 报；ADR / GLOSSARY 漂移不在 P4 范围，写进「记录不修」并注明 P5（见下方 2.1）。

1. **测试有效性**：对每个修复项问「删掉该修复，测试会变红吗？」不能变红的用例不算回归保护。回归用例必须从公共入口进入；禁止把 `as unknown as` 调私有方法/读内部字段作为唯一断言，也禁止“缓冲在旧 key、断言新 key”这类空断言。**以运行时值（文件名/扩展名/ID）为键查对象字面量时必须走自有属性（`Object.hasOwn`），并有用例覆盖 `constructor` / `__proto__`**——第三方库内部同样会沿原型链索引，必要时在调用前拦截（2026-11-14 实证：`a.constructor` 取到 `Object` 构造函数直接炸渲染）。
2. **持久化元数据原子性**：新增/修改落盘元数据（标记、指针、选中记录）是否与它描述的内容同一次原子落位？失败路径会不会留下半成品且被后续静默错用？
   2.1 **ADR/决策与代码漂移（P5 台账，不进需修复项）**：本轮若改动了某条 ADR 明文记载的产品/实现决策（如「判重只在目标容器内」「用户可选允许重复」等），R1/R2 发现代码与 ADR/GLOSSARY 不一致时写进「记录不修」并注明 P5（可附 2026-11-10 实证：ADR 0017 #6 直到用户手动触发 domain-modeling 才被发现）；不要跨收尾搁置，P5 必须用 `domain-modeling` 更新定义 / ADR。代码注释 / i18n 与实现不符仍属代码范围。
3. **多来源/多腿部分失败**：一条来源失败而其它成功时，是否被当成完整结果？`latest/available` 是否会误报「已是最新」？预发布/未知标记是否如实。
4. **代码注释/i18n 与实现一致性**：只核对代码注释与 i18n 文案；进度文件与设计文档的事实漂移不在 R1/R2 范围（P5 修正），不要据此判「需修复」。不要把手工验证写成自动化测试。
5. **领域术语**：R1/R2 只查代码注释 / i18n 是否使用 `_Avoid_` 词（`check:glossary` 覆盖 i18n 与 `docs/operations`、`docs/architecture`，代码注释需人工核对）；ADR/CONTEXT 新引入的领域术语是否登记 `GLOSSARY.md` 属 P5 核对项，写「记录不修」留 P5。
6. **Rust 导出**：新增 `pub` 是否真有跨 crate 消费方？lib 内部辅助默认 `pub(crate)`；仅测试调用的包装应删除或降级。
   6.1 **Cargo feature/依赖的隐式类型依赖**：建议删除 Cargo feature 或依赖前，先确认被调用 API 的**参数/返回类型**是否来自该 feature（如 `RegCreateKeyExW` 的 `SECURITY_ATTRIBUTES` 来自 `Win32_Security`）。**宏与构建脚本生成的引用同样不可用文本零引用判死**（`#[implement]` 展开引用 `windows_core::`、`generate_context!` 等；2026-11-26 实测按“零引用”删 `windows-core` 直接编译失败）。无法确认就写进「记录不修」，或要求删除后以 `cargo clippy`/`cargo check` 编译通过为准。
7. **UI/主题真实渲染**：本轮若有 CSS/主题改动，主代理必须附真实浏览器/WebView 的 `getComputedStyle` 证据（至少当前主题；涉及亮暗 token 时两套都读）。仅有 CSS 文本断言、截图或肉眼判断，视为未验证级联，记为需修复。证据用 `node adlo/scripts/ui-probe.mjs --url <预览地址> --selector <css> --props <计算属性>` 采集（Edge/Chrome CDP，无新依赖；先启动 `dev:preview`），不要为取样式占用 Review 面板。拖拽/按下/键盘焦点这类没有真实指针入口的状态用 `--force-pseudo '<选择器>=hover,active'`（可重复），读 `::before` / `::after` 时再配 `--pseudo`；探针退出前自动恢复强制状态。不要为一次取证手写临时 CDP 客户端。
8. **注释与文案必须与最终代码逐句相符**：新增/修改的注释或 i18n 文案若含绝对断言（必然 / 总是 / 永远 / 不会 / 不可达 / 唯一 / 所有…都 / 全部…都 / 都会 / 一律），必须能由代码或测试证明，否则要求降级措辞；不许把「意图」写成「事实」。同时回扫本轮被取代的旧流程术语（例如「按需登记」「所有可见列表」）是否仍留在注释/文档里。**可枚举清单不复述**：注释里不写「三种构建方式 / 四项检查」这类清单，改为指向定义处（`见 helper.tsx`）——清单会随实现漂移。本仓实测：注释漂移占满了 R1/R2 后半场（3 轮完整审查 + 5 次定向复核全在核注释/文案/计数）。
9. **测试标题/注释必须与断言一致**：用例名承诺的行为至少有一个会失败的断言；标题写「A 与 B」而只断言 A、写「recovers / 同名 / 删除」却无对应断言，均按「失效文案」记为需修复。删除性推演时先看标题承诺，再看断言是否真能变红。
10. **IPC/JSON 响应字段的读取方**：新增/保留的 serde / TS interface / mock 字段若无读取点，按死代码处理；仅用于排障的字段需在契约注释说明并确实被消费。**例外（镜像契约）**：TS 类型直镜像 Rust serde 形状时，字段可无前端读取点，注释写明即可；前端自造、响应里没有的字段不在此列。
11. **R2 CSS 清理一次核完整声明块**：R2 清理无生产者 CSS 声明 / 过渡 / 动画时，逐条检查**同一规则与同一 `transition` / `animation` 声明列表的全部项**（及相邻的 no-op 默认值），一次性报全；避免按属性分轮次发现（2026-12-17 实测同一地址框 `transition` 先报 `opacity`、下一轮再报 `flex-basis` / `border-color`，多耗 2 轮快照/复审与最终 UI 复验）。纯 CSS 改动且 diff 无 Rust 变更时，审查轮次可保留已跑 dev 实例用 Vite HMR 复验，仅 cargo/clippy 需要时再 `dev:stop`。
12. **R2 React 接线可达性一次核完整链**：对改动文件里新增/保留的 callback、组件 props、hook 返回字段、effect 与 state，核对它们有生产入口 / 触发点（grep 调用点或 JSX 绑定；仅被导出、被另一个 hook 转发或被测试引用不算消费）。菜单 / 浮层 / 弹窗的状态要找到置 `open: true` 的调用方；删掉入口或调用方后，同轮检查由它服务的 handler / effect 是否仍被另一入口覆盖（重复的外部点击 / 关闭 effect 属冗余守卫）。发现某类死路径时同轮横扫同构路径（例如 terminal ↔ browser 的第二套右键菜单），避免逐 rev 发现（2026-12-20 实证：terminal-ui rev1、browser-ui rev2、browser-ui rev3 连耗三轮快照与复审）。
13. **清理链一次查全（R2 必查）**：删除协议字段/事件/分支或无消费者方法时，同轮核对 producer、consumer、re-export、mock、测试、相邻注释与错误帧契约；只写不读字段按死代码处理。简化错误分支时必须保持线上 `kind`/字段契约（如 `kind:"error"` 与现有处理方一致），并为该错误路径补协议测试。
14. **渲染层坐标变换完整性**：插入或移除列 / 行（IME 预编辑、缩进、列变换等）时，同一行所有消费列坐标的绘制层（背景 run、文本 run、预打包、选区、搜索高亮、行选区叠加）必须共用同一映射并同步裁剪；同时覆盖 WebGL2 与 Canvas2D 两条路径，以及行尾溢出裁剪与预打包路径。只移动单元格数组而漏掉同行叠加层，按正确性问题报。

- **P5 台账可机检**：报告里留给 P5 的文档同步项统一写成独占行 `- P5 台账：<文件/事实> → <修法>`（放在「记录不修」）。`check-review-gate.mjs --phase exit` 会从最新 R1/R2 报告抽取这些条目；只要存在条目，进度文件 `## P5 待办台账` 表就必须至少有一行数据，否则 P4 exit 被阻断（2026-12-26 实证：交接时进度表为空，P5 需靠全仓 grep 重建影响面）。

## 6. 报告契约

**报告前缀由当前阶段决定，不由审查内容决定**：针对 R1 finding 的定向确认仍写 `<scope>-r1-rev<N>-report.md`；只有 `check-review-gate.mjs --phase r2` 通过后，才写 `<scope>-r2-rev<N>-report.md`。把 R1 复核写成 r2 会让门控继续读到 R1 非零（2026-11-22 实测：多花一轮三份确认）。

写入主代理指定的 `.review-diffs/<scope>-r1-rev<N>-report.md`（R2 用 `<scope>-r2-rev<N>-report.md`）。**派发前**主代理先用 `pnpm --dir adlo run review:report -- create <path> --scope <scope> --phase <r1|r2> --rev <N>` 建好骨架，子代理只在骨架上填空——手写整份报告极易踩结论行格式。骨架的结论行是 `- 需修复项：未填写`，**它不会通过 `review-report -- check` 或门控**；填完 0 或实际发现数才算完成。报告必须包含：

```
## 范围
## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）
## 新增发现
### F1 [severity: critical|high|medium|low] [category: 正确性|设计|副作用|安全|预存|优化|死代码|日志|文档]
- 轴：Standards / Spec
- 位置：file:line
- 描述：
- 证据：
- 建议修复：
## 结论
- 需修复项：N
- critical/high/medium/low：各 N
```

**结论行是机械契约**（`review-report.mjs` 只认行首、可带列表符的「需修复项：」行）：该行独占一行，数值后可带括号说明（如 `- 需修复项：2（critical 1 / medium 1）`），严重度计数也可另起一行。全文只允许出现一处这样的结论行——句中复述历史结论（如「上一轮结论是零」）不算，但第二个以「需修复项：」开头的行会被判 `multiple conclusion lines`。

「需修复」= critical/high/medium，或会改变行为/事实的 low（错误注释、失效引用、错误文案）。纯风格、可选优化、已记录理由的保留项不算。**文档类 low（`docs/**`、治理文档、`.agents|.opencode|.trae` 中的事实/措辞/测试标题）不在 R1/R2 范围：不要写进主表，放「记录不修」并注明 P5 处理。**

**降噪约定：**

- 主表只列「需修复」项；可选/风格/记录不修项统一放在「记录不修」一节，一行一条，不进入主表。
- **跨 scope 的代码事实漂移照常报 finding**：代码注释 / i18n 与实现不符时，即使目标文件不在本 scope 归属内，也要写进主表交主代理修；只在「记录不修」注明会漏修（2026-12-13 实测多花一个 rev 快照 + 复审）。
- 每个 scope 的 low 最多 3 条；超过时合并为一条概括，细节放报告末尾，避免淹没高价值发现。
- **复审收敛（rev≥2）**：主表只收「上一轮主表 finding 未关闭」与「本次修复引入的回归 / 契约错误」；更早的 pre-existing low 若属于**死代码 / 无效守卫 / 失效注释**，先核实零引用/无生产者/未被本次改动掩盖，再记录并修复（用户 2026-11-30 决定，不再只记录）；纯风格与可选优化仍放「记录不修」。
- **同一 rev 批量修低危项**：R1/R2 的多条 low 在同一轮一次修完，下一轮只对已修项做定向复核；禁止一项一个 rev（2026-11-22 实测：R2 的注释/测试锁类 low 分散修导致 rev2→rev6 五个快照）。若某轮唯一 finding 仅是注释措辞/清理，先在当前修复轮把同域其余 low 一次改完；下一 rev 仅做该增量的定向复核，不再跑完整门禁（2026-12-26 实测：单行注释仍触发完整 rev 快照/复审）。

返回消息只给：报告路径 + ≤5 行摘要 + 「需修复项：N」。主代理收到后必须先运行 `pnpm --dir adlo run review:report -- check <报告路径>`，确认文件实际存在、必要章节齐全、结论行合法，再运行 `check-review-gate`；子代理的口头“已写入”不算物证。门控自己也会复核最新轮报告的章节结构（缺章节直接判失败），这里先跑一次是为了让返工发生在派发下一轮之前。

## 7. 不修理由

误报、过期快照、用户特殊设计、合理边界校验可以「不修」，但必须：写清验证过程与理由；由主代理转写进进度文件；下一轮派发时把理由粘给子代理，允许其异议。主代理接收反馈按 SKILL §4d（源自 `receiving-code-review`）：先验证再决定；不明确项先澄清，不盲目照做，不表演式认同；有据 pushback 写清技术理由与证据。
