## 范围

- scope：rust-pty
- phase：r2
- rev：2
- 审查文件：`adlo/crates/pty/src/coalesce.rs`、`adlo/crates/pty/src/session_manager.rs`、`adlo/crates/pty/src/shell_resolver.rs`
- 快照与依据：`.review-diffs/manifest-r2-rev2.md`、`.review-diffs/adlo_crates_pty_src_coalesce.rs-r2-rev2.diff`、`.review-diffs/adlo_crates_pty_src_session_manager.rs-r2-rev2.diff`、`.review-diffs/adlo_crates_pty_src_shell_resolver.rs-r2-rev2.diff`、上轮报告 `.review-diffs/rust-pty-r2-rev1-report.md`；`tests-ack-r2-rev2.md` 无 `adlo/crates/pty/**` 条目。
- 上下文核对（只读）：`adlo/crates/pty/src/lib.rs`、`adlo/crates/pty/src/rust_pty_impl.rs`、`adlo/crates/server/src/terminal_engine.rs`。
- 约束遵守：未运行测试套件、未启动 dev server / 浏览器、未占用端口；未执行 `git diff/log/show`；未修改源码/配置，仅写本报告。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，死代码，`shell_resolver.rs` 零调用方 `pub` API 与只写字段）：已关闭。**
  - 当前源码已删除 `ShellKind::display_name()`、`ShellKind::recovery_guide()`、`ShellResolution.kind` 字段（及三处构造赋值）与 `is_shell_available()`（`shell_resolver.rs:11-35`、`:66-71`、`:157-214` 的构造仅剩 `program` / `args`）。
  - 全仓 `adlo/` 检索 `is_shell_available|recovery_guide|ShellResolution`：无任何残留代码引用（仅 `docs/analysis/adlo/features/terminal-system.md:59` 文档仍提及，属 P5）。
  - 删除未引入回归：`dirs::data_dir()` 仍由 `ShellNotFound::unknown`（`:86`）使用；`Path`/`PathBuf` 仍由 `system_candidates`、`where_first`、`bash_path_candidate` 与测试使用；`resolve` 内局部 `kind` 仍用于 `Bash` 分支、`system_candidates(kind)` 与 PATH 回退匹配；`ShellResolution` 仅被 `session_manager.rs:154-164` 以 `program`/`args` 消费；`lib.rs` 无被删项的再导出。
  - 测试推演：本项为纯死代码删除，无新增/修改测试；删除 `is_shell_available` 等不改变任何行为断言，既有公共入口用例（`session_manager.rs:533-560`）与 coalesce 用例（`coalesce.rs:139-147`）保持完整，删掉对应实现仍变红。

## 新增发现

- 无。本轮 rust-pty 快照差异仅含 F1 的死代码删除；`session_manager.rs`、`coalesce.rs` 与上轮已审内容一致，复核未发现本次修复引入的回归或契约错误：
  - `shell_resolver.rs:257-258` OSC 9;9 安全说明（libghostty-vt 解析为 `Effect::PwdChanged`、前端消费 pwd 事件）与 `adlo/crates/server/src/terminal_engine.rs:1187` 的 `Effect::PwdChanged(cwd) => EngineEvent::Pwd(cwd)` 一致；该说明无绝对断言。
  - `shell_resolver.rs:21-22`、`:73-83`、`:139-140`、`:248-249`、`:281-286` 注释与实现逐句相符；删除后无悬空引用/失效注释。
  - `session_manager.rs:21`、`:45`、`:218`、`:325-326`、`:337-338` 与 `coalesce.rs:9-13`、`:46` 注释与最终实现一致，无新增绝对断言。

## 记录不修

- `docs/analysis/adlo/features/terminal-system.md:59` 仍列出已删除的 `is_shell_available()`：文档不在 P4 范围，留 P5 同步。
- `session_manager.rs:458`、`:465`、`:477` 的重复 `#[cfg(test)]`：已位于 `#[cfg(test)] mod tests` 内，纯风格冗余，不改变行为/事实。
- `session_manager.rs:215-217`、`:232-249` 的 `[ADL-DEBUG]` 编码探针：沿用上轮记录保留；`[ADL-DEBUG]` 前缀按流程在 P6 清理。
- `session_manager.rs:29`、`:321` 的 `if let Some(out) = coalescer.take()`：沿用上轮判断，避免 `expect` 引入 panic 路径，属合理防御性写法。
- `AsyncSessionManager::list()` / `PtySessionInfo` 无产品内调用方但为 crate 根导出并被公共入口用例用于断言会话清理（`session_manager.rs:554`），沿用上轮不清理。
- `coalesce.rs:17`「单帧目标上限」为既有措辞（不在本轮修改行），沿用 R1 记录不修；同类文档/ADR 措辞留 P5。
- 本轮只读审查，未运行测试套件、未启动 dev server / 浏览器、未占用任何端口，无后台进程残留。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
