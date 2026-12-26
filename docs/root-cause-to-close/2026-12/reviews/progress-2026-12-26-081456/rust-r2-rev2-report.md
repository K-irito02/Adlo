## 范围

- scope：rust
- phase：r2
- rev：2
- 审查文件（10 个归属文件）：`adlo/crates/clipboard/src/{lib,read,write}.rs`、`adlo/crates/ghostty-vt/src/{lib,terminal}.rs`、`adlo/crates/ghostty-vt/tests/engine_contract.rs`、`adlo/crates/pty/src/{managed_bins,shell_resolver}.rs`、`adlo/crates/server/src/handlers/harness.rs`、`adlo/crates/server/src/terminal_engine.rs`。
- 依据：`.review-diffs/manifest-r2-rev2.md`、review-brief.md（§2/§5/§6）、进度文件 `docs/root-cause-to-close/2026-12/progress-2026-12-26-081456.md`、上一轮 `.review-diffs/rust-r2-rev1-report.md`；只读 `r2-rev2` 快照与工作区源码，未修改源码/配置/测试，未运行 git 历史命令、测试套件或 `check:changed`；测试有效性采用删除性推演。
- 增量核对：其余 8 个 rust 文件的 `r2-rev2` 快照与 `r2-rev1` 逐字节一致（SHA-256 相同）；仅 `shell_resolver.rs` 与 `clipboard/src/write.rs` 有改动，改动内容与 progress 文件记录的 rev1 F1/F2 修复一一对应。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`shell_resolver.rs` Level 2 Bash 不可达 `wsl_path.exists()` 分支）：**已关闭**。当前 `shell_resolver.rs:294-298` 的 `ShellKind::Bash` 直接回退 `("bash.exe", vec!["-l".to_string()])`，重复的 `wsl_path.exists()` 分支与局部 `sys_root`/`sys32`/`wsl_path` 已整体删除，无残留变量/导入/注释漂移：
  - `wsl_init`（:232）仍在 `wsl:<distro>` 分支（:248）与 Level 1 循环（:280）使用；`wsl_default_args` 仍被 `shell_args_for_candidate`（:222）与单测（:514）使用；`is_wsl_launcher_path`/`shell_args_for_candidate`/`wsl_launch_args` 均有调用方，无未使用代码。
  - Level 1 的 `system_candidates(ShellKind::Bash)` 仍包含 `System32\wsl.exe` 与 `SysNative\wsl.exe`（:60-61），命中后经 `shell_args_for_candidate`（:220-226）走 `wsl_default_args`，默认发行版 `wsl.exe` launcher 行为仍被 `default_distro_wsl_candidate_uses_managed_launcher` 单测（:500-515）覆盖；Level 2 注释「Rely on PATH (no pre-check…)」与新行为一致；`bash_path_candidate` 注释（:144-145）仍准确说明 System32 `wsl.exe` 由固定候选处理。
  - 删除该分支属行为等价（仅去掉 TOCTOU 才会命中的不可达真分支），未引入回归。
- F2（low，`write.rs` `write_text_to_clipboard` 文档与实现不符）：**已关闭**。当前 `write.rs:132-138` 文档改为「先清空既有格式，再仅写 CF_UNICODETEXT；空字符串写入零长度 CF_UNICODETEXT 表示（区别于 [`clear_clipboard`] 清空到无格式；既有格式仍会先被清除）」，与实现一致：`apply`（:94-116）在 `writes` 非空时先 `Clipboard::new_attempts` + `clipboard_win::empty()`（:99-100，清掉旧格式），再 `raw::set_string_with(text.as_str(), NoClear)`（:103）；`clear_clipboard`（:141-145）仅 open + `empty()` 到无格式；`[`clear_clipboard`]` 为同模块可解析的 intra-doc 链接。未改行为。

## 新增发现

- 无。rev2 增量仅移除不可达分支并改写文档注释，未引入新的注释漂移、死代码、未使用导入/变量或行为回归。

## 记录不修

- 沿用上一轮记录不修的 P5 台账（WSL shim / OSC 52 桥的 ADR/GLOSSARY 同步、`wsl_init`/`write_wsl_shell_init` 旧词命名、`AppError::Timeout` 映射与 `managed_bins` 微秒级半更新窗口、纯风格可选简化），本轮均未触及，仍留 P5/可选。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
