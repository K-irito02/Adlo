## 范围

- scope：tooling
- phase：r1
- rev：9
- 归属：manifest tooling（151 个文件）；本轮 tooling 仅 `adlo/scripts/check-script-lint.mjs` 与 `adlo/scripts/check-script-lint.test.mjs` 相对 rev8 有变化（manifest `## Scope changes` 标注 tooling 有变化，其余 scope 未变化）。本轮为 rev8 F1 的定向复核：读取当前源码与 rev9 diff，并用 `lintSource` 做定向探针（临时 heredoc 经 `node --input-type=module -` 执行，未写入源码树）；未启动服务或端口，未跑完整测试套件。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 已关闭：`isMemberProperty` 现同时识别前导 `.` 与 `#`（`check-script-lint.mjs:214-216`），`this.#const[` / `this.#let[` / `this.#var[` 不再误置 `pendingDestructuring`；同时新增 `isObjectKeyToken`（`check-script-lint.mjs:217-221`）使 `const`/`let`/`var` 作为对象字面量键（`{ const: 1, const: 2 }`）时跳过关键字分支，既不再泄漏 pending 状态，也进入对象键登记路径报出重复键。定向实跑 `lintSource`：
  - `class C { #const = []; m() { return this.#const[{ a: 1, a: 2 }]; } }` → 1 条 `no-dupe-keys`（`#let` / `#var` 同）；
  - `const o = { const: 1, const: 2 };` → 1 条 `no-dupe-keys`（`let` / `var` 同）；
  - 对照 `obj.const/let/var[...]`、`obj?.const[...]` 仍各 1 条；`const { a: x, b: y } = obj;`、`function f({ a: x, a: y })` 仍返回 `[]`；`const o = { const: 1 }; const p = { a: 1, a: 2 };` 与 `const o = { const: { a: 1, a: 2 } };` 各 1 条，无状态泄漏。
  - 回归保护：新增用例 `check-script-lint.test.mjs:89-90` 覆盖 `this.#const[{ a: 1, a: 2 }]` 与 `{ const: 1, const: 2 }`，删除 `#` 识别或 `isObjectKeyToken` 分支后断言 `messages.length === 1` 会变红。
- 未见本次修复引入回归：既有 destructuring / switch / 对象字面量用例路径与 `lintSource` 行为保持一致。

## 新增发现

- 无。

## 记录不修

- 无。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
