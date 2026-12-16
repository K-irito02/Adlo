## 范围

- scope：browser
- phase：r1
- rev：2
- owner 文件：manifest `## Scope ownership` 下 browser 24 个文件；仅复审本轮 rev2 快照及工作区源码。
- 未运行 `git diff/log/show`；未运行测试套件（未实跑任何测试，结论基于删除性推演与源码对照）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（BrowserLandingPage.tsx 旧注释）：已关闭。`BrowserLandingPage.tsx:24-29` 注释已改为三方当前契约（中心就地导航、面板遵循「在当前标签页打开」开关的就地/新建、缺省 `browserOpenTab` 新建面板标签），与 `CenterBrowserView.tsx:388-435`（只导航当前中心标签）及 `useBrowserPanelHandlers.ts:55-88`（`browserNavigateInPlace` 分支）一致；同文件 `handleOpenUrl` 旧注释（:113-115）也同步改为「中心就地导航当前标签 / 面板遵循开关就地或新建面板标签」，与 `openFallback`/`onOpenUrl` 实际分发一致。
- F2（CenterEntryPage 旧流程注释）：已关闭。`CenterEntryPage.tsx:18-19` 改为「以 center 归属直接新建…就地把入口页转为 browser，面板活动标签保持原值」，与 `handleOpenBrowser`（:80-88，直接 `browserOpenTab(..., 'center')` + `centerUpdateTab`，无 `browserSetLocation`/`clampPanelActiveTab`）一致；`CenterEntryPage.test.tsx:93-97` 已改注释（直接 center 创建、活动标签不再被重夹）；`:314-316` 标题/注释改为 `browserOpenTab` 返回空串的 `!newId` 守卫，与 mock 实现及断言相符。
- F3（事项 1 调用点回归保护）：已关闭。三处均补了可抓旧链路的断言并可按删除性推演变红：
  1. `openInCenter.test.tsx:24-40`：预置面板 p1/p2 并选中 p1 后调用 `openUrlInCenter`，断言 `browserActiveTabId === panel1`、新标签 center 归属且 URL 正确；恢复无 location 的旧链路（先建面板标签再 `centerShowBrowserTab`）会被 `clampPanelActiveTab` 夹回 p2，断言变红。
  2. `browserOpenNewWindowTab.test.ts:30-56`：预置面板 p1/p2 选中 p1 并以 center 标签为来源，断言目标 center 归属且 `browserActiveTabId === panelActiveId`；恢复 `browserTabsSlice.ts:192` 旧 `browserOpenTab(url)` + 事后 `centerShowBrowserTab` 后活动标签被改/重夹，断言变红。
  3. `dshActions.test.ts:502-519`（`openDsh` 新建分支补断言）与 `:765-783`（`restartDsh` 新建用例）：mock 的 `browserOpenTab` 已按 `location==='center'` 保持面板活动标签（:124-139），两用例分别断言新建/重建后 `browserActiveTabId` 保持原面板标签且重建标签 `location==='center'`；恢复 `dshActions.ts:342` 或 `:127` 的无 'center' 旧链路，mock 会把活动标签改为新标签，断言变红。

## 新增发现

- 无。本轮 6 个变更文件（BrowserLandingPage.tsx、CenterEntryPage.tsx、CenterEntryPage.test.tsx、openInCenter.test.tsx、browserOpenNewWindowTab.test.ts、dshActions.test.ts）仅改动注释与测试；mock 变更与真实 `browserOpenTab` 的 center/panel 归属语义一致，未引入回归或新契约错误。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0/0/0/0
