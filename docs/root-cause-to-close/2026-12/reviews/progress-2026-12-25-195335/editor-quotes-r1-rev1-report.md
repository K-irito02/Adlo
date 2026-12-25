## 范围

- scope：editor-quotes
- phase：r1
- rev：1

审查文件（按 `.review-diffs/manifest-r1-rev1.md`）：`sharedExtensions.ts`、`CodeEditor.tsx`、`closeBracketsConfig.ts`、`editor/index.ts`、`quoteInput.behavior.test.tsx`；对照需求真源 `docs/root-cause-to-close/2026-12/progress-2026-12-25-195335.md` 事项 2。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

### 已核对且通过的要点（非 finding）

- Spec：`editorCloseBracketsLanguageData` 以 `EditorState.languageData` 将 `brackets` 收敛为 `['(', '[', '{']`，排除 `'`/`"`；`CodeEditor`（文件面板）与 `sharedExtensions`（变更面板 Inline/SideBySide 共用）均加入该扩展，覆盖需求中的三个编辑器入口。
- 行为验证：对照 `@codemirror/autocomplete` `config()` 的 `languageDataAt("closeBrackets", pos)[0] || defaults` 首项取胜逻辑，两份扩展数组里 `editorCloseBracketsLanguageData` 均排在语言扩展之前（`CodeEditor.tsx:153` 先于 `:163` 的 `...langExtensions`；`sharedExtensions.ts:52` 先于 `:60` 的 `languageCompartment.of(langExtensions)`），因此 `lang-javascript`/`json`/`python`/`sql` 自带的 `closeBrackets` 语言数据不会覆盖本次配置（已用临时 node 探针实跑确认两种顺序差异）。
- 测试有效性：`quoteInput.behavior.test.tsx` 三个用例分别从 `CodeEditor`、`InlineDiffViewer`、`SideBySideDiffViewer` 公共入口获取真实 `EditorView`，经 `insertBracket` + 普通插入路径断言引号单次只增一个字符且 `(` 仍配对；删除 `CodeEditor.tsx:153` 或 `sharedExtensions.ts:52` 会回落默认 `brackets`（含引号），`abc` 行尾两次输入得 `abc"""`，`toBe('abc""')` 等断言变红（与 `tests-ack-r1-rev1.md` 一致，探针已复核默认行为）。
- Standards：`editorCloseBracketsLanguageData` 为纯配置常量、无副作用/初始化守卫/异步状态问题；`CodeEditorProps` 在仓库内已无外部引用，随 `index.ts` 移除导出并把接口收为文件内私有，符合未发布阶段去死导出规约；`closeBracketsConfig.ts` 注释与实际行为逐句相符（默认空行一次得 `""`、`abc` 行尾两次累计 `abc"""`）；无硬编码 i18n 文本、无颜色/分层/IPC 变更。

## 记录不修

- 可选测试加固（不阻塞本次）：`expectBracketPairingStillWorks` 只断言 `(` 配对，`[`/`{` 与“带语言扩展（javascript/json/python/sql）时首项配置不被语言自带 `closeBrackets` 覆盖”的优先级目前靠实现顺序保证、未被用例锁住；可后续补断言，属可选覆盖增强而非本次需求缺陷。
- 需求真源进度文件（`docs/**`）按约定不在 R1/R2 审查范围，若与最终实现有措辞差异留 P5 统一同步。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
