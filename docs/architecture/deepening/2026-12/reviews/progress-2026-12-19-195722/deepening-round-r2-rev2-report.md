## 范围

- scope：deepening-round（`adlo/**`、`.husky/**`；固定点 `b2fe22cbb5dad57869b9f33add3ce01c7faad7af`）
- phase：r2
- rev：2（R2 两轮：rev1 全量清理/冗余防御复审 19 提交 → rev2 复审 `87af3a82a..b8deb8c70` 的 2 个清理修复提交）
- 快照：`.review-diffs/manifest-r2-rev2.md`（62 files / 54 reviewed，docs 8 个留 P5）；两轴独立、全新上下文并行派发，只读源码；findings：`.review-diffs/standards-r2-rev{1,2}-findings.md`、`.review-diffs/spec-r2-rev{1,2}-findings.md`。
- R2 修复提交：`3ec48395c`（前端测试标题 / 注释与死分支清理）、`b8deb8c70`（Rust 站点元数据缓存可见性收窄）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### Standards 轴

- rev1 F1（low，文档：`XtermTerminal.resizeGuard.test.tsx:537` 旧「残留不可见键」措辞；`BrowserDefaultSettings.tsx:57` 注释「隐藏时不拉取」与 `refreshOnFocus` 隐藏仍 tick 矛盾）— 已关闭：用例标题改为「先 release 再卸载时不会写回不可见状态（未知 id 默认可见）」；注释收窄为「可见时每 1.5s 轮询，页面隐藏时停表；窗口 focus 仍立即刷新一次（隐藏时只刷新不重建计时器），恢复可见时立即刷新并重启轮询」（`3ec48395c`）。
- rev1 F2（low，设计：`SiteMetaCacheLimits` / `SITE_META_MAX_*` / `with_limits` 与 `SiteMetaCacheStore::upsert`/`remove` 无跨 crate 消费方）— 已关闭：常量 / `SiteMetaCacheLimits` / `with_limits` 改私有并更新注释为 `with_limits_and_clock`；`upsert` 改为 `#[cfg(test)] pub(crate)`，`remove` 改 `pub(crate)`；真正跨 crate 的 `open`/`get_all`/`clear`/`count` 与 `SiteMetaCacheEntry` 公开面保留（`b8deb8c70`）。
- rev1 F3（low，死代码：`rekeySession` 不可达 `existing` 合并分支）— 已关闭：删除合并分支，直接转移共享计数器对象（`3ec48395c`）。
- rev2 复核：无新增可执行缺陷；optional 项按 `standards-r2-rev2-findings.md`「记录不修」保留（`entry.hostVisible ?? true` 多余兜底、`makeTab` 未用 `active` 参数、`mockRestore` 位置、`ui-probe` `formatEvaluationError` 兼容重导出与重复用例等）。
- 结论短语：`no actionable defects`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

### Spec 轴

- rev1：无上一轮 Spec finding；12/12 候选满足候选卡与 Q1–Q7 / ADR-0021（`all 12 candidates meet their cards`），清理检查未发现旧兼容 / 残留旧路径 / 重复 wrapper / 误删承诺行为。
- rev2 复核 delta 5 文件：`XtermTerminal.resizeGuard.test.tsx` 标题与 `BrowserDefaultSettings.tsx` 注释对齐实现/断言（C2/C11 不变）；Rust 可见性收窄保持跨 crate 面（`preload`/测试用同 crate `remove`/`upsert`，C6 / ADR-0021 行为不变）；`terminalWritePacer.rekeySession` 删除死合并分支后共享在途计数器转移仍成立且由 `terminalXtermPool.test.ts:730-759` 覆盖（Q1 A / C1 不变）。
- 结论短语：`all 12 candidates meet their cards`；需修复项 0（critical 0 / high 0 / medium 0 / low 0）。

## 新增发现

- 无新增可执行缺陷（R2 两轮收口）。
- 记录不修（optional，理由）：`terminalXtermPool.ts` `entry.hostVisible ?? true` 为多余兜底（`hostVisible` 为必填 boolean）；`useBrowserPageMeta.test.ts` `makeTab` 的 `active` 参数无调用方传值；`terminalXtermPool.test.ts` `overflow.mockRestore()` 位于 try 末尾而非 finally；`ui-probe.mjs` 对 `formatEvaluationError` 的兼容重导出与 `ui-probe.test.mjs`/`cdp-client.test.mjs` 重复用例；`git-scope` detailed `ACMRD` 不含 T/U、`resolveCssStyleLockTargets` 不匹配 `src/` 根下 CSS 锁、`useWebViewVisibility` 运行时 tabId 索引未走 `Object.hasOwn`（id 生成器不会命中）以及 `browser.rs` 本地 `spawn_blocking_browser`/`spawn_blocking_command` 与通用 helper 的同类包装。以上不影响行为正确性，按低价值/未来触碰时简化保留。

## 结论

- 需修复项：0
- critical：0
- high：0
- medium：0
- low：0
