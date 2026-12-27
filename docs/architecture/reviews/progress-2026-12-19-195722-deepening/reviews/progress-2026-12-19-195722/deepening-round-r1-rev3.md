## 范围

- scope：deepening-round（`adlo/**`、`.husky/**`；固定点 `b2fe22cbb5dad57869b9f33add3ce01c7faad7af`）
- phase：r1
- rev：3（R1 三轮：rev1 全量 14 提交 / 59 文件 → rev2 复审 `d6ec5418f..35a6a2f43` 修复提交 → rev3 复审 `35a6a2f43..87af3a82a`）
- 快照：`.review-diffs/manifest-r1-rev3.md`（62 files / 54 reviewed，docs 8 个留 P5）；两轴各自独立、全新上下文并行派发，只读源码；findings：`.review-diffs/standards-r1-rev{1,2,3}-findings.md`、`.review-diffs/spec-r1-rev{1,2,3}-findings.md`。
- 候选映射：01 `54ef4d87b`；02 `bd933f422`；03 `9e4c9e07d`；04 `fedd8cfd1`；05 `8ff3531b1`；06 `19fc90158`；07 `f9a671ada`；08 `89d326895`；09 `27c14620c`；10 `c5b6b9f06`；11 `582c0643c`；12 `f2601f6d4`；R1 修复 `d736d45c2`、`2588ec394`、`ebec300df`、`35a6a2f43`、`87af3a82a`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### Standards 轴

- rev1 F1（high，C1 rekey 在途计数闭包错键）— 已关闭：在途账本改为共享计数器对象随 `rekeySession` 转移，旧回调仍释放同一对象；新增 rekey 在途回调回归用例（`d736d45c2`）。
- rev1 F2（high，C1 headroom=0 仍同步溢出）— 已关闭：`spillBudget = min(buffered, overflowDelta, headroom)`，头寸耗尽不溢出并单次记录停发遥测（`d736d45c2`）；回归用例在 rev3 修正为真正触发溢出分支并断言 `onOverflow(sessionId, 0, 4 MiB)` 仅一次（`87af3a82a`）。
- rev1 F3（medium，C1 flushSync 抛错丢批次）— 已关闭：catch 中 `prepend + ensureScheduled`，补重试落地用例（`d736d45c2`）。
- rev1 F4（medium，C6 note_failure/update_favicon_data_uri 同步 SQLite 在 async 路径）— 已关闭：新增 `note_failure_async` / `update_favicon_data_uri_async`（`spawn_blocking`），四处调用点改 await + 非阻塞/语义测试（`35a6a2f43`）。
- rev1 F5（medium，C5 `download_redownload` 走 legacy 全局 gate）— 已关闭：改走 `serial_browser_cmd_for_tab`，删除 `serial_browser_cmd` 旧包装（`35a6a2f43`）。
- rev1 F6（low，新增无跨 crate 消费者的 `pub`）— 已关闭：storage 内部辅助降为 `pub(crate)` 并从 `pub use` 移除；`refresh_managed_bins_async` 私有化（`35a6a2f43`）。
- rev1 F7（low，两条测试标题缺少断言）— 已关闭：rekey WebGL 用例补 `enableWebgl(to)` 重新启用断言；modal_id 用例补同 modal_id + tracking 参数正向标题断言（`d736d45c2`、`2588ec394`）。
- rev1 F8（low，三处注释/投影漂移）— 已关闭：`onOverflow` 注释更新、清理守卫注释收窄、`apply_memory_projection` 改为删除胜出并补重叠键用例（`d736d45c2`、`35a6a2f43`）。
- rev2 F1（medium，headroom=0 用例未进入溢出分支）— 已关闭：入队改为 4 MiB 在满在途时触发内存阀，断言 writes 16 / backlog 增长 / `onOverflow(…, 0, …)` 仅一次 / 停发期间不重复遥测（`87af3a82a`）。
- rev2 F2（low，XtermTerminal 注释与用例标题仍用旧「残留键」措辞）— 已关闭：注释改为未知 id 不保留可见性状态，用例标题改为「不会写回不可见状态（未知 id 默认可见）」（`87af3a82a`）。
- rev3 复核：无新增可执行缺陷；可选 `mockRestore` 位置备注记入 standards-r1-rev3「记录不修」。
- 结论短语：`no actionable defects`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

### Spec 轴

- rev1 F1（high，C1 rekey 在途回调无法释放新会话头寸）— 已关闭：共享计数器对象随 rekey 转移 + 回归用例（`d736d45c2`）。
- rev1 F2（high，C1 headroom=0 仍超 4 MiB 同步溢出）— 已关闭：headroom 为硬上限、0 时仅入队与单次遥测；回归用例（`d736d45c2`、`87af3a82a`）。
- rev1 F3（medium，C1 flushSync 抛错丢批次）— 已关闭：回队 + 恢复调度 + 用例（`d736d45c2`）。
- rev1 F4（medium，C6 两方法仍在 async 路径同步 SQLite）— 已关闭：async offload 方法 + 4 个调用点 + 测试（`35a6a2f43`）。
- rev1 F5（medium，C2 可见性未真正进入池条目）— 已关闭：`PooledXterm.hostVisible` 持有状态，删除 `terminalHostVisibility.ts`，`setHostVisible` 仅写条目字段、未知 id 直接返回，测试迁移（`d736d45c2`）。
- rev1 F6（low，C9 detailed 模式非 opt-in）— 已关闭：`changedFiles` 默认恢复原 `--name-only --diff-filter=ACMR` 与 `{ tracked, untracked, files }` 形状，`{ detailed: true }` 由 `check:changed` 显式使用并喂 digest，测试更新（`ebec300df`）。
- rev2：无新增规格缺陷或回归（`spec-r1-rev2-findings.md` 0 项，`all 12 candidates meet their cards`）。
- rev3：增量仅测试与注释，无规格回归；12/12 候选仍满足候选卡与 Q1–Q7 / ADR-0021。
- 结论短语：`all 12 candidates meet their cards`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

## 新增发现

- 无新增可执行缺陷（rev3 复核通过）。
- 记录不修（optional，不阻塞收口）：`terminalWritePacer.ts` `rekeySession` 的 `existing && existing !== counter` 合并分支在当前唯一调用路径（目标为新 PTY，不会已有在途条目）不可达，保留并待后续触碰时简化；`git-scope` detailed 模式 `ACMRD` 不含 T/U、`resolveCssStyleLockTargets` 不匹配 `src/` 根下 CSS 锁、`useWebViewVisibility.ts` 运行时 tabId 索引未走 `Object.hasOwn`（id 由 `createUiId('browser')` 生成，不会命中原型键）；rev3 `mockRestore` 位置备注。均记入两轴 findings「记录不修」。

## 结论

- 需修复项：0
- critical：0
- high：0
- medium：0
- low：0
