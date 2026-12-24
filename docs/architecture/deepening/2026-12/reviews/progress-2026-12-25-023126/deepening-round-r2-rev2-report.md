## 范围

- scope：deepening-round（`adlo/**`；固定点 `e079272814ed8dea2d7e0bc4dc58131ee6e4b024`）
- phase：r2
- rev：2（R2 清理 / 冗余防御 delta 复审：只审 `77ddd5333` 的 3 个变化文件 `dev-instance.mjs`、`check-gate-composition.test.mjs`、`main.rs`；其余 17 个文件与 R2 rev1 逐字节相同，沿用 rev1 结论）
- 快照：`.review-diffs/manifest-r2-rev2.md`（20 reviewed / 7 docs excluded）；两轴各自独立、全新上下文并行派发，只读源码；findings：`.review-diffs/standards-r2-rev2-findings.md`、`.review-diffs/spec-r2-rev2-findings.md`。
- 候选映射：C1/B-20 `3b54e789b` + R1 `f51025e5e`；C2/B-06 `8db3137a7`；C3/B-05 `6ac875d02` + R1 `f51025e5e`；R2 fix `77ddd5333`。
- 已通过门禁：`check:round`（静态 + Rust fmt/clippy）；`node --test scripts/check-gate-composition.test.mjs scripts/dev-instance.test.mjs`（26 pass）；tests-ack-r2-rev2 已填（仅标题改名沿用条目）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### Standards 轴

- R2 rev1 F1（low，`dev-instance.mjs:12` 未使用的 `spawn` 导入）— 已关闭：当前为 `import { spawnSync } from "node:child_process";`，全文件 `spawn` 零引用，实际调用点仍为 `spawnSync`。
- R2 rev1 F2（low，`main.rs:85` 注释称 `tauri.conf.json` 共用同一来源）— 已关闭：改为「基础参数串收在 `webview2_args` 模块；子 WebView 复用该常量，`tauri.conf.json` 的 `additionalBrowserArgs` 由 `main_window_shares_webview_additional_args` 测试锁定与之逐字一致」，与实现相符。
- R2 rev1 F3（low，`check-gate-composition.test.mjs:367` 标题与断言不一致）— 已关闭：标题改为 `diff gates share the base parser (parseBaseArg/parseBaseCli) instead of local --base parsers`，与 `/parseBaseArg|parseBaseCli/` 和禁止本地 parser 断言一致；仅改标题、断言未变。
- rev2 复核：`no actionable defects`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

### Spec 轴

- R2 rev1 三条（均为 Standards 轴 low）— 已关闭（同上）。
- R1 已关闭项保持关闭：`main.rs:88` 仍先 `apply_startup_env` 再 `:90` `single_instance::boot`，顺序断言仍成立；C2 共享解析与断言未变；C3 探针行为与输出不变。
- rev2 复核：delta 仅涉及未用导入、注释措辞与用例标题，无行为变更、无清理缺口或用户可感知回归；`all 3 candidates meet their cards`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

## 新增发现

- 无新增可执行缺陷（两轴 rev2 复核通过）。
- 记录不修（optional，不阻塞收口）：R2 rev1 已记录的 optional 项（`browser_webview_setup.rs:51` 重导出按 Q2=A 保留、`args_for` 可见性、`probeInstancePorts` 非默认 `timeoutMs`、`readListenerPids` 边界归一、`dev-probe` 模块头注入点列表、`dev-status` 显式传默认值、R1 既有 optional 测试加固项、预存注释漂移）；C1 桌面本地 HTML 探针待用户 / 后续 e2e 实测；7 个 docs 文件留 P5。

## 结论

- 需修复项：0
- critical：0
- high：0
- medium：0
- low：0
