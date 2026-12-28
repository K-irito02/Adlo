## 范围

- scope：rust
- phase：r2
- rev：1
- 文件：`adlo/crates/server/src/handlers/harness.rs`（diff 仅改动 `write_wsl_opencode_script` 及其单测 `wsl_shell_init_writes_hosted_wrapper_env_and_bash_rc`）

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding（R1 rev1 rust 报告为需修复项 0，仅保留 P5 台账；本轮仍按全量快照做 R2 清理审查）。

## 新增发现

- 无。

R2 清理核对结论：

- 死代码 / 未用导出：本轮无新增 `pub` 或导出符号；新增的 shell 探测块只服务 WSL `opencode` shim 的原生 ELF 优先分支，回退分支（env 导出 + `--standalone` 执行托管 exe）在找不到原生版本时仍被使用，无死分支。
- 冗余守卫：`[ "$_adl_cand_dir" = "$_adl_shim_dir" ] && continue` 与 ELF 魔数校验虽在默认 shim 目录内容（shell 脚本非 ELF）上重叠，但它是防自递归边界（若候选目录/文件形态变化，ELF 判定不足以单独防自执行），属于合理边界校验而非可删的冗余守卫；循环内 `IFS=$_adl_old_ifs` 与循环后恢复也覆盖了「PATH 与 HOME 均为空时循环体不执行」的情形，非冗余。
- 日志/诊断：diff 未新增或遗留调试日志；相邻既有 `tracing` 诊断均与当前实现相符。
- 注释与实现：`write_wsl_opencode_script` 新注释（优先原生 Linux `opencode`，仅找不到时回退 WSL 互操作托管 exe，并说明 conhost/mode 2027 原因）与生成脚本及需求真源（进度事项 4）一致；无绝对断言超出既有探针证据。`adlo-bash.rc` 前置 shim 目录、`refresh_managed_bins_for_paths` 登记/清空 WSL 启动脚本的既有注释未被本次修复改变语义。
- 测试有效性：单测新增断言覆盖原生 exec、ELF 魔数校验，以及探测块早于 `OPENCODE_DB` 条件导出；删掉探测块或移后都会变红。测试标题与断言一致。
- 清理链：无删除协议字段/事件/分支；`managed_bins::set_wsl_launch_script`、`is_forced_managed_key` 消费方未变。

## 记录不修

- P5 台账：`docs/adr/0068-wsl-hosted-cli-launch.md` 与 `adlo/crates/server/src/handlers/harness.rs`（WSL `opencode` shim 现优先 `exec` 发行版原生 ELF `opencode`，仅找不到时才回退宿主托管 exe）→ P5 用 `domain-modeling` 更新 ADR 0068 的决定/后果表述（当前 ADR 仍写托管生效时 WSL 内 `opencode` 优先解析到 Adlo 受托管版本）。
- 可选优化：`harness.rs` 超过 1900 行超出 `rust-patterns.md` 的 ~500 行拆分建议，属于本次修复前既有结构，不在本 R2 范围，留作后续重构评估。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0。

<!-- 返回前运行：pnpm --dir adlo run review:report -- check <本文件>（退出码 0 才算完成） -->
