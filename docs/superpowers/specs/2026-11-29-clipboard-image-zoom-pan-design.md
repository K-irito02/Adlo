# 剪贴板放大弹窗：图片鼠标缩放/拖拽 + 关闭口径收紧

- 日期：2026-11-29
- 状态：待批准
- 范围：左侧边栏「剪贴板」→ 单条历史「放大查看」弹窗（`ClipboardItemViewer`）
- 关联进度：`docs/root-cause-to-close/2026-11/progress-2026-11-29-213842.md`

## 1. 意图与原因

放大弹窗是「看清这一条剪贴板内容」的地方。文本条目已有字号缩放 + 换行 + 预览；图片条目目前只能靠工具栏的 `− / + / 适应窗口` 逐档点点，既没有指针锚定的连续缩放，也不能拖拽平移，看一张大截图要在滚动条上来回找位置。同时遮罩点击即关，用户拖选文本或想点回弹窗时容易误触关闭。

## 2. 目标 / 非目标 / 反目标

**目标**

1. 图片条目支持鼠标滚轮缩放（指针锚定）与拖拽平移；双击复位到 100%。
2. 修正图片缩放基准：100% 恒为「适应窗口」，与中心媒体预览同口径（现状 100%→110% 存在约 4.7 倍跳变，25% 下限仍宽于容器）。
3. 弹窗不再因点击遮罩而关闭；`Escape`（决定保留）与右上角 `×` 仍是关闭出口。

**非目标**

- 不改文本 / 富文本面（字号缩放、换行、预览、编辑互斥全部保持原样）。
- 不改中心「媒体预览」的交互与数值口径（只把其中两段纯数学抽成共享模块，行为不变）。
- 不改缩放范围（图片 25%–400%，步长 0.1）与持久化偏好（`clipboardViewerWrap` / `clipboardViewerPreview`）。
- 不新增 IPC、不新增 i18n 文案键。

**反目标**（做到也不算成功）

- 图片面为了支持拖拽而保留滚动条，导致「拖拽平移」与「滚动条拖动」两套机制打架。
- 为了复用而改造 `MediaZoomViewport` 的受控缩放 API，把中心预览的稳定行为带进回归风险。

## 3. 约束

- 纯前端改动，Tauri 桌面端与浏览器模式行为一致（无环境分支）。
- 遵循项目 token：2px/`radius-sm` 圆角、中性色、`--text-*` 前景色；不使用 accent 系。
- 弹窗保持 `aria-modal` + Tab 焦点陷阱；键盘缩放仍由工具栏按钮承担（拖拽与滚轮是补充通道）。
- 用户可见行为变化必须同步 `docs/operations/ui-manual/leftbar/clipboard-history.md`。

## 4. 方案（已选 B）

| 方案 | 做法 | 取舍 |
|---|---|---|
| A 滚动模型 | 保留 `CustomScrollArea`，fit 基准需 JS 测量容器 + 原图；拖拽改 `scrollLeft/scrollTop`；缩放靠「矩形差回补滚动」锚定 | 保留滚动条与既有结构；但容器内边距 + `safe center` 让锚定易漂移，且拖拽与滚动条并存 |
| **B 变换视区（选定）** | 图片面改成固定视区 + 内层 stage `translate() scale()`；fit 基准 `max-width/height:100%`；锚定与边界钳制复用中心媒体预览同一套公式 | 与中心预览行为一致、语义正确、数学已被既有测试覆盖；图片面失去滚动条，需重排 body（结构改动略大） |

选 B 的理由：它同时修掉 100% 基准缺陷，并避免在本仓再写一套指针锚定数学（与 `MediaZoomViewport` 同源）。A 需要为「滚动几何 + fit 测量」付费，收益只是保留滚动条。

## 5. 已定决策（grilling）

| 编号 | 决策 | 理由 |
|---|---|---|
| Q1 | 方案 B：变换视区 | 语义正确 + 复用既有数学 + 与中心预览一致 |
| Q2 | 普通滚轮直接缩放（Ctrl/⌘ 与触控板捏合等效） | 弹窗内图片没有其它可滚动内容，看图直觉优先 |
| Q3 | 保留 `Escape` 关闭 | 键盘是明确意图，非误触；保留可访问性标准出口 |
| Q4 | 双击图片复位到 100% | 放大细看后一眼缩回 |

## 6. 怎么做

### 6.1 数学抽成共享纯函数

新增 `adlo/frontend/src/app/features/preview/zoomPanMath.ts`：

- `anchorOffset({ offset, fromZoom, toZoom, anchor, center })` → 缩放后偏移：`off₂ = off₁·r + (1−r)(A−C)`。
- `clampPanOffset({ offset, zoom, contentSize, viewportSize })` → 放大后每边可移动 `(content·zoom − viewport)/2`，画面小于视区的轴只允许居中。

`MediaZoomViewport` 改为调用这两个函数（行为与现在逐字等价，其既有用例作保护）。缩放上下限仍各自持有：中心 `mediaZoomLimits.ts`（10%–800%）、剪贴板 `imageZoomPan.ts`（25%–400%，步长 0.1，滚轮 ×1.1）。

### 6.2 剪贴板侧

新增 `app/features/clipboard-history/imageZoomPan.ts`：常量 + `clampImageScale` + 滚轮增量折算（沿用纯函数，不重复实现锚定）。

新增 `app/features/clipboard-history/useImageZoomPan.ts`（受控缩放）：

- 输入 `{ scale, onScaleChange }`；内部只持有 `offset` 与 `dragging`。
- 原生 `wheel` 非 passive 监听（React 19 的 wheel 是 passive，`preventDefault()` 会失效）：按指针位置锚定缩放，`deltaY < 0` 放大；
- 指针拖拽：超过 4px 阈值才进入平移，`setPointerCapture`，按 `clampPanOffset` 钳制；
- 双击复位（`scale = 1` + 偏移归零）；`scale ≤ 1` 时偏移恒为 0；
- 条目切换（`item.id`）复位。

`ClipboardItemViewer` 改动：

- body：`isImage ? <图片视区> : <CustomScrollArea>…`；`CustomScrollArea` 与 `HScrollbar` 只服务文本/预览/编辑面（`hScrollbar` deps 去掉 `imageScale`）。
- 图片视区：`<div class="adl-clipboard-viewer__image-stage">` 内 `<img draggable={false}>`，stage 用 `translate/scale`；`imageStyle` 的宽度/`maxWidth` 计算删除，改由 fit CSS 承担。
- 工具栏不变：`− / 百分比读数 / + / 适应窗口`（`适应窗口` = `scale 1` + 偏移归零），`ZoomReadout` 仍为唯一缩放读数。
- 关闭：删除根节点 `onClick` 关闭分支与面板上失去意义的 `stopPropagation`；`Escape` 分支保留。文档注释同步（「遮罩点击 / Escape / 关闭按钮均可关闭」→ 新口径）。

### 6.3 样式

`leftbar-clipboard.css`：`.adl-clipboard-viewer__image-stage`（`position:relative; flex:1; min-height:0; display:flex; align-items:center; justify-content:center; overflow:hidden; touch-action:none; user-select:none; transform-origin:center`；`is-zoomed` → `cursor:grab`，`is-dragging` → `cursor:grabbing`），stage 内 `img { max-width:100%; max-height:100%; width:auto; height:auto; display:block; border-radius: var(--radius-sm) }`。删除 `.adl-clipboard-viewer__image-wrap` 与 `.adl-clipboard-viewer__image` 的宽度相关规则。

### 6.4 测试

| 用例 | 断言 |
|---|---|
| 遮罩点击不关闭（替换原 `closes on backdrop click`） | 点遮罩 → `onClose` 未调用；点面板同样不关；`×` 与 `Escape` 仍关闭 |
| 滚轮缩放 | 在视区上 `wheel` → 读数从 100% 变 110%；上限封顶 400%、下限 25% |
| 指针锚定（纯函数） | `anchorOffset` / `clampPanOffset` 的锚点保持与边界钳制 |
| 拖拽平移 | 放大后 `pointerdown/move/up`（mock 视区与画面矩形）→ stage `translate` 改变且被钳制；`scale=1` 时不进入拖拽 |
| 双击复位 | stage `scale(1)` + 偏移归零 + 读数 100% |
| 适应窗口 | 点击按钮 = 100% 且偏移归零 |

回归保护按 §2.6 做删除性推演：把 wheel/拖拽分支各回退一次，确认对应用例变红。

### 6.5 文档

- `docs/operations/ui-manual/leftbar/clipboard-history.md`：放大查看覆盖层补「滚轮缩放（指针锚定）/ 拖拽平移 / 双击复位」，关闭方式改为「`Escape` / 右上角 `×`」。
- `docs/root-cause-to-close/2026-11/README.md` 追加本轮链接（P5）。

## 7. 留给实现者的判断

- 图片 `scale < 1` 时是否允许平移：按 `clampPanOffset` 语义，画面小于视区的轴恒居中（不提供平移）。
- 是否给图片面加透明棋盘格：本次不加（中心预览有，但剪贴板条目是截图为主，加底纹会改变既有观感）。
- 滚轮防抖节流：不引入；`scale` 由 React 批量更新，单次滚轮一次状态变更足够。
