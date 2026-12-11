## 范围

- scope：translation
- phase：r1
- rev：2
- 审阅文件（owner=translation）：`adlo/packages/builtin-plugins/translate/content.mjs`、`content.js`、`content.test.mjs`；仅看 `manifest-r1-rev2.md` 中本 rev 快照，未跑测试/未启服务。
- 历史记录不修项（BMP-only Han 区间、含汉字混排节点整段跳过、连字符用例名、`detectSourceLanguage` 采样）本 rev 行为未变，继续记录不修。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 已关闭（F1，low，注释与实现漂移）：rev1 中 `containsHan` 被插在「描述 `buildWorkItems` 的 JSDoc」与 `buildWorkItems` 定义之间，使 JSDoc 错误地贴到 `containsHan` 上。rev2 两份 verbatim 副本均已把该 JSDoc 移回 `buildWorkItems` 正上方，并给 `containsHan` 各补一行独立短注释：
  - `content.mjs`：`/** 段落是否已含汉字… */` + `export function containsHan`（diff 第 9–14 行）位于 JSDoc（第 16–18 行）之前，hunk `@@ -158,6 +165,7 @@ export function buildWorkItems` 确认 `*/` 紧接 `buildWorkItems`，函数体上方有说明。
  - `content.js`：同构（diff 第 9–14 行独立 doc，第 16–18 行 JSDoc，hunk `@@ -352,6 +359,7 @@` 紧接 `buildWorkItems`）。
  - 两份 `containsHan` 函数体逐字一致，且 `content.test.mjs` 的 verbatim 列表已含 `"containsHan"` 可防漂移。

## 新增发现

- 无。rev2 相对 rev1 仅移动注释位置，`if (containsHan(text)) continue;` 行为与新增用例、`"containsHan"` verbatim 条目均未变，未引入新的注释/实现漂移、测试失效或双端差异。

## 记录不修（不进主表）

- `containsHan` 仅覆盖 BMP 三段（`\u3400-\u4DBF`、`\u4E00-\u9FFF`、`\uF900-\uFAFF`）；扩展平面汉字未被匹配。现代网页中文几乎全在基本区，影响可忽略；与 rev1 判断一致，行为未变。
- 含汉字节点（含中英混排）整段跳过、其中英文片段不译，与注释「整段原样保留」设计取舍一致，属预期行为。
- 用例名 `buildWorkItems-skips-Chinese-nodes` 用连字符而非兄弟用例空格风格；标题与断言一致（`items===["README"]`、`states.size===0`），纯风格。
- `detectSourceLanguage` 仍把含汉字节点计入采样（本 rev 未触碰）；既存行为，非本轮引入。
- `containsHan` 单行短注释把「整段原样保留」的调用方效果并入 helper 说明，属目的性概括；实现返回布尔值与说明一致，无绝对断言失实，不构成需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
