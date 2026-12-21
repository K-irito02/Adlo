## 范围

- scope：seam-hairline
- phase：r1
- rev：2
- 审查文件：`adlo/frontend/src/styles/themes.css`、`adlo/frontend/src/styles/regions/rightpanel/files-panel-core.css`、`adlo/frontend/src/styles/seam-hairline.test.ts`、`adlo/frontend/prototype/seam-color/index.html`（本轮 `r1-rev2` 最新完整快照 diff 与只读上下文；其他 scope 只读不产出 finding）。
- 核对结果：亮/暗两套 `--seam-hairline` token 与用户选定的 E 极光渐变（蓝/紫/琥珀、亮 38/30/34、暗 36/30/30）一致；`.adl-rightpanel` 为透明 3px border 占位，`::before` 绝对定位整高 3px（`top: 0; bottom: 0; left: -3px; width: 3px`）绘制渐变、`pointer-events: none`；悬停/拖拽高亮仍由 `z-index: var(--z-raised)` 的 resize-handle `::before` 覆 `--text-secondary`；折叠由 `.adl-rightpanel--collapsed::before { display: none }` 承担；测试新增整高断言与亮暗 token 用例；原型说明已同步最终实现。未运行测试套件、未启动服务或探针端口。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`seam-hairline.test.ts:54-62` 已对 `.adl-rightpanel::before` 断言 `content:`、`position: absolute`、`top: 0`、`bottom: 0`、`left: -3px`、`width` 3px、`background: var(--seam-hairline)`、`pointer-events: none`；删除 `position/top/bottom` 任一声明首用例即变红；控制台实测的 CSS 整高覆盖（`files-panel-core.css:24-33`）与断言一致。
- F2 已关闭：`files-panel-core.css:16-18` 的 `transition` 已移除无生产者的 `border-color` 项（仅保留 `background-color` / `color`）；折叠态 `:120-126` 已删除 no-op 的 `border-left-color: transparent`，仅保留 `overflow: hidden` 与 `::before { display: none }`；`seam-hairline.test.ts:21` 契约注释与 `:132-135` 折叠用例已同步为只断言 `::before` 的 `display: none`，基础态透明 border 占位仍由 `:48` 锁定。
- F3 已关闭：原型说明 `prototype/seam-color/index.html:795-806` 已改为 `.adl-rightpanel` `border-left: 3px solid transparent` + `::before` `background: var(--seam-hairline)`、悬停 `resize-handle::before` `var(--text-secondary)`、折叠 `.adl-rightpanel--collapsed::before → display: none`；`:807-813` 伪代码已改为亮/暗 `--seam-hairline` 渐变停靠点（38/30/34 与 36/30/30），与 `themes.css:106-111,465-470` 最终 token 数值一致；E 变体 note `:971` 亦写明 `.adl-rightpanel::before` 绘制 3px 整高发丝。

## 新增发现

- 无。本轮修复（整高断言、删除 no-op 声明、注释与原型同步）未引入回归：未改动的折叠/悬停/命中几何规则保持原状；新增 token 用例经删除性推演（改任一停靠点或删掉亮/暗任一 `--seam-hairline` 定义）会变红；注释与实现逐句相符；E 极光渐变属用户明确选定（进度文件事项 2），不按「擅自使用 accent 系」报违规。

## 记录不修

- 原型 HUD 的「默认 · 发丝线」色块 `.sc-swatch__chip` 使用 `var(--sc-seam)`（`prototype/seam-color/index.html:597`、`:896`），而 `--sc-seam` 只定义在 `.sc-shell` 及其后代选择器上（`:75-85`、`:28-72`），HUD 是 `.sc-shell` 兄弟节点，该自定义属性在 HUD 内未继承、色块将退回无效/透明。属 rev1 起即存在的一次性原型展示瑕疵（不参与打包，不影响产品契约，也非本次修复引入），按复审收敛约定不列入主表；如后续复用该原型可顺手把 `--sc-seam` 移到 `:root`/HUD 作用域。
- 原型 `:809`/`:812` 伪代码把 `color-mix(in srgb, var(--accent) N%, transparent)` 简写为 `accent N%`（停靠点与百分比数值已与实现一致）；属原型示意省略，不构成产品契约误导。
- `adlo/frontend/prototype/README.md` 原型清单表未登记 `seam-color/`（文档，留 P5）。
- `docs/root-cause-to-close/2026-12/progress-2026-12-21-223418.md` 事项 2 的「状态/原型（待用户挑选）」仍为选型前措辞（文档，留 P5）。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
