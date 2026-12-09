## 范围

- scope：ui-probe
- phase：r1
- rev：4
- 只读快照：`adlo_scripts_ui-probe.mjs-r1-rev4.diff`、`adlo_scripts_ui-probe.test.mjs-r1-rev4.diff`。本轮改动为接线锁正则收窄（`ui-probe.test.mjs:210-213`），`ui-probe.mjs` 内容与 rev3 一致。
- 未跑测试；用「读用例 + 读实现 + 删除性推演」核对。删除性推演：删掉 `ui-probe.mjs:628` 的调用（声明保留）后，断言正则无命中，`assert.match` 变红。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上轮 F1（接线锁正则可被函数声明单独命中，删掉 `finally` 恢复调用仍绿）：**已关闭**。现锁为 `/await evaluate\(client, buildThemeRestoreExpression\(originalTheme\)\)/`，要求 `await evaluate(client, ` 前缀；`ui-probe.mjs:252` 的声明 `export function buildThemeRestoreExpression(originalTheme) {` 不再命中。`grep buildThemeRestoreExpression` 确认源码仅声明（252）与调用（628）两处，且该调用形态仅 628 一处，删除调用即无命中，删除性推演成立。

## 新增发现

- 无。rev4 仅改测试锁一行，未触及 `ui-probe.mjs` 行为，未发现回归。

## 记录不修

- 头注释「无法序列化时输出 null」只覆盖 `Runtime.evaluate` 返回 `undefined`，循环引用会先抛错；rev2 已核可该措辞。
- attach 的 viewport / reduced-motion 清理是「清除 override」而非还原外部原有 override；rev2 已记录为可选强化。
- `--attach` 与 `--port` / `--headed` 同时给出时后者被静默忽略；rev2 已记录的参数互斥体验项。
- 接线锁仍是源码文本匹配：注释掉该行（保留文本）仍会命中。当前范围只要求区分声明与调用，已达成；如需防注释掉，可再抽可执行清理函数单测，属可选强化。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
