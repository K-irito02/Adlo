## 范围

- scope：editor-fold-titles
- phase：r2
- rev：1
- 本轮归属文件（manifest `--scopes`，4 个）：`adlo/frontend/src/app/features/editor/CodeEditor.tsx`、`adlo/frontend/src/app/features/editor/FoldTooltipOverlay.tsx`、`adlo/frontend/src/app/features/editor/nativeFoldTitles.codeEditor.test.ts`、`adlo/frontend/src/app/features/diff-viewer/nativeFoldTitles.test.ts`。
- 需求真源：`docs/root-cause-to-close/2026-12/progress-2026-12-13-201221.md` 事项 2（文件面板折叠控件改用系统原生 title）。
- 审查方式：读源码 + r2-rev1 快照 diff + 删除性/一致性推演；未跑测试套件、未用 `git diff/log/show`、未启动 dev server/浏览器。
- R2 为清理轮，按 checklist 逐项覆盖（诊断日志 / 死代码与冗余守卫 / FoldTooltipOverlay 残留 / 测试空转与失效注释 / 两处新注释更准确写法），即使 R1 rev2 已零问题仍完整派发。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev1、R1 rev2 对本 scope 均给出零主表 finding（报告 `editor-fold-titles-r1-rev1-report.md` / `editor-fold-titles-r1-rev2-report.md`），无上轮条目需要关闭或复核。
- R1 rev2 的两条「记录不修」（`cmFoldGutter.ts:23`、`useFoldMarkerAutoHide.ts:49` 仍写"变更面板"）非本 scope 归属、非本轮 diff，本轮同样只作只读观察，不升级。
- 本 rev 的 r2-rev1 快照逐字节等同 R1 rev2 的最终代码（注释修正已含），无新引入的回归或契约错误。

## 新增发现

- 无（主表为空）。详见下方「关键核查（不构成 finding）」与「记录不修」。

### 关键核查（逐项覆盖清理轮 checklist，均无 finding）

1. **诊断日志**：`grep 'DBG-|console.(log|debug|warn|error)|TODO|FIXME|XXX'` 扫 `features/editor/**` 与本 scope 四个文件，零命中；r2-rev1 diff 未引入任何 `DBG-xxxx` 或裸 console 日志。无应删/应降级的诊断日志。
2. **死代码 / 冗余守卫 / 根因修后多余的防御**：本轮新增的 `foldTitles`（`CodeEditor.tsx:112-118`）三处接线均被真实消费——`:154` 初始 gutter、`:202-204` reconfigure、`:127` auto-hide 入参；`useMemo` 依赖 `[t]` 完整（:165/:208），无空转。`nativeTitles` 在 `CodeEditor.tsx:275` 仅出现一次且被 `FoldTooltipOverlay` 实际读取。无新增冗余守卫。
3. **FoldTooltipOverlay 残留（重点核）**：确认原生模式下 `tooltip` / `tooltipRef` / `useFoldTooltipPosition` 计算 / `FoldTooltipContent` 渲染分支确为空转——`useFoldTooltipState(view, true)` 的 `setTooltip` 全在 `if (result && !nativeTitles)`（:194）与 `if (placeholder && !nativeTitles)`（:162）分支内，`tooltip` 恒为 null；`useFoldTooltipPosition(null, tooltipRef)` 首行即 `if (!rect) return null`（useFoldTooltipPosition.ts:322）；`:161` 的 `nativeTitles ? null : <FoldTooltipContent .../>` 恒走 null 分支。但四处调用方（CodeEditor.tsx:275、InlineDiffViewer.tsx:319、SideBySideDiffViewer.tsx:371/372）全部传 `nativeTitles`，此为本次改动使旧路径「变为」死代码，而非本轮引入；删除需跨文件重构（含 useFoldTooltipState.ts / useFoldTooltipPosition.ts / FoldTooltipContent.tsx）并同步 `nativeFoldTitles.test.ts:32-36` 的守卫断言，超出本轮最小变更与 scope，不触发行为/事实错误，按「记录不修」处理（见下）。
4. **测试包装层空转 / 失效文案**：`nativeFoldTitles.codeEditor.test.ts` 两条用例删除性推演成立——删任一 `formatT` 行 / 任一 `createFoldGutterExtension(foldTitles)`（:13 `toHaveLength(2)`）/ auto-hide 的 `foldTitles` 实参（:14）/ JSX `nativeTitles`（:18，全文件唯一出现点）均变红；标题"（initial + reconfigure) and auto-hide"与三组断言一一对应。`nativeFoldTitles.test.ts` 五条用例均为源码级守卫，`read()` 包装层有真实断言，无空转。
5. **失效注释 / 重复 i18n key**：两处刚修正注释经独立复核仍准确（下条）；`changesCollapseToLine` / `changesExpandToLine` 在 `CodeEditor.tsx:114-115` 与 `useFoldTooltipPosition.ts:111/128/162` 的重复引用属原生标题路径与自定义浮层路径各自本地化同一文案，合法复用，无冲突/无硬编码展示文本。
6. **两处新注释是否还有更准确写法**：
   - `FoldTooltipOverlay.tsx:20-24` JSDoc 逐句与实现相符："折叠箭头/`…` 占位符交给浏览器"由 `cmFoldGutter.ts:24-26`（`marker.title = this.title`）与 `useFoldTooltipState.ts:122` 的 `if (!nativeTitles)` 守卫保证；"不渲染自定义 tooltip"由 `:161` 恒走 null 分支保证；"文件面板 CodeEditor 与变更面板的 diff viewer 都走该模式"是对四个命名调用方的枚举（均有代码证明），非不可证伪的绝对量词。无更准确且更简短的必需改写。
   - `nativeFoldTitles.test.ts:2-4` 文件头与用例覆盖（:11-13 marker title、:32-36 占位符 title 保留）一致；"文件面板的对应接线见 nativeFoldTitles.codeEditor.test.ts"为有效引用（目标文件存在且确有接线断言）。旧说法"代码编辑器保持原样/自定义 tooltip"在本 scope 四文件均已清零。无漂移。
7. **右键上下文菜单（不标项）**：`FoldTooltipOverlay.tsx:42-157` 的 contextmenu 处理器、`FoldContextMenu` 渲染与 `useFoldTooltipState.ts` 的 `captureMouseDown` 折叠点击未被 `nativeTitles` gating，原功能完整，未审为 finding。

## 记录不修

- **FoldTooltipOverlay 原生模式下的自定义 tooltip 残留（低，清理项 / 跨文件）**：`FoldTooltipOverlay.tsx:31-32` 的 `const { tooltip, tooltipRef } = useFoldTooltipState(view, nativeTitles)` 与 `useFoldTooltipPosition(tooltip?.rect ?? null, tooltipRef)`、以及 `:161-167` 的 `FoldTooltipContent` 渲染分支与对应 import（`:9`、`:15`），在本轮之后所有生产调用方都传 `nativeTitles` 的情况下恒为空转（`tooltip` 恒 null、position 恒 null、分支恒走 null）。核实：全仓 `FoldTooltipOverlay` 仅 4 处使用且全部带 `nativeTitles`（CodeEditor.tsx:275、InlineDiffViewer.tsx:319、SideBySideDiffViewer.tsx:371/372），`nativeTitles=false` 默认分支无生产者。删除它不改变可观察行为、不涉及 i18n/文案，属可选清理；但完整移除需跨文件重构 useFoldTooltipState/useFoldTooltipPosition/FoldTooltipContent，并同步 `nativeFoldTitles.test.ts:32-36`（该用例专门钉住 `if (!nativeTitles)` 与 `new MutationObserver`），已超出本次最小变更与 scope 归属。建议主代理另起专门的 editor 折叠重构 rev 或交 P5 处理，不升级为 finding。
- **只读邻近注释漂移（超 scope，与 R1 rev2 同类）**：`useFoldTooltipState.ts:119` 仍写"原生 title 模式（变更面板）"，现实为文件面板 CodeEditor 亦走该模式；该文件不在本 scope 归属，且与 R1 rev2 已记的 `cmFoldGutter.ts:23` / `useFoldMarkerAutoHide.ts:49` 同属"变更面板"措辞收窄问题。交主代理在 editor 目录专门 rev 或 P5 统一校正，不进主表。
- `docs/root-cause-to-close/2026-12/progress-2026-12-13-201221.md` 等治理/文档文件不在 R1/R2 范围（含 P4 审查/P5 表态表待更新），事实与措辞漂移留 P5 同步，不进主表。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
