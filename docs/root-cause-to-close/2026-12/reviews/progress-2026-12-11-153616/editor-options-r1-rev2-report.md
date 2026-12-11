## 范围

- scope：editor-options
- phase：r1
- rev：2
- 复核对象：r1 rev1 的 medium「副作用」finding —— `useEditorOptions` 被 FilesPanel 与 PatchReviewSection 共用，切到 `adl:files.*` 后变更面板 diff 工具栏被 files 键带动，与 Q1「两面板独立」决定冲突。
- 只读材料：`manifest-r1-rev2.md` + 7 份 editor-options 专属 rev2 快照（`hooks/__tests__/filesEditorOptionsPersistence.test.ts`、`hooks/index.ts`、`hooks/useEditorOptions.ts`、`panels/PatchReviewSection.tsx`、`stores/persisted/registry.ts`、`stores/slices/uiSlice.ts`、`stores/slices/uiSliceTypes.ts`）+ `tests-ack-r1-rev2.md`/`tests-r1-rev2.md`。未改源码、未跑测试、未启服务。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 已关闭 —— r1 rev1 medium「副作用」（changes 面板被 files 键带动）：rev2 逐环核对如下，行为与 Q1 一致。
  - `useEditorOptions.ts`：抽出共享 `useBuildEditorOptionsResult(wordWrap, lineNumbers, setWordWrap, setLineNumbers)`，只组装 `standardOptions/diffOptions/set*` 形状，不决定读哪份 store；`useEditorOptions` 改读 `filesWordWrap/filesLineNumbers` + `setFilesWordWrap/setFilesLineNumbers`；新增 `useChangesEditorOptions` 读 `changesWordWrap/changesLineNumbers` + `setChangesWordWrap/setChangesLineNumbers`。两 hook 的 set 回调经 `useCallback` 分别闭包到各自的 set 函数与当前值，`useMemo` 依赖含两 set 回调，未串键。
  - `PatchReviewSection.tsx`：import 与调用均由 `useEditorOptions` 改为 `useChangesEditorOptions`（diff 仅两行，无其它残留调用），变更面板 diff 工具栏重新由 `adl:changes.*` 驱动，不再被 files 键带动。
  - `hooks/index.ts`：已补 `export { useEditorOptions, useChangesEditorOptions }`，组件可正常引用。
  - 持久化链路闭环：`registry.ts` 新增 `adl:files.lineNumbers`（fallback true）/ `adl:files.wordWrap`（fallback false），`scope: 'global'`、`read: readFlag`，与既有 `adl:changes.*` 条目并列且键不重叠；`uiSlice.ts` 默认值 `filesLineNumbers: true / filesWordWrap: false` 与 registry fallback 一致，`setFilesLineNumbers/setFilesWordWrap` 经 `persistField('adl:files.*', enabled)` 落盘；`uiSliceTypes.ts` 同步补字段与方法签名。文件面板开关重启保留、变更面板不动，两面板持久化完全独立。
- 删除性推演核对（新测试 `changes-hook-uses-changes-keys`，见 `tests-ack-r1-rev2.md` 第 9 行）：用例把 files 设为 (true,false)、changes 设为 (false,true)，断言 `useEditorOptions()`=(true,false)、`useChangesEditorOptions()`=(false,true)，再调 `changes.setWordWrapEnabled(true)` 断言 `changesWordWrap=true` 且 `filesWordWrap` 仍为 true。把 `useChangesEditorOptions` 改回读 files 键 → `changes.current.wordWrapEnabled` 变 true，`lineNumbersEnabled` 变 false，断言变红 —— 这条删除理由成立，核心的「hook 键分离」有真实回归保护。反向调用 setter 后 files 字段未变，也证明 setter 未串到 files 键。

## 新增发现

- 无（rev2 主表无新增 critical/high/medium，也无改变行为/事实的 low）。

## 记录不修

- rev1 已记录的「functional-setter 分支无测试」：`useBuildEditorOptionsResult` 的 set 回调支持 `value: boolean | ((prev) => boolean)` 的函数分支，但仓库内无可证明的二元连续调用消费方，属可选覆盖，沿用不修（风格/可选）。
- rev1 已记录的「test-title wording」：标题与断言的轻微措辞差异，不影响变红能力，沿用不修（风格/可选）。
- `changes-hook-uses-changes-keys` 的删除理由中「把 PatchReviewSection 改回 useEditorOptions」一句不成立：该用例只渲染两个 hook，未 import/render `PatchReviewSection`，组件接线回退不会让它变红。但并列的「让 useChangesEditorOptions 读 files 键」成立且已锁住修复核心；组件侧改回 `useEditorOptions` 是一行显式 import/调用改动，当前代码正确，记为覆盖缺口而非需修复。若后续要完全锁住 Q1，可补一条渲染 `PatchReviewSection` 断其 diff 工具栏读 changes 键的用例。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。
