## 范围

- scope：frontend
- phase：r2
- rev：3
- 审查范围：`.review-diffs/manifest-r2-rev3.md` 归属 `frontend` 的本轮快照（r2 rev3）。只读核对工作树源码与 r2 rev2/rev3 快照哈希；对比确认本轮仅 `adlo/frontend/src/shared/overlayManager.ts` 有变化（5800 vs 5840 字节，其余 39 个 frontend 快照逐字节相同）。未修改源码/测试、未运行测试套件、未启动 dev server、未使用 git diff/log/show。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`overlayManager.ts:185` 残留 `|| el.matches(IGNORED_SUBTREE_SELECTOR)` 冗余守卫）：**已关闭**。r2 rev3 快照与工作树 `adlo/frontend/src/shared/overlayManager.ts:180-190` 显示该处已收敛为 `if (el.closest(IGNORED_SUBTREE_SELECTOR) !== null) { continue; }`，不再含 `matches` 冗余分支；行为等价（`Element.closest` 包含元素自身），与同文件 `isIgnoredSubtree`（163-166）、`targetEl?.closest`（177）、attributes 分支（203）写法一致，现有 `overlayManager.performance.test.ts` 断言不受影响。

## 新增发现

- 无。

## 记录不修

- 观察（非清理项，不列主表）：`overlayManager.ts:177` 仍为 `if (targetEl?.closest(this.selector) !== null)`，当 `targetEl` 为 null 时 `undefined !== null` 为 true（旧写法 `targetEl && ...` 为 false）；观察器挂在 `document.body` 子树且 `childList` 的 target 为 Element 或至少有 parentElement，实际路径难以触发。该行本轮未改动，维持 rev2 记录不修。
- 前轮记录不修的可选观察（`previewWorkspaceService/logging.ts` `now` 注入缝、`useBrowserPageMeta.ts` 与 store 订阅重叠、`XtermTerminal.tsx` 缓冲区 try/catch 重复）本轮未涉及改动，仍维持不修。
- 文档类（`docs/**`、进度文件）留给 P5 同步，不在 R2 主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
