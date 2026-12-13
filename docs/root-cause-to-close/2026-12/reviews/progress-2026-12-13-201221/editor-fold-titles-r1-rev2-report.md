## 范围

- scope：editor-fold-titles
- phase：r1
- rev：2
- 本轮相对 rev1 的唯一变化：两处注释更新（`FoldTooltipOverlay.tsx` 的 `nativeTitles` JSDoc、`nativeFoldTitles.test.ts` 的文件头注释）；其余文件与 rev1 逐字节相同。
- 审查方式：源码 + 删除性/一致性推演，未跑测试套件、未用 `git diff/log/show`。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev1 对本 scope 给出零 finding，无主表条目需要关闭或复核。
- 本轮为增量复审，仅核两处新注释是否引入回归/契约错误，并确认 rev1 结论未退化。

## 新增发现

- 无。

### 核对证据（不构成 finding）

1. `FoldTooltipOverlay.tsx:20-24` 新 JSDoc 逐句与代码相符：
   - "折叠箭头…交给浏览器"：`cmFoldGutter.ts:24-26` 在 `this.title` 存在时写 `marker.title = this.title`，由浏览器渲染原生 title。
   - "`…` 占位符交给浏览器"：`useFoldTooltipState.ts:122` 的 `if (!nativeTitles)` 守卫使原生模式下不创建移除占位符 title 的 `MutationObserver`（原生 title 得以保留）；`nativeFoldTitles.test.ts:32-36` 断言该分支与 `new MutationObserver` 共存。
   - "不渲染自定义 tooltip"：`FoldTooltipOverlay.tsx:161` 的 `nativeTitles ? null : <FoldTooltipContent .../>` 在原生模式直接跳过自定义浮层。
   - "文件面板 CodeEditor 与变更面板的 diff viewer 都走该模式"：被枚举的两类消费者均传入 `nativeTitles`——`CodeEditor.tsx:275`、`InlineDiffViewer.tsx:319`、`SideBySideDiffViewer.tsx:371-372`。属对命名对象的枚举，不是覆盖未枚举场景的绝对量词，可由代码证明。
   - 新注释不含 必然/永远/都会/唯一/所有…都 等不可证明的绝对断言。

2. `nativeFoldTitles.test.ts:1-4` 新文件头注释与测试内容一致：
   - "折叠箭头（gutter marker）与折叠占位符（`…`）走浏览器原生 title，而不是项目自定义 tooltip" 由本文件用例覆盖（:11-13 gutter marker title、:32-36 占位符 title 保留），措辞为 guard 的职责描述，无绝对断言。
   - "文件面板的对应接线见 nativeFoldTitles.codeEditor.test.ts"：该文件存在且确实断言 `CodeEditor.tsx` 的 foldTitles 接线，引用有效，非失效引用。
   - 已删除的过期说法（"代码编辑器保持原样/自定义 tooltip"）在本文件与 scope 内其他文件均未残留；全 features 目录回扫命中的 `保持原样/专用` 均属无关域（center/browser/storage 等）或本就正确的"自定义 tooltip 路径"说明。

3. 未引入语义错误或 i18n 冲突：两处注释未引用任何具体文案或 i18n key，不触碰展示文本；无「名称随状态变化」等 a11y 影响。

4. rev1 结论未退化（CodeEditor.tsx 逐项确认）：
   - 三条 foldTitles 接线仍在：`:127`（传给 `useFoldMarkerAutoHide`）、`:154`（初始 `createFoldGutterExtension(foldTitles)`）、`:203`（reconfigure）；分别与 `nativeFoldTitles.codeEditor.test.ts:13-14` 的 `toHaveLength(2)` 与 auto-hide 断言一致。
   - `nativeTitles` 仍在：`:275` `<FoldTooltipOverlay view={editorView} nativeTitles />`。
   - i18n key `changesCollapseToLine`/`changesExpandToLine` 在 `:114-115` 使用，两个 locale 均存在（`en-US/changes.ts:195-196`、`zh-CN/changes.ts:188-189`），占位符 `{line}` 与 `formatT(t, key, { line })` 一致（`formatT.ts:9-11` 用 `Object.hasOwn` + `/\{(\w+)\}/g` 替换）。
   - 占位符 title 保留逻辑（`useFoldTooltipState.ts:122,162,194`）与 `cmTheme.ts:493` 的 `unfold: phrases.unfold` 映射未变。

## 记录不修

- 两处位于本 rev 清单之外、且不属于 editor-fold-titles scope owner 的邻近注释仍写"变更面板"，语义已不完整（文件面板现同样传 `foldTitles`）：`cmFoldGutter.ts:23`"（变更面板要求，不再走项目自定义 tooltip）"、`useFoldMarkerAutoHide.ts:49`"折叠箭头的原生 title 文案（变更面板）"。它们非本 rev 改动、非本 scope 文件（scope ownership 未归属），且 rev1 已审过该特性并给零 finding；按范围约束不在本轮主表产出 finding。建议主代理在后续针对 editor 目录的专门 rev 或 P5 统一同步时顺带校正（例如改为"原生 title 由浏览器渲染"、去掉"(变更面板)"限定）。此处仅作观察记录，不计入需修复项。
- `docs/root-cause-to-close/2026-12/progress-2026-12-13-201221.md` 等文档不在 R1/R2 范围，事实/措辞漂移留 P5 同步，不计入需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
