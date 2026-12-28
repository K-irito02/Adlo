## 范围

- scope：rust
- phase：r1
- rev：1

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。

## 新增发现

- 无。

## 记录不修

- P5 台账：`docs/adr/0068-wsl-hosted-cli-launch.md` 与 `adlo/crates/server/src/handlers/harness.rs`（WSL `opencode` shim 现优先 `exec` 发行版原生 ELF `opencode`，仅找不到时才回退宿主托管 exe）→ P5 用 `domain-modeling` 更新 ADR 0068 的决定/后果表述（当前 ADR 仍写宿主托管生效时 WSL 内 `opencode` 优先解析到 Adlo 受托管版本）。
- 说明：新增 shim 脚本与单测断言经核对——`PATH` + `$HOME/.opencode/bin` 按 `:` 分词、排除 shim 自身目录、仅接受可执行 ELF（`printf '\177ELF'` 与 `head -c 4` 在 `/bin/sh`/dash 下有效）、命中时恢复 IFS 并 `exec "$_adl_candidate" "$@"` 且不导出托管环境变量，未命中才落入既有 env 导出 + `--standalone` 回退分支；单测断言探测块早于 OPENCODE_DB 条件导出且包含原生 exec/ELF 校验，删掉探测块会变红。注释与实现一致，无新增 `pub`、无 IPC/异步/会话容器/UI 变更。未运行测试套件或 dev server。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
