## 范围

- scope：terminal-canvas-layer
- phase：r2（清理审查，rev6）
- rev：6
- 快照：`.review-diffs/manifest-rev6.md`（base `b4af0f9`，8 文件；只读 rev6）
- 审查文件：
  - `adlo/frontend/src/styles/regions/rightpanel/terminal-panel.css`（rev6 diff：`:498-505`）
  - `adlo/frontend/src/styles/terminal-panel-layout.test.ts`（rev6 diff：`:1-13`、`:32-123`）
  - `adlo/frontend/src/styles/testing/cssRules.ts`（rev6 diff：`:61-87`）
- 只读上下文（未产出 finding）：`adlo/frontend/vitest.config.ts:33`（`environment: "jsdom"`）、`adlo/frontend/tsconfig.json:10`（`esModuleInterop: true`）、`adlo/frontend/src/app/features/terminal/terminalXtermPool.ts:532`（xterm 主题 `background` 读 `--bg-terminal`）、`adlo/frontend/node_modules/@xterm/addon-webgl/src/renderLayer/BaseRenderLayer.ts:42-46`（图层 `classList.add('xterm-<id>-layer')` + `style.zIndex`，主画布无类名）、`addon-webgl/src/WebglRenderer.ts:82,100`（主画布 `createElement('canvas')` 不加类；`LinkRenderLayer(…, 2, …)`）、`@xterm/addon-webgl/src/renderLayer/LinkRenderLayer.ts:27`（`super(…, 'link', zIndex, true, …)` → 类名 `xterm-link-layer`、alpha 层）、`src/styles/*.test.ts` 同族（30+ 文件）用于核对逐文件环境指令与读取锚点惯例。
- 明确排除（记录不修）：`adlo/package.json`、`adlo/frontend/package.json`、`.../thirdPartyNotices.generated.ts`、`adlo/src-tauri/tauri.conf.json`（v0.1.2 版本号提交 `24fc54437`）；`docs/**` 交 P5。

**复核方式**：未跑测试套件、未启动服务/浏览器、未执行 `git diff/log/show`、未改源码；只读源码 + 删除性推演。无端口占用、无后台进程、无临时脚本残留。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **上一轮（R1 rev6）结论为 0 项，无遗留主表 finding。** 本轮按清理口径重新扫 rev6 三处改动面，未发现死代码、冗余守卫、调试残留或测试内重复管道演变成可修项（详见「记录不修」逐条）。
- **R1 rev6 记录的 3 条检测侧限定（fixture 作用域、`::` 整组丢弃、at-rule 切片）** → 维持已关闭/不修：本轮核对 `terminal-panel.css` 全文无 `@media` / `@keyframes` / `@supports`（`grep -n "^@|@media|@keyframes|@supports"` 零命中），三条限定在当前选择集内均无输入，不属本轮回归。
- **R1 rev6 记录 `process.cwd()` 读取锚点** → 维持不修，并补充惯例核对：`about-settings.test.ts:18` 同样用 `join(process.cwd(), 'src/styles/…')`，本文件 `path.resolve(process.cwd(), 'src/styles/…')` 与既有写法同类，不属新增偏差。

## 新增发现

- 无（清理口径下无 critical/high/medium/low）。

### 复核证据（清理项的删除性推演）

- **死代码**：`cssRules.ts` 四个导出逐一核对调用方——`findRuleGroups`（`terminal-panel-layout.test.ts:24` 等 10+ 处）、`ruleBody`（`button-semantic-standard.test.ts`、`dsh-settings.test.ts`、`workspace-settings.test.ts` 等）、`exactRuleBody`（`menu-disabled-state.test.ts`、`sticky-workspace-headers.test.ts` 等）、`listRuleGroups`（本测试 `:86`、`:119`）均有消费者，无零引用导出。测试内 `buildScreen` / `paintsOpaqueBackground` / `overlayBackgroundViolations` / `MAIN_CANVAS_SELECTOR` 全部被引用；`readFileSync`/`path`/`findRuleGroups`/`exactRuleBody`/`listRuleGroups` 五个 import 全部使用。
- **冗余守卫**：`listRuleGroups` 的 `if (selector !== '')`（`cssRules.ts:81`）**不可删**——空选择器传给 `Element.matches` 会抛 `SyntaxError`（`terminal-panel-layout.test.ts:91`），删除会把「跳过分片」变成「整表断言抛错」。`paintsOpaqueBackground` 的 `last === undefined` 与 `buildScreen` 的 `if (!main || !overlay) throw` 同时承担 TS 收窄，非恒真死判断。
- **调试残留**：三个文件 `grep -n "DBG-|console\.|debugger|\.only\(|\.skip\(|FIXME|XXX"` 零命中；`terminal-panel.css:329` 的 `TODO(touch)` 是 pre-existing 设计待办（触屏无 hover），不在 rev6 diff，且是有效记录，不属调试残留。
- **命名/位置**：`src/styles/*.test.ts` 平铺 + 共享真源 `src/styles/testing/cssRules.ts` 与同族 30+ 文件一致；`listRuleGroups` 与 `findRuleGroups` 同前缀命名，签名差异（全表 vs 按选择器）由文档区分。
- **注释事实复核（只核代码注释，不核 docs）**：CSS 注释「`BaseRenderLayer` 以 `xterm-<id>-layer` 命名并加 `z-index: 2`，如链接层 `.xterm-link-layer`」与 addon-webgl 源码逐条相符（`BaseRenderLayer.ts:43-44`、`WebglRenderer.ts:100`、`LinkRenderLayer.ts:27`）；「这些层只画局部内容、其余像素全透明」与 `LinkRenderLayer` 传 `alpha=true`（`_initCanvas` 走 `getContext('2d', { alpha: true })`）相符；「底色与 xterm 主题 background 同源（--bg-terminal）」与 `terminalXtermPool.ts:532` 相符；测试注释「主画布无类名」与 `WebglRenderer.ts:82`（`createElement('canvas')` 后不加类）相符。未见注释承诺多于实现。

## 记录不修

- **`paintsOpaqueBackground` 的零透明分支**（`terminal-panel-layout.test.ts:76`）：`rgba/hsla(…, 0)` 分支在 `terminal-panel.css` 与自检输入下都无覆盖输入（全文件 `background` 只有 `var()` / `transparent` / `color-mix(… transparent)` 三种形态）。判为有意的容错（避免将来 `background: rgba(0,0,0,0)` 被误报成不透明），不是死代码，故不删；若要收紧可补一条自检用例。
- **断言重叠**：`terminal-panel-layout.test.ts:103` 的 `overlay.matches(MAIN_CANVAS_SELECTOR) === false` 与 `:121` 的 `overlayBackgroundViolations(terminalCss) === []` 覆盖同一失效面。保留：前者让「只落主画布」这条用例自足可读，删除只省一行断言但降低定位精度。
- **`// @vitest-environment jsdom`（`:1`）与全局默认同值**：`vitest.config.ts:33` 已是 `environment: "jsdom"`，该指令技术上冗余；但本目录其余测试均逐文件显式声明环境（30+ 处 `// @vitest-environment node`），显式与被测代码需要 DOM 这一事实绑定更稳，属风格取舍，不列为需修复。
- **两套解析器共存**（`cssRules.ts:8` vs `:70`，Duplicated Code 气味）：`listRuleGroups` 是正则全表扫描，`findRuleGroups` 是子串 + 花括号深度扫描，边界逻辑各写一份。合并需改动 30+ 既有调用方并重跑全量样式测试，本阶段风险大于收益；两者语义已被本轮用例双向锁定（`:115`、`:121`），漂移会变红。
- **`file-tree-lines.test.ts:25-` 仍有一份 `findRuleGroups` 逐字副本**，与 `cssRules.ts:2` 模块注释「单一真源，测试文件禁止再复制本实现」不一致。属 pre-existing、不在 rev6 diff、不在本 scope，本轮不改；如需清理应单开一轮把它切到共享实现。
- **快照内 v0.1.2 文件与 `docs/**`**：见「范围」的排除说明（P5 处理）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
