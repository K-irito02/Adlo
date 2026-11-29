# R2 审查报告（清理维度）— clipboard-viewer-close / rev3

## 范围

- 工作树：`E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-1`，base `09ebec6f613b3b6e22e7832057e12f034bd0e58b`，快照 `.review-diffs/manifest-rev3.md`（只看 rev3 快照文件，未复用 rev1/rev2 增量）。
- 归属本 scope（唯一产出 finding 的文件，共 3 个）：
  - `adlo/frontend/src/app/features/clipboard-history/ClipboardItemViewer.tsx`
  - `adlo/frontend/src/app/features/clipboard-history/__tests__/ClipboardItemViewer.test.tsx`
  - `adlo/frontend/src/styles/regions/rightpanel/markdown-preview.css`（本轮仅一处注释）
- 只读上下文（不产出 finding）：`useImageZoomPan.ts`、`imageZoomPan.ts`、`useRevealScrollbar.ts`、`HScrollbar.tsx`、`styles/regions/leftbar-clipboard.css`、`styles/components/reveal-scrollbar.css`。
- 审查维度（R2）：死代码 / 冗余守卫 / 根因修复后多余防御 / 应删或降级的诊断日志 / 注释与测试残留。不当问题上报：正当错误处理、系统边界校验、生产 warn/error 日志。
- 未运行任何测试套件、`check:review`、`check:changed`、dev server 或浏览器；无端口占用、无后台进程。未运行 `git diff/log/show`，未改源码/配置。

## 上轮问题关闭情况（逐条）

R1 在 rev2 已零问题（主表空），本轮按 R2 维度逐项定向复核其「记录不修」与关闭项，未发现被 rev3 打破的结论：

1. **F1（low，400% 上限断言）— 仍关闭**：`ClipboardItemViewer.test.tsx:859-864` 的 `toBe(4)` + 读数 `'400%'` 保留；`ClipboardItemViewer.tsx:889` 的 `+` 仍直连 `imageZoom.zoomTo`，上限仍只由 `clampImageScale`（`useImageZoomPan.ts:100`）守，断言的可红性未退化为空断言。
2. **F2（low，拖拽注释归因）— 仍关闭**：`ClipboardItemViewer.test.tsx:920-921` 注释仍写「门槛是 `scale <= 1` 守卫」，与 `useImageZoomPan.ts:172` 一致。
3. **F3（low，CSS 注释行号引用）— 仍关闭**：`markdown-preview.css:683` 仍是无行号引用，全仓 `ClipboardItemViewer.tsx:` 形式引用为 0。
4. **上轮记录项 2（面板 `stopPropagation` 删除后点击到达 document）— 仍成立**：`ClipboardItemViewer.tsx` 全文已无 `stopPropagation`（grep 命中 0），根节点 `<div className="adl-clipboard-viewer">` 无任何事件属性，面板亦无。
5. **上轮记录项 3（docstring「两个出口」）— 仍成立**：`onClose` 调用点仍为 `closeAndMaybeSave`（`ClipboardItemViewer.tsx:419`）、`discardAndClose`（`:429`）、Escape（`:557`），后两者属已声明链路内部/退出路径。

## 新增发现

（主表为空。R2 六个重点逐项核对结论如下，均不构成「需修复」：）

1. **遮罩关闭移除后的残留防御 — 无**：根节点无 `onClick`/`onPointerDown`/capture 监听，面板无 `stopPropagation`（`:630-637`）；`leftbar-clipboard.css:378-387` 的 `.adl-clipboard-viewer` 仍是 `position:fixed; inset:0` 的实心层、无 `cursor` 提示，不存在「看起来可点」的残留信号；`panelRef` 仍被 Tab 焦点循环消费（`:563`），非死引用。根节点上方两行注释（`:628-629`）与 docstring `:124-125` 表达同一决策，属「为什么不再关闭」的理由注释，不描述已不存在的代码路径。
2. **`isImage` 分支拆分 — 无死分支/无用变量**：`imageStyle` 与其 `maxWidth` 逻辑已从组件彻底删除（全仓 grep `imageStyle` 命中 0）；`hScrollbar` 的 `scrollRef` 与 `controller` 只在非图片分支消费（`:780-855`），图片分支不挂 `CustomScrollArea`/`HScrollbar`（`:747-777`），测试 `:879` 亦锁定 `__scroll-shell` 为 null；`hScrollbar` 仍无条件调用是 hooks 规则要求，非冗余；`canPan`/`dragging`/`zoomTo`/`resetZoom`/`stageStyle`/`viewportRef` 与四个 pointer 回调全部有消费者（`:751-761`、`:867-897`），`is-zoomed`/`is-dragging` 在 `leftbar-clipboard.css:652-659` 有对应规则（光标态），非空 class。
3. **测试残留 import / 辅助函数 / 重复断言 — 无**：`ClipboardItemViewer.test.tsx:1-15` 的 13 个符号逐一有使用点（`applyClipboardViewerPreview/Wrap`、`readClipboardViewer*`、`resetClipboardViewerPrefsForTest` 在 `:597-598`、`:609-613`、`:114`）；`installImageViewport` 3 个调用方（`:887`、`:913`、`:950`）、`imageTransform` 4 处断言 + 1 处被辅助函数内部复用（`:1509`），无孤儿辅助函数。
4. **调试输出 — 无**：两个文件 grep `console.` / `DBG-` / `debugger` 命中 0。
5. **docstring 碎片 — 无**：`:107-126` 的条目逐句对得上最终代码（两个出口、图片 25%~400% + 100% = 适应窗口、滚轮/拖拽/双击三手势、HScrollbar 只服务文本面）。
6. **CSS 注释 — 无新增残留**：`markdown-preview.css:682-687` 改后语义完整（指向 TSX 注释而非行号），被指向的注释真实存在于 `ClipboardItemViewer.tsx:816-818`，`--text-base` 确实由 `:824` 写入、由该规则 `:688` 消费；本轮无声明/选择器改动，不触发真实渲染证据要求。

## 记录不修

1. **（pre-existing，R1 rev2 记录项 5 转记）** 用例标题 `ignores backdrop clicks and closes only via the close button`（`ClipboardItemViewer.test.tsx:140`）中的 `only` 与同文件 `closes on Escape`（`:134`）字面冲突；断言本身准确，rev3 未触及该行，留待下次改动该用例时改成「…and still closes from the close button」。
2. **（pre-existing，弱断言）** `:145-146` 的 `fireEvent.click(screen.getByRole('dialog'))` 在 `stopPropagation` 删除后只能拦住「面板自身/文档级新增关闭监听」这类回归，保护力弱于同用例 `:143` 的遮罩断言；保留无害，可在下次触及该用例时与标题一起精简。
3. **（fixture 冗余）** 缩放用例 `:847-848` 仍传 `imageWidth: 1000 / imageHeight: 500`，内联宽度删除后这两个字段只喂 `imageMeta` 读数（该用例未断言读数），对缩放行为已无影响；删掉不影响红绿，不值得单开一轮。
4. **（样式标注）** `markdown-preview.css:682` 的「F1 回归修复」是历史评审编号，读者无法回溯；属标注性文字、与实现不冲突，且不在本轮改动行，P5/下次触及再改。
5. **（重复设置）** `installImageViewport` 三处调用中两处参数完全相同（`800/500/2000/1000`，`:913`、`:950`），可提一个 `installDefaultViewport()` 收口；纯风格，无行为差异。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0

本轮 R2 零问题：遮罩关闭移除后未留下事件拦截/`stopPropagation`/旧判定注释或 class，`isImage` 分支拆分后 `imageStyle` 与图片面 `HScrollbar`/`CustomScrollArea` 挂载均已清理且无死引用（`hScrollbar` 的剩余调用是 hooks 规则所需），测试文件无孤儿 import/辅助函数、无 `console.*`/`[DBG-` 残留，docstring 与 CSS 注释均与最终行为逐句相符；rev3 唯一的 CSS 注释改动（去行号）内容准确。上述 5 条记录项均为 pre-existing 风格/标注类，不改变行为或事实。
