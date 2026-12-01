## 范围

- scope：terminal-canvas-layer
- phase：r1（rev6 复审，最后一跳）
- rev：6
- 快照：`.review-diffs/manifest-rev6.md`（base `b4af0f9`，8 文件）
- 审查文件（只看 rev6）：
  - `adlo/frontend/src/styles/regions/rightpanel/terminal-panel.css`（rev6 与 rev5 快照逐字节相同）
  - `adlo/frontend/src/styles/terminal-panel-layout.test.ts:1-123`
  - `adlo/frontend/src/styles/testing/cssRules.ts`（rev6 与 rev5 快照逐字节相同）
- 只读上下文：`adlo/scripts/comment-claims.mjs`（`CLAIM_PATTERN` / `NUMERIC_CLAIM_PATTERN`）、`.review-diffs/terminal-canvas-layer-r1-rev5-report.md`、`adlo/frontend/node_modules/@xterm/addon-webgl/lib/addon-webgl.js`（0.19.0，`mainDocument.createElement("canvas")` 两处：主渲染画布无类名；图层画布 `classList.add(`xterm-${i}-layer`)` + `style.zIndex`）、`adlo/frontend/node_modules/@xterm/xterm/lib/xterm.js`（核心仅创建 `xterm-decoration-overview-ruler` canvas）。
- 明确排除（记录不修）：`adlo/package.json`、`adlo/frontend/package.json`、`.../thirdPartyNotices.generated.ts`、`adlo/src-tauri/tauri.conf.json`（v0.1.2 版本号提交 `24fc54437`）；`docs/**` 交 P5。

**复核方式**：未跑测试套件、未启动服务/浏览器、未执行 `git diff/log/show`、未改源码；只读源码 + 删除性推演 + 对管道做变异推演。无端口占用、无残留进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **rev5 F1（low，负向管道只有「枚举」侧自证，「检测 + 匹配」侧无正向对照）→ 已关闭。**
  - 新增 `it('flags the historical blanket rule (guard self-check)')` 用本 bug 的原始写法 `.adl-terminal-canvas .xterm canvas { background: var(--bg-terminal); }` 走完整管道 `overlayBackgroundViolations`，断言 `['.adl-terminal-canvas .xterm canvas']`（`terminal-panel-layout.test.ts:106-114`）。这条期望值同时钉住了 `paintsOpaqueBackground` 对 `var()` 的判定与 `matches` 的正向命中：任一环节恒返 false 或漏判 `var()`，结果退化为 `[]`，与期望数组不等即红——正是 rev5 点名的失效面。
  - 共用管道未引入新的双向绕过（逐条变异推演，均不会两侧同时绿）：
    - `paintsOpaqueBackground` 恒 false / 漏判 `var()` → 自检得 `[]` → 红；真用例仍是 `[]`（绿），但自检已拦。
    - `matches` 恒 false → 自检 `[]` → 红。
    - `matches` 恒 true → 自检仍绿，但真用例会把所有带不透明底色的规则报出 → 红。
    - 管道把 overlay 换成 main → 自检绿，真用例把 `MAIN_CANVAS_SELECTOR` 本身报出 → 红。
    - 管道去掉 `paintsOpaqueBackground` 过滤 → 两侧都绿，但方向更严（多报），不构成静默失效。
    - 管道恒返 `[]` → 自检红；枚举断言（`terminal-panel-layout.test.ts:118-120`）仍独立证明枚举器读到了样式表。
  - 真用例改为 `expect(overlayBackgroundViolations(terminalCss)).toEqual([])`（`:121`），与自检共用同一实现但断言对象不同，不共享常量选择器列表，未形成「同一处断言的自我循环」。
  - `buildScreen()` 每次调用重建 DOM 不影响 `matches` 语义：fixture 为 detached 树，自检本身即证明 detached 形态下 `.adl-terminal-canvas .xterm canvas` 能命中 overlay（否则自检为红）；rev5 已用仓库自带 jsdom@26 + nwsapi@2.2.27 实测 detached 与连树结果一致，本轮无改动推翻该结论。每次重建只多一次 fixture 构造，无语义差异。
  - 真用例的 `overlay.matches(MAIN_CANVAS_SELECTOR) === false` 与主画布正向断言（`:102-103`）仍保留，选择器语义仍被锁住。

## 新增发现

- 无。

### 优化机会（不计入需修复项）

- **fixture 作用域**：detached 树的根是 `.adl-terminal-canvas`，高于该根的选择器（如 `.adl-tool-panel--terminal .xterm canvas { background: … }`、`body.dark …`）在真实页面会刷到叠加层，但不会进入 `overlayBackgroundViolations`。当前 `terminal-panel.css` 无此类写法，属既有限制（rev5 已按「守卫作用域」记录），非 rev6 回归；若要收紧，可把 host 嵌进 `.adl-tool-panel--terminal` 祖先再匹配。
- **`::` 整组丢弃**：`.a canvas, .b::before { background: … }` 会整组被 `:89` 滤掉。沿用 rev5 记录，当前库内无混合组写法。
- **at-rule 切片**：`listRuleGroups` 对 `@font-face` / `@keyframes` 帧会当作选择器返回，`matches` 抛 `SyntaxError`（响的，不是假绿）。沿用 rev5 记录，当前文件无 at-rule。

## 记录不修

- **产品 CSS 完整**：`terminal-panel.css:498-505` 仍是 `.adl-terminal-canvas .xterm canvas:not([class*='-layer'])` 加 `background: var(--bg-terminal)`；rev6 CSS 快照与 rev5 逐字节相同，未被本轮测试改动牵动。对应 `.xterm` / `.xterm-viewport` / `.xterm-screen` 的 `transparent !important` 仍在（`:438`、`:447`、`:495`）。
- **fixture 与 xterm 6 事实相符**：addon-webgl 0.19 的主渲染画布 `createElement("canvas")` 后不加类名；叠加层加 `xterm-${i}-layer` 且设内联 z-index（链接层实测量为 `xterm-link-layer` / `z-index: 2`）。测试注释（`:33-48`）与该事实逐条对得上，主画布正向断言不是虚构元素。
- **注释与门禁**：rev6 新增/改写的注释（`overlayBackgroundViolations` 文档、自检注释）未命中 `CLAIM_PATTERN`（必然/总是/永远/从不/唯一/一定/不可达/不会走到/所有…都/全部…都/都会/一律）与数字断言模式；「若 `paintsOpaqueBackground` … 或 `matches` 退化，下面的负向断言会静默通过」是条件句，其失效方向已由自检覆盖（`matches` 恒 true 的退化会让真用例变红，不属静默方向，故该句在「静默」语义下成立）。
- **测试数量与标题**：文件内 4 条用例（1 条布局 + 3 条画布分层）；自检标题承诺「报出历史 blanket 规则」，断言就是该选择器列表，标题与断言一致。
- **`process.cwd()` 锚点与 `import.meta.url` 说明**：沿用 rev4/rev5 结论，失败形态是 ENOENT（响的）。
- **`paintsOpaqueBackground` 既有边界**（`inherit/initial`、`#ffffff00` 等判为不透明）：误报方向，库内无对应写法，沿用 rev5 记录。
- **快照内 v0.1.2 文件与 `docs/**`**：见「范围」的排除说明。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
