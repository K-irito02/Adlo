## 范围

- scope：notices-tooling
- phase：r1
- rev：2
- 审读文件：`adlo/scripts/third-party-notices-lib.mjs`、`adlo/scripts/third-party-notices.test.mjs`（rev2 快照）；生成物按 manifest 跳过逐行审查。
- 未运行 git / 测试 / 脚本，未改源码。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`parsePnpmLock` 注释写死「17 个 pnpm 平台包」）：**已关闭**。`adlo/scripts/third-party-notices-lib.mjs:56-58` 现为「否则会把 pnpm 平台包当成全部 npm 依赖（生成物被截断、react 等丢失）」，计数已删除，失败模式仍说明清楚；注释与实现一致——`lines` 全量扫描收集 `snapshots:` 索引（60-64），`starts.length === 0` 返回空（65-67），`starts[starts.length - 1]` 取最后一块（68），随后逐行解析到顶层键（70-79）。不再依赖随 pnpm 平台矩阵漂移的数字。

## 新增发现

- 无。rev2 diff 仅注释措辞一行变化；新增用例（`third-party-notices.test.mjs:108-151`）与 rev1 相同，仍从公开入口 `parsePnpmLock` 进入并锁住「取最后一段」：改回取第一个 `snapshots:` 块会只返回 `pnpm@12.29.0` 而断言变红。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
