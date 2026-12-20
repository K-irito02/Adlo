## 范围

- scope：i18n
- phase：r2
- rev：3
- 审查文件（7 个，按 `.review-diffs/manifest-r2-rev3.md` 的 i18n ownership）：
  - `adlo/frontend/src/app/i18n/__tests__/keys.test.ts`
  - `adlo/frontend/src/app/i18n/en-US/browser.ts`
  - `adlo/frontend/src/app/i18n/en-US/common.ts`
  - `adlo/frontend/src/app/i18n/en-US/terminal.ts`
  - `adlo/frontend/src/app/i18n/zh-CN/browser.ts`
  - `adlo/frontend/src/app/i18n/zh-CN/common.ts`
  - `adlo/frontend/src/app/i18n/zh-CN/terminal.ts`
- rev3 增量：仅 `zh-CN/browser.ts` 与 `en-US/browser.ts` 发生变化（随 browser-ui 删除 `BrowserContextMenu.tsx`/`useBrowserContextMenu.ts` 死路径，删除三键 `browserContextPin` / `browserContextUnpin` / `browserContextCut`）；其余 5 个 i18n 文件与 rev2 逐字节相同，沿用 rev1 已核对的清理结论。
- 只读方式：逐行读 7 个 `*-r2-rev3.diff`（并对照 rev2 diff 确认增量）+ 工作区当前源码；全仓 `grep` 核对三键残留与消费方；运行仓库自带只读脚本 `pnpm --dir adlo/frontend run check:i18n:orphans`（exit 0，Tier A 仍为既有 329 条历史债，清单中无三键）与 `pnpm --dir adlo/frontend run check:i18n`（exit 0：`zh-CN (2301 keys) 与 en-US (2301 keys) 完全一致`），未写源码树。未运行 `git diff/log/show`，未运行测试套件，未启动 dev server / 浏览器（无端口占用、无后台进程）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（i18n rev1 报告结论为零，rev2 逐字节相同未重派；本轮 rev3 只复审新增的删键）。

## 新增发现

- 无「需修复」项。R2 清理核对记录：
  1. **三键 production 源码零残留**：全仓 `grep` `browserContextPin|browserContextUnpin|browserContextCut` 仅命中 `docs/plans/ui/2026-06-12-i18n-full-localization.md`（历史规划文档）与 `docs/root-cause-to-close/2026-12/progress-2026-12-20-135959.md`（进度记录），`adlo/frontend/src` 下零命中；`check:i18n:orphans` 的 Tier A 输出不含三键（已从双语字典移除）。文档属 P5 范围，不列入需修复。
  2. **无其它活跃消费方被误删**：被删 `BrowserContextMenu.tsx` 引用的其余键在 `adlo/frontend/src` 均有活跃读取点——`browserContextOpenCurrent`/`browserContextOpenNewTab`/`browserContextRename`/`browserContextEdit`/`browserContextDeleteDir`/`browserContextDeleteHistoryDir`/`browserContextOpenAllNewTabs`/`browserContextDeleteAllTabs`/`browserContextDeleteSelfTabs`/`browserContextCreateBookmark` 用于 `browser-tree/browserTreeEntryUtils.tsx`、`browser-tree/browserEntrySubEntriesUtils.tsx`，`browserContextMore` 用于 `BrowserMenuDropdown.tsx`/`BrowserDownloadItem.tsx` 等，`browserContextCopyLink` 用于 `BrowserOpenTabFlatListItem.tsx`/`BrowserLandingPage.tsx`，`browserContextDelete` 用于 `BookmarkTransferDialogs.tsx`/`browser-tree`；`browserContextCopyPid` 用于 `BrowserLandingPage.tsx`，`browserContextDeleteAllHistory` 用于 `browserTreeEntryUtils.tsx`。三键以外的 `browserContext*` 键均无孤儿化。
  3. **双语 parity 一致**：`zh-CN/browser.ts` 与 `en-US/browser.ts` 同步删除三键，`check:i18n` 校验两语 2301/2301 键完全一致；`keys.test.ts` 的 top-level parity 用例继续成立。
  4. **测试断言仍成立**：`keys.test.ts:208-211` 对 `browserClearAllOpenTabs` 的 `Close all tabs` / `关闭全部标签页` 断言与当前字典逐字相符；`keys.test.ts:213-233` 9 个 hint 排除「仅桌面版支持 / Desktop only」断言与当前字典相符（全仓 `adlo/frontend/src` 仅该负向断言字符串命中，生产字典与其它源码零命中）。`keys.test.ts` 无对已删三键的引用/断言；删除性推演：恢复任一被删键或桌面版限定行，对应断言/孤儿门禁会变红。
  5. **文案与实现 / 注释一致**：本轮 i18n 仅删键，无注释改动；rev2 已核对的 `browserDeleteAllBookmarksShort`/`Hint`/确认框三键与 `browserClearAllOpenTabs` 文案同当前实现（`clearAllBrowserBookmarks` 保留目录结构、`BrowserNavigator` 打开标签模式即时关闭全部）保持一致；旧键 `browserDeleteAllBookmarks` 仅剩 `BrowserNavigator.test.tsx:42` 的 mock 额外字段（browser-ui scope 有意保留，与本 scope 归属无冲突）。
  6. **无多余防御 / 无日志**：本轮 diff 仅字典键删除，不涉及条件守卫、诊断日志或 import。

## 记录不修

- `keys.test.ts:226-232` 负向断言经 `String((zhCN as Record<string, unknown>)[key])` 取值（键被移除会得到 `"undefined"` 而真空通过）——与 rev1 相同，属可选测试加固；9 键均由生产代码类型化消费且双语 parity 脚本存在，本轮不升级为需修复。
- `check:i18n:orphans` 报告的 329 条 Tier A 零引用键为既有历史债（非本轮 diff 引入）；三键删除后未新增历史债。
- `docs/plans/ui/2026-06-12-i18n-full-localization.md` 中仍列三键示例属文档范围，留 P5 统一处理。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
