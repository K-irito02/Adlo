## 范围

- scope：browser
- phase：r2
- rev：2
- owner 文件：manifest `## Scope ownership` 下 browser 24 个文件；其余 scope 只读上下文、不产出 finding。
- 本轮变更：仅 `adlo/frontend/src/app/features/browser/useBrowserPanelHandlers.ts` 与 `adlo/frontend/src/app/stores/actions/__tests__/dshActions.test.ts` 两个 owner 文件在 rev1→rev2 有改动（其余 browser owner 文件快照 diff 逐字节相同）。
- 仅读 r2 rev2 快照与工作区源码；未运行 `git diff/log/show`，未修改源码/配置，未运行测试套件或门禁。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（移除无调用方的 `browserSetLocation` / `clampPanelActiveTab` mock 字段）：已关闭。`dshActions.test.ts:8-81` 的 `DshTestStore` 与 `makeStore()`（`:122-137` 附近）已不再声明/实现这两个字段；全前端检索确认 `dshActions.test.ts` 中二者零引用，`dshActions.ts` 生产代码亦零引用（仅 `tabHosting.ts` / `browserTabsSlice.ts` 等真实实现与其他测试使用），删除不影响任何用例。
- F2（`useBrowserPanelHandlers` 内层注释涵盖着陆页调用面）：已关闭。`useBrowserPanelHandlers.ts:57` 已改为「显式导航入口（书签/历史树点击、面板着陆页快捷站点/本地端口）」，与当前调用面一致：`handleLandingOpenUrl` 由 `handleOpenTabFromTree`（`:101,109`）与 `BrowserIframeStack.tsx:69` 的 `BrowserLandingPage onOpenUrl`（经 `BrowserPanel.tsx:234,536,583` 与 `BrowserPanelActionsContext.ts:47` 透传）共用；`BrowserLandingPage.tsx:109-151` 仅由快捷站点/本地端口触发并已先解析真实入口后回调。

## 新增发现

- 无。本轮两处改动分别为删除死 mock 字段与修正注释文案，均未引入回归：`handleLandingOpenUrl` 导出字段、重命名引用（`:26,55,138`）与调用方/测试一致；注释无新增绝对断言或旧流程术语残留。

## 记录不修

- 无（未运行测试；两处改动为纯注释与死字段删除，按删除性推演无需实跑用例即可判定）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0/0/0/0
