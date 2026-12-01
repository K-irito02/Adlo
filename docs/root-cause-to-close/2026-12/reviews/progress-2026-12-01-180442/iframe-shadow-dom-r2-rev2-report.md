## 范围

- scope：iframe-shadow-dom
- phase：r2
- rev：2
- 快照：`C:\Users\31432\AppData\Local\Temp\opencode\review-diffs-rev2\manifest-rev2.md`
- 审查文件：
  - `adlo/frontend/src/app/features/clipboard-history/ClipboardItemViewer.tsx`
  - `adlo/frontend/src/app/features/clipboard-history/__tests__/ClipboardItemViewer.test.tsx`
  - `adlo/frontend/src/app/features/preview/MarkdownPreview.tsx`
  - `adlo/frontend/src/app/features/preview/__tests__/MarkdownPreview.test.tsx`
  - `adlo/frontend/src/styles/regions/rightpanel/markdown-preview.css`

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 已零问题，本轮 R2 rev2 为首轮，无需关闭项验证）。

## 新增发现

- 无需修复项。

## 记录不修

- `adlo/frontend/src/app/features/preview/MarkdownPreview.tsx:83` [low][死代码] 为 closed shadow root 内的 PDF iframe 设置 `className="adl-md-pdf__frame"`，但对应 CSS 已改为宿主选择器 `.adl-md-pdf__frame-host`，shadow 内无样式表且无 JS 查询该 class；外部 CSS 也无法穿透 closed shadow。删除性推演：移除该赋值后行为与测试不变。属本轮引入的残留类名，非行为/事实问题。
- `adlo/frontend/src/app/features/preview/__tests__/MarkdownPreview.test.tsx:145-147` [low][死代码] `findPdfFrame` 回退到 `container.querySelector('.adl-md-pdf iframe')`，注释写“回归时应为 null”但代码接受旧直挂结构，会削弱依赖该 helper 的用例对“回归为 light DOM iframe”的检出力（同文件 189 用例已有显式严格断言，可兜底）。可将 fallback 收紧为仅查 shadow host 内 iframe；属测试辅助防御冗余，非生产行为问题。
- `adlo/frontend/src/app/features/clipboard-history/ClipboardItemViewer.tsx:143,160-161` [low][死代码] `RichHtmlPreview` 中 shadow iframe 的 `frame.className = className` 对外部 CSS 不可见且无内部样式/查询；effect 同步时 `host.setAttribute('data-srcdoc', srcDoc)` 与 render 的 `data-srcdoc={srcDoc}` 重复，`host.setAttribute('srcdoc', srcDoc)` 仅被预存测试 `ClipboardItemViewer.test.tsx:1251` 读取（div 上 `srcdoc` 非语义属性）。若同步调整该测试改读 `data-srcdoc` 或 shadow 内 iframe，可一并清理。属本轮新增的轻量冗余，不影响运行行为。
- `adlo/frontend/src/app/features/preview/MarkdownPreview.tsx:56-58,69-71` [low][冗余守卫] `legacyFrame` 兼容移除分支带“正常路径下不应出现”注释；在 React `dangerouslySetInnerHTML` 管理的节点上，旧直挂 iframe 不会跨渲染存活。保留成本低且无副作用，按 R2 收敛规则记录，不作为需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
