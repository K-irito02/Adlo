## 范围

- scope：clipboard-styles
- phase：r2
- rev：1
- 快照：`.review-diffs/`（manifest r2 rev1，base `4cd67b992`，只看 r2 rev1）
- 文件（3）：
  - `adlo/frontend/src/styles/regions/leftbar-clipboard.css`
  - `adlo/frontend/src/styles/regions/rightpanel/markdown-preview.css`
  - `adlo/frontend/src/styles/clipboard-viewer-image.test.ts`
- 视角：**只做清理轮**（无效/冗余声明、被后写规则完全覆盖的死规则、重复浮层、指向已删结构的注释与选择器、测试是否锁不存在的行为、遗留诊断样式）；正确性/异步/生命周期专项不重复审。
- 只读约束：未改源码/配置，未运行 git，未跑 vitest / check:*；未启动 dev server / 浏览器，未占用端口（无后台进程遗留）。上下文只读自 `ClipboardItemViewer.tsx`、`useImageZoomPan.ts`、`styles/testing/cssRules.ts`、R1 rev5 报告与 `.review-diffs/*-r2-rev1.diff`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **R1 已零问题**：`clipboard-styles` R1 rev5 结论「需修复项：0」（critical/high/medium/low 全 0；rev3 的媒体块源序 F1 已在 rev4 修复、rev5 复核关闭）。本轮 r2 rev1 无待关闭 finding。
- R1「记录不修」两项按 R2 清理视角重估，**本轮均不修**：
  - 焦点环 `var(--accent)`（`leftbar-clipboard.css:749-752`）：`.agents/rules/hint-color-usage.md` §核心规则明确「焦点环」属于 `--accent` 系适用场景，不是违规；换 `--focus-ring` 属可选增强，非清理项。
  - 浮层外皮逐字重复（`leftbar-clipboard.css:711-726` vs `markdown-preview.css:172-193`）：抽公共类需改 JSX（本轮 scope 外），抽 token 需改 `tokens.css`（本轮 manifest 未纳入且会触发归属校验失败），收益仅 4 条声明，维持记录。

## 新增发现

- 无。R2 清理视角逐项核查结果（均为「零项」的物证）：

1. **选择器/注释指向已删结构**：`leftbar-clipboard.css` 全部 110 条选择器规则与 `ClipboardItemViewer.tsx` / `ClipboardHistoryList.tsx` 的类名逐一对照，本轮新增的 `__lead`（`:811`）、`__nav`（`:814`）、`__image-stage` / `__image-stage-inner` / `__image` / `__image-nav` / `__image-nav-btn` / `__image-nav-glyph`（`:955-1015`）均有渲染点；状态类 `is-zoomed` / `is-dragging` 由组件按 `canZoom`→`canPan`、`dragging` 写入（`:956-957`、`useImageZoomPan.ts:327-330`），无孤儿规则。注释中不再出现 `--panel--image`、`transform-origin`、`适应窗口 = 100%` 等已废弃结构的描述。
2. **被后写规则完全覆盖的死规则**：`@media (hover: none), (pointer: coarse)` 的 `.nav-btn { pointer-events: auto }`（`:769-771`，特异度 0,1,0）与 `:disabled { pointer-events: none }`（`:755-759`，0,2,0）复算后禁用态仍胜出，非死规则；触屏启用链（容器 `pointer-events: none` → 按钮 `auto`）与悬停启用链（`:728-731`，含 `:not(:disabled)`）互不吞并，无「整条被覆盖」的规则。
3. **注释与实现逐句对照**（新增/改写的 4 段注释）：a) `100% = 实际像素` ↔ `useImageZoomPan.ts:20/34/38/81-87` 与 `imageStyle = natural × effectiveScale`（`:332-342`）；b) `内层只负责居中与平移` ↔ `stageStyle` 仅 `translate`（`:327-330`）；c) `max-width/max-height: none` 由 `imageStyle` 写入 ↔ `:339-340`；d) 触屏「常驻可见、可点（容器仍不接指针）」↔ `:764-772` 的实现。4 段均无不符。
4. **遗留诊断样式**：两文件无 `!important` / `TODO` / `FIXME` / 调试高亮 / 临时 outline（`outline` 仅 `:750` 焦点环与既有 `outline: none` 重置）。
5. **测试是否锁不存在的行为**（删除性推演，逐条）：删 `is-dragging` 的 `will-change` → 用例 2 取体为 `null` 变红；把 `will-change` 挪回 `stage-inner` / `media-zoom__stage` 基规则 → 用例 1、8 变红；给 `nav-btn` 加回 `box-shadow` 或把 hover 底色挪回外圈 → 用例 4 变红；去掉启用规则的 `:not(:disabled)` 或 `:disabled` 的 `pointer-events: none` → 用例 5 变红；把媒体块挪到基线之前 → 用例 6 变红；删 `:hover`/`:focus-within` 的 `pointer-events: auto` 或 `opacity: 1` → 用例 7 变红；恢复 `__panel--image` 变体或改面板宽高 → 用例 3 变红。9 个用例各自有唯一会红的断言，无空断言、无「改哪都绿」的用例。
6. **测试与 CSS 的口径共享**：用例从 `./testing/cssRules` 引用 `exactRuleBody` / `ruleBody` / `listRuleGroups`，未复制提取器实现，符合该 helper 的「单一真源」约束；文件位置与 `preview-loading-empty-state.test.ts`、`clipboard-viewer-markdown.test.ts` 等同目录同约定，`vitest.config.ts` 未排除该目录（默认 include 会收集）。

## 记录不修

- `leftbar-clipboard.css:711-726` 与 `markdown-preview.css:172-193` 浮层外皮（`color-mix(... 82%, transparent)` + `backdrop-filter: blur(6px)` + `1px solid var(--border-subtle)` + `--radius-full`）逐字重复，且显隐模式（`opacity: 0` + `pointer-events: none` + 悬停/触屏常驻）同构：Fowler「Duplicated Code」，可选抽公共类/token；抽公共类需改跨 scope 的 JSX、抽 token 需改 `tokens.css`，本轮不可做。沿用 R1。
- 焦点环 `var(--accent)`（`leftbar-clipboard.css:749-752`）：`hint-color-usage.md` §核心规则允许焦点环走 accent 系，非违规；可选换 `--focus-ring` 以获得 `prefers-contrast: more` 增强。沿用 R1。
- `leftbar-clipboard.css:651-664` 的 `.adl-clipboard-viewer__image-stage` 仍带 `display: flex; align-items: center; justify-content: center`，而唯一参与布局的子节点 `__image-stage-inner` 恒为 `width/height: 100%`，这三条声明在当前结构下不产生布局效果（居中实际由 inner 承担）；与 `.adl-media-zoom`（`markdown-preview.css:97-109`）同构、属 pre-existing 冗余，删除零收益且会与右侧媒体视区写法分叉，故不改。
- `leftbar-clipboard.css:755-759` `:disabled { cursor: default }` 不可达：禁用态在桌面（基线 `pointer-events: none`）与触屏（基线 `auto` 被 `:disabled` 的 0,2,0 压回 `none`）都永不成为命中目标，`cursor` 不会生效；保留作意图说明，可选删除。
- `leftbar-clipboard.css:721/740` 的 `var(--radius-full, 999px)` fallback 冗余（`tokens.css:90` 定义 `--radius-full: 9999px`，fallback 值与 token 还不等值）；与既有 `markdown-preview.css:182/218/470/509` 写法一致，纯风格。
- `clipboard-viewer-image.test.ts:89-97` 的 `baseline` 锚 `:disabled` 规则而非按钮基线 `:711`，且 `slice(media)` 只证明「媒体块之后某处有 `pointer-events: auto`」：必要条件加强版，纯健壮性；锚到 `listRuleGroups` 下标更稳。沿用 R1。
- `clipboard-viewer-image.test.ts:69-83` 的过滤前缀只含 `:hover` 链，`:729` 的 `focus-within` 半边无针对性红色（后续 `:110-122` 用例已覆盖同一行为）。沿用 R1。
- `clipboard-viewer-image.test.ts:40` 用 `expect(viewerCss).not.toContain('.adl-clipboard-viewer__panel--image')` 直接扫原始 CSS（含注释）守卫一个**从未在本仓存在过**的选择器——是设计锁（「所有类型共用一个紧凑面板」）而非回归守卫，注释里提到该字样也会误红；若保留建议改 `listRuleGroups` 过滤选择器。与下一条同为纯措辞/健壮性。
- `clipboard-viewer-image.test.ts:46` 标题括号承诺「images open at their own pixels」由 `ClipboardItemViewer` 用例承担，本用例只锁面板尺寸与无 `--panel--image` 变体；可收紧为「keeps one compact dialog size for every kind」。沿用 R1。
- `clipboard-viewer-image.test.ts:31/126` 两个 `describe` 名为「sharpness rules」，但组内还含弹窗尺寸、按钮可点性、级联顺序三类非锐度用例；文件又顺带守 `markdown-preview.css` 的媒体视区。命名偏窄，纯风格。
- `leftbar-clipboard.css:420` `__nav`（头部前进/后退）与 `:693` `__image-nav`（图片面左右按钮）命名相近易混，可选改 `__header-nav`；纯命名。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
