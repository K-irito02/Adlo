# R1 审查报告（第 2 轮）— clipboard-viewer-close / rev2

## 范围

- 工作树：`E:/AI-DIGITAL-LIFE/SourceWorkspace-worktrees/slot-1`，base `09ebec6f`，快照 `.review-diffs/manifest-rev2.md`（rev2 单轮全量 diff，未参考 rev1 增量）。
- 归属本 scope（唯一产出 finding 的文件，共 3 个）：
  - `adlo/frontend/src/app/features/clipboard-history/ClipboardItemViewer.tsx`
  - `adlo/frontend/src/app/features/clipboard-history/__tests__/ClipboardItemViewer.test.tsx`
  - `adlo/frontend/src/styles/regions/rightpanel/markdown-preview.css`
- 只读上下文（不产出 finding）：`imageZoomPan.ts`、`useImageZoomPan.ts`、`zoomPanMath.ts`、`ZoomReadout.tsx`、`zoomPercent.ts`、`leftbar-clipboard.css`、`ClipboardHistoryList.tsx`、`ClipboardHistoryHeader.tsx`、`test-setup.ts`、`__tests__/imageZoomPan.test.ts`。
- 实跑：仅单文件 `node scripts/run-vitest.mjs run src/app/features/clipboard-history/__tests__/ClipboardItemViewer.test.tsx --reporter=dot --silent=passed-only`（22:41，1 file / 71 tests 全绿，26.8s）。未跑 `check:review` / `check:changed` / 全量 vitest；未启动 dev server、浏览器或任何后台进程（无占用端口）；未运行 `git diff/log/show`；未修改源码/配置。

## 上轮问题关闭情况（逐条）

### F1（low，用例标题承诺 400% 但无上限断言）— 已关闭

- 本轮新增（`ClipboardItemViewer.test.tsx:859-864`）：先点 1 次 `放大图片`（→110%），再连续点 35 次（共 36 次），随后 `expect(imageTransform().zoom).toBe(4)` 与读数 `'400%'`。
- **删除性推演（主代理点名核对的一条）**：删掉 `imageZoomPan.ts:16` 的 `Math.min(IMAGE_ZOOM_MAX, …)` 后，`clampImageScale` 只余下限，36 次点击得 `1 + 36×0.1 = 4.6`；本文件变红的是
  - `ClipboardItemViewer.test.tsx:863` `expect(imageTransform().zoom).toBe(4)`（实得 4.6，`toBe` 严格相等必红）；
  - 同处 `:864` 读数 `'400%'`（实得 `'460%'`，`formatZoomPercent` 走 `Math.round(value*100)`）。
  - 另一 scope 的 `imageZoomPan.test.ts:12` `expect(clampImageScale(5)).toBe(IMAGE_ZOOM_MAX)` 同时变红。
- 上限通道核对：工具栏 `+` 直接 `imageZoom.zoomTo(imageScale + IMAGE_ZOOM_STEP)`（`ClipboardItemViewer.tsx:889`），`zoomTo` 唯一钳制点是 `clampImageScale`（`useImageZoomPan.ts:100`）；`ZoomReadout` 的 `clampZoomRatio` 只作用于双击输入的 `onCommit`，确实不经 `+` 这条链 —— 用例注释「上限只能由 clampImageScale 守住」为真。
- 浮点复核：`clampImageScale` 的 `toFixed(2)` 使每一步 `imageScale` 都是两位小数，第 36 次经 `Math.min(4, 4.6)` 精确得 `4`，`transform` 渲染为 `scale(4)`，`toBe(4)` 不存在浮点假红（`imageZoomPan.test.ts` 另锁 `1.1×1.1`、`1.1−0.1` 两条尾数）。
- 下限仍有效：`：873` 为 `toBeCloseTo(0.25, 2)`，删掉下钳制会得 0，红。

### F2（low，拖拽用例注释把「100% 不可拖»归因为「无余量」）— 已关闭

- 现注释（`ClipboardItemViewer.test.tsx:920-921`）：「100% 时不进入拖拽：门槛是 `scale <= 1` 守卫，与画面余量无关（本 fixture 在 100% 下仍有 ±600/±250 的可移动余量）」。
- 逐项核对为真：守卫在 `useImageZoomPan.ts:172`（`if (scaleRef.current <= 1 || event.button !== 0) return;`）；余量按 `clampPanOffset`（`zoomPanMath.ts:66-67`）算：`(2000×1−800)/2 = 600`、`(1000×1−500)/2 = 250`，与注释数字一致；同用例放大到 1.2 后 `(2400−800)/2 = 800 ≥ 100`、`(1200−500)/2 = 350 ≥ 40`，`：936-945` 的断言（-100/-40 与 ±800/±350 边界）在实跑中通过，说明该 fixture 在 100% 确实有余量、注释不再把行为归因给不成立的前提。
- 联动推演：删掉 `scale <= 1` 守卫，`：925` 的 `toEqual({x:0,y:0,zoom:1})` 会得 `(-100,-40)` 而变红 —— 注释描述的守卫确由该断言罩住。

### F3（low，`markdown-preview.css` 注释引用 `ClipboardItemViewer.tsx:799` 失准）— 已关闭

- 现注释（`markdown-preview.css:683`）：「（见 ClipboardItemViewer 中 `--text-base` 缩放钩子的注释；不写行号以免结构改动后漂移）」。全仓再搜 `ClipboardItemViewer.tsx:` 已无任何命中，行号漂移类引用清零。
- 被指向的注释真实存在且唯一（`ClipboardItemViewer.tsx:816-818`：`--text-base` 变量 → `.adl-markdown-preview.markdown-body` 自设 `font-size: var(--text-base, 16px)`、包层改 `font-size` 会被覆盖）；同文件 `:824` 确实写入 `'--text-base'`，`:688` 确实消费它 —— 引用内容与实现一致。
- 该文件已进入本 scope 归属，本轮 diff 仅此一处注释改行（无声明/选择器改动，故 §7「CSS 改动需真实渲染证据」不适用于本轮）。

## 新增发现

（本轮主表为空。以下为复核过程与不予立项的判断依据。）

## 记录不修

1. 上轮记录项 1（`useImageZoomPan.readContent` 无 `<img>` 时回退视区尺寸，属另一 scope）：复核成立 —— 图标 48px 始终留在视区内，仅「图标可被平移」这一无损害行为，不报。
2. 上轮记录项 2（面板 `stopPropagation` 删除后点击到达 document）：复核成立 —— 左栏/剪贴板域内 document 级监听只有 `ClipboardHistoryHeader.tsx:151`（`filterRef.contains` 判定的自身菜单）、`HamburgerMenu.tsx:100`、右栏三处菜单；无一处关闭 viewer。遮罩 `.adl-clipboard-viewer`（`leftbar-clipboard.css:378-387`）仍是 `position:fixed; inset:0` 的实心层，去掉 onClick 不妨碍它继续拦截下层命中，也不影响 `WEBVIEW_OVERLAY_SELECTOR` 的浮层判定。
3. 上轮记录项 3（docstring「关闭只有两个出口」）：复核成立 —— `onClose` 仅 3 个调用点，`discardAndClose`（`:429`）只由 `closeAndMaybeSave`（`:415`，关闭按钮链）弹出的确认框触达，属链路内部收口；`Escape` 在编辑态是「撤回并留在编辑态」（`:546-555`），与「两个出口」不矛盾。
4. 上轮记录项 4（`imageScale` 不随条目切换复位）：复核成立 —— `ClipboardHistoryList.tsx:275-277` 条件挂载，换条目必先关闭重开，`useState(1)` 覆盖。
5. **（本轮新观察，pre-existing，不入主表）** 关闭用例标题 `ignores backdrop clicks and closes only via the close button`（`:140`）中的 `only` 与同文件 `closes on Escape`（`:134`）矛盾；该标题在 rev1 已存在（rev1 快照同款），本轮未改，断言本身（遮罩/面板不关、关闭按钮关）准确。建议下次触及该用例时改为「…and still closes from the close button」，不值得单开一轮。
6. **（本轮新观察，纯风格）** `markdown-preview.css:683` 指向 TSX 注释、TSX `:817` 又指回「markdown-preview.css 缩放钩子」，形成互指环；两侧各自都解释了本侧机制，无事实错误。
7. 测试卫生备注：`zooms with the wheel…`（`:905-907`）反向滚轮未带 `clientX/clientY`，jsdom 下锚点算成 `NaN`（后续只断言读数，未调 `imageTransform()`，故不影响红绿，也非产品路径 —— 真实浏览器 `clientX` 恒为数值）。
8. 三项既有取舍本轮复核无异议：`imageStyle`/`max-width` 内联宽度删除后图片恒由 CSS `max-width/height:100%` 贴合（`leftbar-clipboard.css:671-679`），「100% = 适应窗口」在真实布局成立；`hScrollbar` deps 去掉 `imageScale` 与 `isImage` 后仍覆盖文本面全部影响内容宽度的状态（`item.kind` 对同 id 不可变）；`__body` 为 `flex-direction:column`（`leftbar-clipboard.css:468-477`），`image-stage: flex:1` 有高度来源。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0

本轮零问题：F1/F2/F3 三条 low 均已真实关闭（F1 新增断言删掉钳制即红，且 71 例实跑全绿；F2 注释数字与守卫逐项对上；F3 行号引用清零），rev2 的改动未在本 scope 引入回归或契约错误；上轮 4 条记录不修理由经复核全部成立。
