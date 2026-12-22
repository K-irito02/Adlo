## 范围

- scope：right-panel
- phase：r1
- rev：5
- 审查 manifest 中 `### right-panel` 归属的 37 个文件；与 rev4 快照逐文件哈希比较，本轮仅 `adlo/frontend/src/app/regions/right-panel/panels/DiffEditorSection.tsx` 的 diff 变化（`previewKey` 改为仅按路径的 `previewPathKey`，移除工作区变化时的 `latestEditedRef` 重置与 `useEffect` 的 workspace 重置分支；其余 36 个文件逐字节相同，测试文件与 rev4 相同）。未运行测试套件或单测，结论基于源码阅读与删除性推演。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上轮 F1（low，跨工作区用例未锁住单个工作区守卫）：已关闭。`DiffEditorSection.tsx:125-131,147-154` 的路径重置只比较 `previewPathKey`（仅 `changePreview.path`），工作区切换不再清空 `latestEditedRef`；跨工作区隔离由 `latestEditMatches`（139-142 行 `latestEdit?.workspaceId === changeWorkspaceId`）单独承担。推演 `does not reuse the latest edit when the same relative path switches workspace`（用例 149-150 行）：切换到 ws-2 前已写入 `pendingByWorkspace['ws-2']='base\nws2 pending\n'` 且不清理；若删掉 142 行的 workspaceId 比较，`latestEditMatches` 因同路径变为 true，且 `pendingPreviewText` 为 ws-2 的已定义草稿，`previewContent`（143-146 行）会返回 `latestEdit.value='base\nws1 draft\n'`，150 行断言 `'base\nws2 pending\n'` 变红；`useEffect` 仅 `setEditedContent(changePreviewContent)`（156-158 行），不会清除 `latestEditedRef`，无法掩盖该回归。当前实现下 150 行返回 ws-2 自有 pending，随后清空 ws-2 pending（151-153 行）因 `latestEditMatches=false` 回落 `changePreviewContent='base\nws2 disk\n'`，闭环成立；`.review-diffs/tests-ack-r1-rev5.md:32` 的删除性推演描述与事实一致。本轮修改未引入其它回归。

## 新增发现

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
