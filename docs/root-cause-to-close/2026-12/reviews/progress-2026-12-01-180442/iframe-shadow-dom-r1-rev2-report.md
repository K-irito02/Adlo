## 范围

- scope：iframe-shadow-dom
- phase：r1
- rev：2

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev1 F1 [medium/正确性] `ClipboardItemViewer.tsx:107-168`：已关闭。`ClipboardItemViewer.test.tsx` 新增 `hosts rich preview iframe in a closed shadow root to avoid DevTools cross-origin traversal`，断言 host 存在、closed shadow 内有 iframe 且 `srcdoc` 含富文本、light DOM 不存在 `.adl-clipboard-viewer__rich iframe`；原 toggle 用例改为 host 身份/hidden 持久化断言。实现侧 `RichHtmlPreview` 在已连接分支同步 `className/title/sandbox`，满足 rev1 记录不修 low。核对 diff 与当前源码/测试，未见回归。

## 新增发现

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
