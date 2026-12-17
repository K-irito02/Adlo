## 范围

- scope：browser-narrow-ui
- phase：r1
- rev：2
- 审查文件：`BrowserLandingPage.css`、`LocalPortSection.css`、`ShortcutGrid.css`、`browser-webview.css`（只读对照）、`regions/rightpanel/browser-toolbar.css`、`browser-landing-min-width.test.ts`、`browser-landing-narrow.test.ts`（删除）、`browser-toolbar-collapse.test.ts`
- 说明：只做只读审查与删除性推演，未运行测试套件，未启动 dev server/浏览器；仅核对 rev2 完整快照与工作区源码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（medium）：已关闭。`browser-toolbar-collapse.test.ts:164-180` 新增正向对照：把历史隐藏写法（`max-width: 0; opacity: 0; visibility: hidden; pointer-events: none`）喂给同一 `containerHideViolations` 管道并断言逐条报出，同时 `:182-188` 验证紧凑态仅预览 `display: none` 不被误报；选择器判定不再使用 `rule.selector.includes(...)` / `ruleBodyMatching` 子串猜测，改为 `normalize(rule.selector) ===` 完整归一化选择器匹配（`exactNormalizedRule` 与 `COMPACT_PREVIEW_SELECTOR` 白名单），规则枚举统一来自 `styles/testing/cssRules.ts` 的 `findRuleGroups` / `listRuleGroups`。`expect(violations).toEqual([])` 不再空转：提取器坏掉或规则消失时正向对照失败，且同文件 `keeps the center address box...` 同时锁定容器查询标题集合。
- F2（medium）：已关闭。`browser-landing-min-width.test.ts:28-32,62-73` 已改为经 `cssRules.ts` 的 `findRuleGroups(css, LANDING_CONTAINER_PREFIX)` 做注释感知的结构化枚举，裸字符串 `not.toContain('@container browser-landing')` 已删除；`:67-73` 用历史写法 `@container browser-landing (max-width: 320px) { ... }` 作为正向对照，断言同一枚举管道返回 1 条。
- F3（low）：已关闭。`browser-toolbar.css:280-282` 注释已降级为与实测范围一致的限定表述「中心最小显示宽度（360px，含 1 个插件图标时中段约 187px）下……使引擎图标与复制/收藏按钮在该宽度下完整显示；插件图标更多或中段更窄时由中段 overflow 裁剪」，不再有「始终可见」类绝对断言。
- F4（low）：已关闭。`browser-toolbar.css:255-259` 的 `opacity: 1` / `visibility: visible` 两条 no-op 声明已随旧的隐藏/过渡声明一并删除；`browser-toolbar-collapse.test.ts:191-211` 用例标题改为 `keeps layout constraints for the middle zone and fixed controls`，断言只覆盖布局约束（`display/width/min-width/flex-shrink/margin-right/flex`），与标题一致，不再锁样式不变量。
- 记录不修可选清理（`.adl-browser-landing__container` 孤立 `container: browser-landing / inline-size`）：已处理。`BrowserLandingPage.css:13-22` 已删除该 `container` 声明，`browser-landing-min-width.test.ts:46-49` 已移除对应断言，仅保留 `display: flex` / `flex-direction: column` 与 TSX 容器类名对照。

## 新增发现

- 无。

### 记录不修

- `docs/root-cause-to-close/2026-12/progress-2026-12-17-150049.md`：属 `docs/**`，P4 不审，留 P5 统一核对；本轮实现与测试未发现需在该报告裁决的漂移。
- `adlo/frontend/src/styles/regions/rightpanel/browser-toolbar.css:16-21,30,38`：既有地址栏规则的 `opacity` 过渡与 `opacity: 1` 默认声明在当前文件已无 `opacity: 0` 对应规则（本轮旧分档隐藏规则删除后成为孤立过渡），属纯清理项、无行为影响；本轮未改动这些行，记录为可选清理，不计入主表。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
