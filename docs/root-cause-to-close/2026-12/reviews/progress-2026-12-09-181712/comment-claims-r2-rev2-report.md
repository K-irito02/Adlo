## 范围

- scope：comment-claims
- phase：r2
- rev：2
- 只读本轮清单的 4 个文件：`adlo/scripts/comment-claims.mjs`、`adlo/scripts/comment-claims.test.mjs`、`adlo/scripts/check-comment-claims.mjs`、`adlo/scripts/review-snapshot.mjs`；证据来自 `.review-diffs/*-r2-rev2.diff` 与工作区源码，未运行任何 `git` 命令。
- 未跑测试套件（未跑 `check:changed` / vitest / cargo test / `node --test`）；用读码与删除性推演判定。未启服务、未开端口、无后台进程。
- 本轮是 R2 修复轮：只验上轮 3 条 low 是否关闭、修复是否引入回归；不重新审视 R1 的设计取舍。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，死代码：冗余 `if (hit.kind)`）已关闭：`review-snapshot.mjs:339-341` 现在直接 `for (const hit of parseDiffClaims(...)) hints.push(hit)`；`comment-claims.mjs:161-164` 只在 `kind` 为真时 push，`{ file, line, text, kind }` 形状未变，`collectClaimHints` 下游按 `hit.kind` 分节（`:352-353`）不受影响。删除性推演：恢复该 `if` 不改变任何断言，故其删除无行为风险。
- F2（low，块注释开启/闭合判定两处重复）已关闭：`comment-claims.mjs:47-53` 新增 `opensUnterminatedBlock` / `hasBlockCommentEnd`，`commentLineNumbers`（`:73`、`:82`）与 `parseDiffClaims` fallback（`:154`、`:156`）共用；与 rev1 逐字对比，四处表达式语义一一对应（`text.includes("*/")`、`/^\s*\/\*/` + `slice(indexOf("/*") + 2).includes("*/")`），无行为变化。
- F3（low，未跟踪分支重复读文件路径）已关闭：`check-comment-claims.mjs:143-146` 改用 `readFileBestEffort`（`:105-111`），删除空内容的 `""` 与失败的 `null` 仍可区分，跳过语义未变。

## 新增发现

- 无。逐项核对本轮 rev1→rev2 的实质改动（两处 helper 提取、`if (hit.kind)` 删除、未跟踪分支复用 helper）均为等价变换：`parseDiffClaims` 的 `knownCommentLines` / `inBlock` 两条分类路径在提取后仍与 `commentLineNumbers` 的分支顺序一致；`review-snapshot` 不再 import `claimKind` / `isCommentLine`，也无残留调用点；`check-comment-claims` 的 `readFileSync` 仍被 helper 使用，无未用导入。

## 记录不修

- `collectClaimHints` 的 `fileContent` 接线（`review-snapshot.mjs:333-339`）与 `check-comment-claims` 的 `readFileBestEffort` 传入（`:137`）均无回归用例覆盖：删掉这两个实参，现有单测仍全绿。该缺口随 R1 rev2 引入（当时 comment-claims 结论为 0），非本轮回归，属可选补锁；`comment-claims.test.mjs:109-119` 已覆盖底层 `parseDiffClaims(diff, file, content)` 行为。
- 块注释状态机本身仍在 `commentLineNumbers` 与 `parseDiffClaims` fallback 两处各自维护（仅表达式已共享）：两处判据顺序不同（前者按 `inBlock` 早返回，后者用 `isCommentLine || inBlock`），合并需重构，属设计取舍。
- `review-snapshot.test.mjs:101/131/154` 用不存在的 `adlo/frontend/src/foo.ts` 构造用例。`collectClaimHints` 新增整文件读取后，这些用例隐式依赖「该路径在仓库中不存在」；当前 `Test-Path` 为 false，用例行为不变。纯测试健壮性，非本轮行为回归。
- `parseDiffClaims` fallback 不在 hunk 头重置 `inBlock`（R1 rev1 已记录）：仍只在「有 `+` 行但最终文件不可读」时可达，而二进制/删除文件不产生文本 `+` 行，维持不可达结论。
- `isCommentLine` / `commentLineNumbers` 无模块外生产消费方（仅单测 import）：导出面可收窄，纯风格，rev1 记录项延续。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
