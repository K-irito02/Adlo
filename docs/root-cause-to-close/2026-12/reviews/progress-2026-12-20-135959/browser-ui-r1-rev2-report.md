## 范围

- scope：browser-ui
- phase：r1
- rev：2
- 审查文件：manifest `r1 rev2` 归属 browser-ui 的 18 个浏览器/中心浏览器文件。与 rev1 逐文件对照，本 scope 仅 `BrowserNavigator.test.tsx` 与 `CenterBrowserView.test.tsx` 内容变化，其余 16 个文件快照与 rev1 逐字节一致；本轮聚焦上一轮 F1/F2 关闭与修复引入的回归。
- 约束遵守：只读源码/快照，未运行测试套件、未运行 git diff/log/show、未启动 dev server/浏览器（无端口占用），仅写入本报告文件。
- 双轴核对说明：
  - Spec：事项 1（`browserClearAllOpenTabs` 文案与 tooltip）、事项 2（侧栏删除入口移除、菜单项 + 分隔线/提示卡、确认后清空且保留目录结构、右侧与中心共用、旧透传链删除）、事项 3（`!` 提示卡去桌面版限定、桌面专属动作禁用保留）继续与需求真源一致，本轮修复未引入行为偏移。
  - Standards：两处修复均为测试回归保护补强；注释、i18n 文案与实现一致；无异步写回/会话容器/托管运行时/主题 CSS 变更。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium，测试有效性）：**已关闭**。
  - `BrowserNavigator.test.tsx:41-43` 恢复 `browserDeleteAllBookmarks: 'Delete all bookmarks'` mock（并加注释说明用途），`BrowserNavigator.test.tsx:208-216` 用 `it.each(['tree', 'list'])` 断言 `queryByRole('button', { name: 'Delete all bookmarks' })` 为 null 且 `New directory` 按钮仍在。
  - 删除性推演：若按原样恢复 `BrowserNavigator.tsx` 被删的侧栏按钮（`aria-label={t.browserDeleteAllBookmarks}`，见 rev2 diff 删除行），mock 值不再是 `undefined`，`queryByRole` 会命中按钮，`toBeNull()` 断言变红；tree/list 两例均失败。满足「删掉该修复，测试会变红」。
- F2（medium，测试有效性）：**已关闭**。
  - `CenterBrowserView.test.tsx:177-187` 新增 `computeCenterOverlayActive({ ...deleteAllBookmarksConfirmOpen: true, addressExpanded: false }) === true` 正向断言；`CenterBrowserView.test.tsx:480-510` 新增中心真实接线集成用例：点击「更多操作」→「删除全部书签」后断言确认框出现、`hostProbe.overlayActive === true`、清空动作未调用；确认后断言三个清空动作各调用一次、确认框关闭、`hostProbe.overlayActive === false`。
  - 删除性推演：删掉 `centerOverlay.ts:27` 的 `flags.deleteAllBookmarksConfirmOpen ||` 后，正向前向断言与集成用例打开确认框时的 `overlayActive` 断言均变红；若删掉或恒传 false `CenterBrowserView.tsx:179` 的传参，集成用例 `overlayActive === true` 断言变红（类型检查也会拦截缺参）。标题「先弹确认，确认后清空书签」与全部断言一一对应。

## 新增发现

- 无。

## 记录不修

- `CenterBrowserView.test.tsx:480-510` 新集成用例在 store 上替换三个书签清空 action（`browserClearAllFolderBookmarks` / `browserClearAllWorkspaceBookmarks` / `browserRemoveOrphanedBookmarks`），`afterEach`（同文件 133-151 行）未还原；已核实同文件其后用例（512-690 行）均不调用这三个 action，且 Vitest 默认按文件隔离，当前无行为影响。属可选测试卫生整理（可用 `try/finally` 还原），非死代码/无效守卫/失效注释，沿用上轮记录不修。
- `BrowserPanel.tsx` 右侧面板的「菜单项 → 确认框 → 清空」接线仍无独立组件级集成测试；共享 hook/对话框单测 + 中心真实接线已覆盖同源实现，属可选补充，沿用上轮记录不修。
- `useBrowserPanelMenuItems.test.tsx` 未断言 `delete-all-bookmarks` 项紧跟分隔线且位于末尾；属可选更严格断言，沿用上轮记录不修。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
