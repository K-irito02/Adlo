## 范围

- scope：frontend-center
- phase：r1
- rev：2
- 审查文件（13）：`adlo/frontend/src/app/features/center/**`（CenterBrowserView.tsx、CenterEntryPage.tsx、CenterReturnEntryButton.tsx/.css、CenterTerminalView.tsx/.css、3 个 __tests__ 用例）、`adlo/frontend/src/app/icons/{actions.tsx,index.ts}`、`adlo/frontend/src/app/regions/CenterPane.tsx`、`adlo/frontend/src/styles/center-return-entry.test.ts`。
- 对照真源：`docs/root-cause-to-close/2026-12/progress-2026-12-28-074347.md` 事项 1（Q1/Q2）与事项 2（Q3/Q4 与 P3 第 3 轮徽章形式）；只读上下文：`styles/components/settings.css`、`styles/themes.css`。
- 本轮增量：仅 `adlo/frontend/src/styles/center-return-entry.test.ts` 的 compact neutral 徽章断言随 F2 从 `--pastel-neutral-*` 改为专用 `--status-badge-neutral-*`；其余 12 个归属文件的 diff 与 rev1 逐字节相同，沿用 rev1 已完成的核查。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上轮（rev1）结论为需修复项 0，无未关闭 finding；本轮复核仍成立。
- rev2 增量核对：`center-return-entry.test.ts` 第 4 条用例断言 `.adl-settings-status--compact.adl-settings-status--neutral` 的 `background: var(--status-badge-neutral-bg)` 与 `--adl-row-label-color: var(--status-badge-neutral-fg)`，与 `styles/components/settings.css:460-463` 实际规则逐字一致；两 token 在 `styles/themes.css` 亮色（206-207：`#d8d7d3` / `#444444`）与暗色（556-557：`#3a3a3a` / `#d0d0d0`）均已定义，成功徽章断言 `--status-badge-success-bg` 也仍与实现一致。删掉修复（改回 `--pastel-neutral-*`）该断言会变红，回归保护有效；未引入契约漂移或回归。

## 新增发现

- 无。

### 核查记录（双轴）

- 轴：Spec — 事项 1 Q1/Q2 与事项 2 Q3/Q4 的落地与 rev1 一致：返回入口按钮样式 E（`IconArrowLeft` + 「入口页」短标签，原生 `title`/`aria-label="返回入口页"`，透明无底色、保留描边胶囊）只挂在终端选择器与中心空白新标签页，共享 `BrowserLandingPage` 未引入；点击经 `centerReturnToEntry` 就地转 launcher，空白浏览器标签补 `browserPool.destroyTab`。入口页重启按钮为 `IconPower` 幽灵图标（32×32、透明、原生 `title`/`aria-label="重启"`），点击先守卫再仅调用 `openDshRestartConfirm()`，不直接调 `restart` 桥。本轮增量仅测试断言 token 名同步到最终实现（F2 后的 compact neutral 专用色板），符合需求真源，无范围蔓延或实现错位。
- 轴：Standards — 注释与实现逐句一致（`CenterReturnEntryButton.tsx` 头注释、`icons/actions.tsx` 的 `IconPower` 注释、CSS 注释），无绝对断言漂移；i18n 无硬编码文本；无蓝色/`--accent` 提示色；无未发布期兼容分支；测试从公共入口/公共样式规则断言，未用 `as unknown as`；`IconPower` 被 `icons/index.ts` 导出并由 `CenterEntryPage` 消费，无死导出。异步状态方面 `CenterReturnEntryButton` 点击同步读最新 store 状态，重启入口 `await` 后经 `openDshRestartConfirm()` 重读 store busy 状态，无旧快照写回。`CenterEntryPage.tsx` 的 `isDshBusySnap` 同步快照与 `openDshRestartConfirm` 的 store 双重检查属合理守卫，不构成冗余缺陷。

## 记录不修

- 可选清理（low，风格/死防御，不计入）：`CenterReturnEntryButton.tsx:30` 的 `if (!centerTabId) return;` 对必填 `string` prop 的冗余守卫；保留无行为风险。
- 可选整理（low，风格，不计入）：`styles/center-return-entry.test.ts` 第 4 条用例断言的是 DSH 设置徽章 CSS（`dsh-settings.css` / `settings.css`，属 frontend-dsh scope），与本文件其余返回入口按钮断言不同域；属跨 scope 断言耦合，非行为缺陷。
- 可选（low，不计入）：`CenterEntryPage.test.tsx:13` 顶部注释「新建入口页只渲染三入口」与新增用例断言 4 个按钮并存时易被误读，可补充措辞。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
