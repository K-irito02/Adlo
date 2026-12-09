## 范围

- scope：comment-claims
- phase：r1
- rev：2
- 只读本轮清单的 4 个文件：`adlo/scripts/comment-claims.mjs`、`adlo/scripts/comment-claims.test.mjs`、`adlo/scripts/check-comment-claims.mjs`、`adlo/scripts/review-snapshot.mjs`；证据来自 `.review-diffs/*-r1-rev2.diff` 与工作区源码，未运行 git 命令。
- 未跑测试套件（未跑 `check:changed` / vitest / cargo test）；用读码与删除性推演判定，未启服务、未留后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1 [low][文档] 已关闭。
  - 现文档 `adlo/scripts/comment-claims.mjs:47-57` 已把范围收窄为「计算整份文件中**行首起始**的注释行」，并明确列出三类盲区：行尾才出现的 `/*`、行首不是 `/*` 的 JSX 注释、HTML 多行注释续行；`parseDiffClaims` 的文档（:114-123）也不再承诺行尾/JSX 形态。
  - 与实现逐句相符：opener 判定是 `/^\s*\/\*/`（:74），`isCommentLine` 只按行首标记匹配（:41），非行首行在 :70-72 提前返回、不会进入 `inBlock`，因此 JSX `{/*…*/}` 与 HTML 多行续行确实漏检——文档现在把这三点写成盲区而非能力。
  - 删除性推演：把 :50-52 的限定删回「覆盖整份文件/全部续行」，即重新变成与 :58-79 实现不符的虚假承诺，属用户明确要求修掉的形态，故该限定是被测试/评审可验证的实质内容，不是措辞粉饰。
  - 本轮逻辑与用例与 rev1 一致（`r1-rev2` 快照以 `HEAD` 为 base，diff 呈现的是整块新增；文件内未见超出 rev1 报告所述的额外改动），未引入行为变化。

## 新增发现

- 无。复审范围内未见由本次文档收窄引入的回归或新的注释/实现漂移。

## 记录不修

- `parseDiffClaims` 的 `if (knownCommentLines)`（`comment-claims.mjs:141`）对 Set 做 truthy 判断：`fileContent === ""` 时得到空 Set 仍为真，所有新增行都会按「非注释」处理。空文件不可能同时有 `+` 行、读取失败走 `null`，当前不可达；若日后要防御，改成 `fileContent !== null` 即可，属可选加固。
- 文档盲区清单未单列「行尾 `//`」（如 `const x = 1; // 唯一`），但首句已限定「行首起始」，且 `isCommentLine` 历来如此，不构成新的漂移。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
