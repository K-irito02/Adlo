## 范围

- scope：i18n
- phase：r1
- rev：1
- 审查文件（7 个，均按 `.review-diffs/manifest-r1-rev1.md` 的 i18n ownership）：
  - `adlo/frontend/src/app/i18n/__tests__/keys.test.ts`
  - `adlo/frontend/src/app/i18n/en-US/browser.ts`
  - `adlo/frontend/src/app/i18n/en-US/common.ts`
  - `adlo/frontend/src/app/i18n/en-US/terminal.ts`
  - `adlo/frontend/src/app/i18n/zh-CN/browser.ts`
  - `adlo/frontend/src/app/i18n/zh-CN/common.ts`
  - `adlo/frontend/src/app/i18n/zh-CN/terminal.ts`
- 只读核对：`check:i18n`（zh-CN 2304 keys 与 en-US 2304 keys 完全一致，exit 0）、`check:glossary`（exit 0）；未运行测试套件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

### 双轴核对记录（非 finding）

- **Spec**：
  - 事项 1：`browserClearAllOpenTabs` zh-CN 为「关闭全部标签页」，en-US 为 `Close all tabs`，与决策一致；`keys.test.ts` 断言同步更新。
  - 事项 2：新增 `browserDeleteAllBookmarksHint`（中英文均存在，文案与进度文件真实渲染一致），菜单项 label 使用 `browserDeleteAllBookmarksShort`；旧 `browserDeleteAllBookmarks` 已从两侧字典移除且无残留引用（`grep` 仅命中 `Short/Hint/Confirm*` 与 store 方法 `browserDeleteAllBookmarksInNode`）。
  - 事项 3：`browserHardReloadHint`、4 项 Cookie/缓存 hint、`browserDeveloperToolsHint`、`menuZoomInHint` / `menuZoomOutHint` / `menuResetZoomHint` 共 9 键已在中英文移除桌面版限定末行，其余说明保留；`keys.test.ts` 对 9 键逐键做负向断言，恢复任一行会变红；全字典 `grep` 无其它「仅桌面版支持 / Desktop only」残留。
  - 事项 4：`terminal.ts` 的中英文 `pin` / `unpin` 已删除；`common.ts` 的无入口旧键同步删除；全前端源码无 `.pin` / `.unpin` / `'pin'` / `'unpin'` 的 i18n 引用，浏览器置顶仍使用独立的 `browserContextPin` / `browserContextUnpin`，未受影响。
- **Standards**：
  - i18n 覆盖：不新增硬编码展示文本，文案均走字典键。
  - 注释与文案：新增测试名与断言一致；无绝对断言注释。
  - 术语/格式：`自建目录` 等术语与既有文案、GLOSSARY 一致；hint 无句号结尾；对应文案无 `_Avoid_` 词。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
