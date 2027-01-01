# 会话证据来源（Retro / 收尾排查）

> 供 `retro`、`handoff` 与收尾排查使用。当前工作树 `slot-1` 不恢复旧的根目录 `docs/`；会话证据说明与脚本统一位于 `adlo/` 下。找不到转录不是阻塞项，结论必须能由磁盘证据复核。

## 可用来源

| 来源 | 路径 | 用途 |
| --- | --- | --- |
| 会话导出（脱敏） | `%TEMP%\opencode\retro-session-<session-id>.json` | `retro:export` 生成的脱敏 JSON；正文为 `[redacted:…]`，主要看计数、时序、错误摘要 |
| 会话摘要 | `%TEMP%\opencode\retro-summary-*.json` 或标准输出 | `retro:summary` 输出的工具计数、错误、连续重复、token 峰值、slowest、shellMatch |
| Shell 工具输出 | `%USERPROFILE%\.local\share\opencode\shell\<project-hash>\*.out` | 每次 shell 命令的完整输出；项目级共享；由摘要的 `shellMatch` 一对一匹配 |
| 门禁日志 | `adlo/docs/parity/evidence/*-check.log`、`adlo/target/logs/*.log` | 全量 check、live 证据、run-logged 输出 |
| 功能/视觉证据 | `adlo/docs/parity/evidence/`、`adlo/docs/parity/oracle/`、`adlo/scripts/live/*.json` | live 证据、旧版 CDP 基线、golden 刷新说明 |
| 决策/工作记录 | `adlo/docs/parity/feature-ledger.md`、`adlo/docs/features/m2-legacy-ui-parity/issues/*.md`、`adlo/docs/features/m2-legacy-ui-parity/r*-spec.md` | 领域实现落点、残差、验证证据 |
| 应用/测试日志 | `adlo/target/logs/`、`adlo/target/live-*/`（清理前） | 本地运行、live runner 与长命令输出 |

## 工作方式

1. 先读 `adlo/docs/parity/feature-ledger.md` 与对应 `issues/*.md`；需要复核计数/失败原因时读门禁日志与 shell 输出，**不要凭记忆**。
2. 原始会话首选仓库包装（需要 `adlo/package.json` 存在；已补）：
   ```powershell
   pnpm --dir adlo run retro:export
   pnpm --dir adlo run retro:summary -- "$env:TEMP\opencode\retro-session-$env:OPENCODE_SESSION_ID.json"
   ```
   `retro:export` 读取 `OPENCODE_SESSION_ID`（或 `DSH_SESSION_ID`）；会话 id 作为位置参数传 `-- <id>`。不要把多个会话写到同一个共享 `--out` 路径；脚本会拒绝覆盖另一会话文件，确需覆盖用 `--force`。
3. 包装不可用时回退：
   ```powershell
   opencode session export --sanitize $env:OPENCODE_SESSION_ID > "$env:TEMP\opencode\retro-session-$env:OPENCODE_SESSION_ID.json"
   node adlo/scripts/retro-summary.mjs <export-file>
   ```
   必须保存完整 stdout 到文件；脱敏正文不能用于引述用户内容。
4. 长命令/大输出统一用 `node adlo/scripts/run-logged.mjs --name <name> -- <command...>`（默认只回显最后 40 行并保留完整日志到 `adlo/target/logs/<name>.log`）；不要直接把整文件或整 diff 打回上下文。
5. 全量门禁：`node adlo/scripts/check.mjs`；内循环：`node adlo/scripts/check.mjs --fast` 或指定 crate 测试；live 运行用 `--no-build`（先单独 build 一次）。
6. 引用日志/输出前脱敏（密钥、token → `<REDACTED>`），只摘承载信号的行。`slot-2` Oracle 只读；使用其 dev+CDP 前备份 localStorage，用后恢复并停止 dev。

## 相关

- `adlo/docs/agents/parallel-worktrees.md` — worktree 池、合并约束、工具经济性与文档编辑约束。
- `adlo/scripts/README.md` — check/golden/smoke/live/retro/worktree-gc/run-logged 命令说明。
