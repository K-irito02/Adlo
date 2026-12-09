## 范围

- scope：plugin-panel
- phase：r1
- rev：4
- 快照：`.review-diffs/manifest-rev4.md`（base `111fb183eb00a7aeefcb586f94813504ca52a32b`）
- 本次定向复核只审 rev3 的三条 finding 与「本轮修复有没有引入回归」；工作树源码为判定基准（快照时间戳异常见文末说明）。
- 本轮实际被修复的文件（mtime 2026-12-09 05:52）：`adlo/frontend/src/styles/plugin-panel-shell.test.ts`、`adlo/frontend/src/styles/regions/rightpanel/files-panel-core.css`；其余 plugin-panel scope 文件未动。
- 只读上下文：`regions/rightpanel.css`（`:4`/`:5` 的 import 顺序）、`regions/rightpanel/{files-panel,files-navigator,tree-shared,files-panel-list}.css`、`PluginsPanel.tsx`（`:645-754` DOM）、`PluginList.tsx`/`PluginTree.tsx`（`CustomScrollArea` 用法）、`styles/testing/cssRules.ts`（`ruleBody` 口径）、`PluginTree`/`PluginList` 的 `.adl-empty-hint adl-plugin-tree__empty-hint`。

实跑命令与结果（未跑 `check:changed` / 全量 vitest / cargo test）：

- `npx prettier --check src/styles/plugin-panel-shell.test.ts src/styles/regions/rightpanel/files-panel-core.css` → **exit 0**（`All matched files use Prettier code style!`）；同目录 `plugin-panel-{primary,tree-reuse,row-details}.test.ts` 一并检查，同样通过。
- `npx vitest run src/styles/plugin-panel-shell.test.ts --reporter=dot` → **1 file / 8 tests passed**。
- `npx vitest run src/styles/{plugin-panel-row-details,plugin-panel-primary,plugin-panel-tree-reuse,rightpanel-toolbar-collapse,status-filter-consistency,resize-handle-stacking}.test.ts` → **6 files / 44 tests passed**（消费同一份 `files-panel-core.css` 的其余守卫，确认注释改动无回归）。
- `pnpm --dir adlo run check:comment-claims` → `[comment-claims] ok`（exit 0）。
- `node scripts/check-css-cascade.mjs` / `check-css-globals.mjs` / `check-css-vars.mjs`（在 `adlo/` 下）→ 三个均 OK（exit 0）。
- 删除性推演用 `$env:TEMP` 一次性脚本复算 `ruleBody` 口径：把内容区规则的 `display: flex / flex-direction: column / overflow: hidden` 换成 `display: block` 后，三条正向断言全部变红（见 N1 证据）。
- 未启动 dev server / 浏览器 / CDP，未占用任何端口，无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **rev3-N1（medium，describe JSDoc 与断言相反）→ 已关闭。**
  - 现 JSDoc（`plugin-panel-shell.test.ts:15-28`）逐句对照断言：
    - `:21-22`「导航内容区**自己不滚动**（`overflow: hidden`）：滚动交给内层 `CustomScrollArea`」↔ `:53-57` 断言 `display: flex` + `flex-direction: column` + `overflow: hidden` + `not.toContain('overflow-y: auto')` —— 一致；`CustomScrollArea` 确为内层滚动实现（`PluginList.tsx:308`、`PluginTree.tsx:440` 均以 `shellClassName="adl-multitree"` 渲染）。
    - `:25-27`「去掉 `display:flex` 后…；内容区去掉 `display:flex; flex-direction:column` 后内层滚动容器高度退化为 auto（列表模式滚不动、只被裁切）」↔ 同文件断言与 `files-panel-core.css:410-417` 的 CSS 注释同口径；内层 `.adl-multitree { flex: 1; min-height: 0 }`（`files-panel-list.css:13-19`）确实需要 flex 列父级才能算出可滚动高度，`.adl-multitree-scroll { height: 100% }`（同文件 `:3-11`）才有确定高度 —— 一致。
    - 旧的两句反向表述（「内容区可滚动」「去掉 `overflow-y:auto` 后长列表被裁切」）已从 JSDoc 与 `:24-27` 中消失。
  - 删除性推演（实证）：把 `files-panel-core.css:418-424` 规则体的 `display: flex; flex-direction: column; overflow: hidden` 换成 `display: block` 再跑一次 `ruleBody`，`display: flex` / `flex-direction: column` / `overflow: hidden` 三条断言全部不成立 → 用例会变红；删掉整条规则同理（`ruleBody` 返回 `null`，`toContain` 抛错）。守卫非空断言。
  - 补充核对 JSDoc 其余三条：flex 行 + `--adl-files-nav-width` inline 变量（`PluginsPanel.tsx:646` 写入、`files-panel-core.css:395-400` 消费）成立；折叠时整段不渲染导航列（`PluginsPanel.tsx:649`）与 `PluginsPanel.test.tsx:453-464` 的 DOM 断言一致；`min-height: 40px`（`:427-429`）与其它面板同高。
- **rev3-N2（medium，`it(...)` 与 `const toolbar` 并成一行致 Prettier 不过）→ 已关闭。**
  - 现 `plugin-panel-shell.test.ts:69-72` 已拆行（`it('keeps the first-row toolbar…', () => {` 换行后 `const toolbar = ruleBody(…)`），`npx prettier --check` 该文件 exit 0。
- **rev3-N3（low，`files-panel-core.css` 加载路径方向写反）→ 已关闭。**
  - 现注释（`:1313-1317`）：「`files-panel.css`（`@import` 本文件）先、`files-navigator.css`（`@import` 共享树样式）后，共享规则因此**晚于**本文件生效」——与实际链路相符：`regions/rightpanel.css:4` 先 `files-panel.css`（其 `:7` `@import './files-panel-core.css'`），`:5` 后 `files-navigator.css`（其 `:1` `@import './tree-shared.css'`）；`files-panel.css` 的 import 列表确实不含 `files-navigator.css`（父子关系与顺序都写对了）。
  - 同段其余事实也成立：`.adl-empty-hint` 的 `padding: var(--space-4) var(--space-2)` = `16px 8px`（`tree-shared.css:223-226` + `tokens.css` `--space-4: 16px; --space-2: 8px`），与注释「`getComputedStyle` 实测 `padding: 16px 8px`」一致；两段选择器（0-2-0）高于单类（0-1-0），「提高一段特异性与加载顺序无关」成立。

## 新增发现

- 无。（本轮两处改动均为注释/格式修复：`files-panel-core.css` 只改注释文字、规则体未动；`plugin-panel-shell.test.ts` 只拆行，未增删断言。）

## 记录不修

- **JSDoc `:25` 的成因描述略不精确（pre-existing，非本轮引入）**：删掉 `.adl-tool-surface--plugins` 的 `display: flex` 后，元素仍匹配基类 `.adl-tool-surface` 的 `display: grid; grid-template-columns: 56px 220px minmax(0, 1fr)`（`files-panel-core.css:334-339`），导航列会掉进 56px 轨道（其 `width` 仍是 180px 而溢出）、主区被挤进 220px，而非纵向堆叠。断言仍会变红（`:34` `toContain('display: flex')` 失败），「删掉就出错」成立，只是理由措辞不准。该句为 rev3 之前既有文本、本轮原样搬回，不阻塞；若要严格逐句相符可把「两区不再并排」改为「退回基类三列 grid、导航列挤进 56px 轨道」。
- **`text-align: left` 无守卫（rev3 已记录，未变）**：`files-panel-core.css:1321` 删掉后 `plugin-panel-shell.test.ts:60-67` 只断言 `margin`/`padding`，不会变红（空态回落基类居中）。属可选加固，本轮未动该行。
- **rev3「记录不修」其余项复核**：`.adl-plugin-list__logo--removed` 的 `grayscale`/`opacity` 无守卫、`:not(.is-removed)` 无守卫、`data-mode` 无 CSS 消费者、`.adl-plugin-search .adl-multitree` 与基类同值、`restorableBuiltins` 取舍 —— 本轮未触碰对应文件/代码，结论维持不变，不重复展开。
- **快照编号与时间戳异常（提交给主代理，不是代码问题）**：`.review-diffs` 里 `manifest-rev4.md`（5:05）早于 `manifest-rev3.md`（5:55），且 `adlo_frontend_src_styles_regions_rightpanel_files-panel-core.css-rev4.diff` 不含本轮修好的加载顺序注释、`…-rev3.diff` 才含（`plugin-panel-shell.test.ts` 同理：rev4 只有测试体那一 hunk，rev3 另含 JSDoc hunk）。即「rev4 快照」记录的是修复前状态、「rev3 快照」才是修复后状态，编号顺序与生成顺序相反。本次判定以工作树源码 + 实跑为准，未受影响；若门禁按 rev4 快照核对，请注意该快照早于本轮修复。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
