## 范围

- scope：frontend-center
- phase：r2
- rev：2
- 审查对象：`adlo/frontend/src/app/features/center/**`、`adlo/frontend/src/app/regions/CenterPane.tsx`、`adlo/frontend/src/app/icons/**`、`adlo/frontend/src/styles/center-return-entry.test.ts`（按 `.review-diffs/manifest-r2-rev2.md` 归属；其他 scope 文件仅只读上下文）。
- R2 重点：上轮 F1–F3 关闭验证、本轮修复是否引入回归/契约错误、死代码与生产接线可达性。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（`CenterReturnEntryButton.tsx` 不可达守卫）：已关闭。当前 `CenterReturnEntryButton.tsx:23-30` 的 `handleClick` 已删除 `if (!centerTabId) return;`，直接以必填 `centerTabId` 调用 `centerReturnToEntry(centerTabId)`，无行为变化且无残留注释。
- F2（`CenterEntryPage.test.tsx` 未使用夹具键）：已关闭。`CenterEntryPage.test.tsx:34-35` 的 `centerReturnEntryLabel` / `centerReturnEntryTitle` 现由新增的 `CenterPane` 用例实际消费：第 494 行按 `name: '返回入口页'` 查询按钮（消费 `centerReturnEntryTitle` 作为 `aria-label`），第 496 行断言 `textContent` 含 `'入口页'`（消费 `centerReturnEntryLabel`）；夹具键不再是死数据。
- F3（`CenterPane` 公共入口接线覆盖）：已关闭。`CenterEntryPage.test.tsx:465-510` 新增用例通过真实 store 设置 `centerTabs=[{ id:'c1', kind:'browser', refId:'b1' }]` + 空白浏览器标签后渲染 `<CenterPane />`，断言按钮存在且 `title`/文本正确；点击后断言 `centerTabs` 就地变 `launcher`（id 仍为 `c1`、`refId: null`）、`centerActiveTabId === 'c1'`、`browserTabs` 清空、`browserTabsById.b1` 移除且 `browserPool.destroyTab('b1')` 被调用。删除 `CenterPane.tsx:54` 的 `centerTabId={active.id}` 后 `CenterBrowserView.tsx:607` 的 `isEmptyUrl && centerTabId` 为假，按钮不渲染，第 494 行 `getByRole` 抛错变红（与主代理 test:mutation 结论一致）。

## 新增发现

- 无。本轮修复仅删除冗余守卫并新增公共入口回归用例（`CenterReturnEntryButton.tsx` 通过 `CenterPane.tsx:54` 唯一生产接线传入 `centerTabId`；`CenterTerminalView.tsx:173` 与 `CenterBrowserView.tsx:607` 挂载路径不变），未引入回归、契约错误或新的死代码/失效注释；`CenterReturnEntryButton.css` 的 `transition` 各项（`--transition-colors` 有 hover 颜色/边框变化，`transform` 有 `:active` 位移）均有生产者。

## 记录不修

- `CenterReturnEntryButton.tsx:27` 的 `browserPool.destroyTab(...).catch(console.warn)`：与既有中心标签条关闭路径同口径的错误诊断日志，保留不改。
- `center-return-entry.test.ts:81-90` 对 compact neutral / success 徽章的断言与 `settings-status-badge.test.ts` 局部重叠，属可接受的样式锁定；不改。
- 未发现本轮代码范围新增的 P5 文档漂移条目。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
