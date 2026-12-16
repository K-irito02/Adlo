## 范围

- scope：menus-toolbar-landing-ui
- phase：r2
- rev：1
- 复审对象：本 scope 43 个归属文件（manifest `.review-diffs/manifest-r2-rev1.md`，快照 `.review-diffs/*-r2-rev1.diff`），重点复核 R1 rev1 F1–F6 修复后的清理面（死代码、冗余守卫、被根因修复取代的防御、残留诊断日志）与修复本身是否引入回归；同时对照 R1 rev2 报告与进度文件 P4 的 ui-probe 计算样式证据。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（high，Hamburger 二级菜单被 `.adl-menu-scroll-area` 裁剪）：**已关闭**。`titlebar.css:321-324` 的 `.adl-hamburger__dropdown .adl-menu-scroll-area:has(.adl-hamburger__submenu) { overflow: visible; }` 仍在；`browser-toolbar-collapse.test.ts:186-198` 用 `ruleBody` 校验终端与 Hamburger 两条放行规则；进度 P4 的 ui-probe 证据（progress:149）确认二者展开态内层 overflow 计算为 `visible`。
- F2（medium，`.adl-browser-landing` 的 layout containment 限制行内 fixed 弹窗）：**已关闭**。`BrowserLandingPage.css:1-17` 中 root 仅 `position/inset/overflow`，`container: browser-landing / inline-size` 移到 `.adl-browser-landing__container`；`BrowserLandingPage.tsx:430-462` 仅包 content/footer，两个 `.adl-prompt-modal`（525-625、627-687）及 `LandingVolumeControl` 仍在 container 之外；progress:151 计算样式确认 root `container-type: normal`、wrapper `inline-size`、modal fixed 宽 1416px 等于视口。
- F3（medium，CSS 守卫用例违反判断项 22 / 空断言）：**已关闭**。两套 CSS 测试均改用 `styles/testing/cssRules.ts` 的 `findRuleGroups/listRuleGroups/ruleBody` 按 `@container` 块提取规则体；`browser-toolbar-collapse.test.ts:60-69,120-125` 对 `display:none` 违规给出 `['190:.x']` 正向对照；DOM 包裹断言为精确 `<div className="adl-tool-context__browser-mid">` / `-inner`（72-79）；`white-space: nowrap`、`flex-shrink: 0` 等均对应本次新增规则体，删除性推演可触红。
- F4（medium，折叠态控件仍可键盘聚焦）：**已关闭**。`browser-toolbar.css` 每个阈值规则同时设 `visibility: hidden` 与 `visibility 0s linear var(--duration-200)`，展开侧基线设 `visibility: visible` + `visibility 0s linear 0s`；测试 `expectHiddenDrawerBody`（`browser-toolbar-collapse.test.ts:52-58,101-115`）逐条断言；progress:150 计算值确认各分档 `visibility:hidden opacity:0 max-width:0 pointer-events:none`。`pointer-events: none` 在收起延迟 200ms（visibility 仍为 visible）期间仍有作用，非冗余。
- F5（medium，CSS/主题改动缺 `getComputedStyle` 证据）：**已关闭**。progress:146-151 附 `ui-probe.mjs` 亮/暗两套主题对滚动条（宽/定位/thumb 圆角与 3px 静态、两主题颜色、水平 bar 高 8px）、`.adl-menu-scroll-area`、终端/Hamburger 展开 overflow、工具栏 160/100/40px 分档与 transition、Landing root/wrapper container-type、`.adl-prompt-modal` fixed 宽度及 200px/400px 窄态布局的计算值。
- F6（low，`useRevealScrollbar.test.tsx:139` 过期注释）：**已关闭**。注释已更新为「横轴几何走 thumbLength/thumbOffset；RevealScrollbar 横轴消费 thumbStyle。」，与 `useRevealScrollbar.ts:21-26,224-228` 及 `RevealScrollbar.tsx:20-34` 一致。

## 新增发现

- 无。R2 清理面复核（死代码 / 冗余守卫 / 诊断日志 / 修复引入回归）：
  - 本 scope diff 未新增 `console.log`/`debugger` 等诊断输出；
  - 新增工具函数/组件均为使用中：`MenuScrollArea` 被各菜单卡片调用，`RevealScrollbar` 的 `axis` 仅两处合法消费，`openIncomingTarget` 被 hook 与测试消费；`cssRules` 测试 helper（`containerRules`/`bodyFor`/`bodyForPart`/`drawerRules`/`ruleBodyMatching`/`expectHiddenDrawerBody`/`instantHideViolations`）均有调用；
  - `useExternalOpenSubscription.ts` 的 `bridge?.takePendingExternalOpen` 属系统边界校验、`active` 守卫用于卸载后丢弃晚到 Promise、空 target 守卫均保留合理；
  - `browser-toolbar.css` 5 组阈值抽屉规则结构一致、无残留旧 `display:none` 或失效选择器；`titlebar.css` / `terminal-panel.css` 的 `:has` 放行规则选择器与 DOM 结构一致；
  - 菜单卡片迁移未见旧滚动条样式残留（`changes-panel.css` 已删 `scrollbar-width/::-webkit-scrollbar`，`BrowserDownloadMenu.css` 已删 `overflow-y:auto`；`MenuScrollArea` host/area 样式承接）。

## 记录不修

- `MenuScrollArea.tsx:16` 的 `scrollClassName` 仍无调用方（Speculative Generality，可选清理，沿用 R1 已记录项）。
- `browser-toolbar.css` 抽屉过渡仍使用 `max-width`/`margin-right`/`flex-grow` 布局属性（收起占位所需，与 `css-architecture.md` transform/opacity 条文偏差，沿用已记录项）。
- `reveal-scrollbar.css` 横向 thumb hover 的 `top/height` 未纳入 transition（可选视觉打磨，沿用已记录项）。
- 文档/治理文件（`docs/**`、`.agents|.opencode|.trae/**`、`GLOSSARY.md` 等）事实同步不在 R1/R2 范围，留 P5（manifest 已列 10 项文档）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
