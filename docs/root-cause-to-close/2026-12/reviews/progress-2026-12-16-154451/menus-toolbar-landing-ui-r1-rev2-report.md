## 范围

- scope：menus-toolbar-landing-ui
- phase：r1
- rev：2
- 复审对象：本 scope 43 个归属文件（重点 `HamburgerMenu.tsx` / `titlebar.css`、`BrowserLandingPage.{css,tsx}`、`browser-toolbar.css`、两套 CSS 守卫测试、`useRevealScrollbar.test.tsx` 及 rev2 变更）；同时核对 rev2 全量 scope diff 与进度文件 P4 的 ui-probe 计算样式证据。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（high，Hamburger 二级菜单被 `.adl-menu-scroll-area` 裁剪）：**已关闭**。`titlebar.css:321-324` 新增 `.adl-hamburger__dropdown .adl-menu-scroll-area:has(.adl-hamburger__submenu) { overflow: visible; }`，特异性（0,3,0）高于 `.adl-menu-scroll-area` 的 `overflow: auto`；`browser-toolbar-collapse.test.ts` 的 `lets terminal and hamburger submenus escape...` 通过 `ruleBody` 精确校验该规则；进度 P4 ui-probe 证据确认终端与 Hamburger 子菜单展开时内层 overflow 均计算为 `visible`。
- F2（medium，`.adl-browser-landing` 的 layout containment 影响行内 fixed 弹窗）：**已关闭**。容器查询从 `.adl-browser-landing` 移到新增内层 `.adl-browser-landing__container`（`BrowserLandingPage.css:1-17`），root 仅保留 `position:absolute; inset:0; overflow:hidden`，不再施加 layout containment；`BrowserLandingPage.tsx:430-462` 仅包裹 content/footer，两个行内 `.adl-prompt-modal` 仍在 container 之外、root 之下，fixed 包含块恢复为 viewport。ui-probe 证据确认 root `container-type: normal`、wrapper `inline-size`、`.adl-prompt-modal` fixed 宽度 1416px 等于视口。
- F3（medium，CSS 守卫用例违反判断项 22 / 空断言）：**已关闭**。两套测试改用 `styles/testing/cssRules.ts` 的 `findRuleGroups/listRuleGroups/ruleBody` 按 `@container` 块提取规则体，逐条断言目标选择器规则体中的声明；`browser-toolbar-collapse.test.ts` 的 `instantHideViolations` 增加合成历史 bug 写法（`display: none`）正向对照并返回 `['190:.x']`；DOM 包裹断言改为精确 `<div className="adl-tool-context__browser-mid">` 与 `-inner` 标记；vacuous 断言（白空格/`flex-direction` 基线既有、`flex-shrink` 基线既有、`browser-mid` 前缀误命中）均已消除。删除性推演：删任一 threshold 块、任一条规则体声明（visibility/margin-right/overflow/flex-shrink/container/nowrap/column）、Hamburger 或 terminal 的 `:has` 规则、或 CSS 改回 `display:none` 均会触红对应断言。`tests-ack-r1-rev2.md` 对应条目与实际断言一致。
- F4（medium，折叠态控件仍可键盘聚焦）：**已关闭**。`browser-toolbar.css` 各阈值规则新增 `visibility: hidden`，并以 `transition` 的 `visibility 0s linear var(--duration-200)` 保留收起动画（展开侧基线规则 `visibility: visible` + `visibility 0s linear 0s` 立即恢复）；`visibility:hidden` 会把隐藏控件移出 Tab 顺序与可访问性树。测试已断言 `visibility: hidden` 与对应 transition；ui-probe 证据确认 160/100/40px 分档下 search/switch/refresh/back 的计算值 `visibility:hidden`、`opacity:0`、`max-width:0`、`pointer-events:none`。
- F5（medium，CSS/主题改动缺 getComputedStyle 证据）：**已关闭**。进度 P4 已附 `ui-probe.mjs`（Chromium 1416×808）亮/暗两套主题的计算样式：滚动条宽/定位/thumb 圆角与 3px 静态/两主题颜色、水平 bar 高 8px、`.adl-menu-scroll-area` overflow/scrollbar-width、终端与 Hamburger 展开态 overflow、工具栏各分档计算值及 transition、Landing root/wrapper 容器类型、`.adl-prompt-modal` 视口宽度与 200px/400px 窄态布局计算值，覆盖本 scope 主要级联改动。
- F6（low，`useRevealScrollbar.test.tsx:139` 过期注释）：**已关闭**。注释已改为「横轴几何走 thumbLength/thumbOffset；RevealScrollbar 横轴消费 thumbStyle。」，与 `useRevealScrollbar.ts:224-228` 及 `RevealScrollbar.tsx` 的实现一致。

## 新增发现

- 无。rev2 其余改动复核无回归：`BrowserLandingPage` wrapper 仅复制原 root 的 flex 布局与宽高（volume control / 背景层仍相对 root 定位且几何不变）；`titlebar.css` 规则只匹配一级滚动区，不误伤子菜单自身滚动区；`browser-toolbar.css` 可见性过渡展开/收起时序对称（收起延迟 200ms 隐藏、展开 0s 立即可见）；两套 CSS 测试的新断言均有删改变红路径。

## 记录不修

- `MenuScrollArea.tsx:10` 的 `scrollClassName` 仍无调用方（Speculative Generality，可选清理）。
- `browser-toolbar.css:251-268` 抽屉过渡仍使用 `max-width`/`margin-right`/`flex-grow`（与 `css-architecture.md` transform/opacity 条文有偏差，但收起布局占位需布局属性；维持 rev1 记录不修）。
- `reveal-scrollbar.css` 横向 thumb hover 的 `top/height` 未纳入 transition（可选视觉打磨）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
