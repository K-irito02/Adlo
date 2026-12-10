## 范围

- scope：rust-harness
- phase：r2
- rev：2
- 归属文件（3）：
  - `adlo/crates/server/src/handlers/harness.rs`（本轮唯一变更点：`managed_terminal_env`:403-481，重点 `real_home`:451-458、`config_home`:459-469）
  - `adlo/crates/download-source/src/lib.rs`（本轮未变，仅核对未被连带改动）
  - `adlo/crates/server/src/router.rs`（本轮未变，仅核对未被连带改动）
- **快照缺位说明**：`.review-diffs/` 内没有 `manifest-r2-rev2.md` 与任何 `*-r2-rev2.diff`（rev2 报告骨架已建，rev2 快照未生成）。本轮改以「当前源码 + rev1 快照对照」判定，用 mtime 圈定变更面：`harness.rs` 23:06:10 晚于 rev1 快照 22:47:07 与 rev1 报告 22:54:24；`download-source/src/lib.rs` 21:55:30、`router.rs` 17:34:50 均早于快照 → 本轮修复只触碰 `harness.rs`，另两个文件与 rev1 复审时同内容。请主代理补 `--phase r2 --rev 2` 快照后再跑门控（门控按 rev 判新鲜度）。
- 只读执行：未运行测试 / `check:review` / `check:changed` / dev server，无端口占用、无残留进程。唯一执行的命令是 `rustfmt --check --config-path adlo\rustfmt.toml adlo\crates\server\src\handlers\harness.rs`（只读校验，退出 0，输出重定向到 `$env:TEMP\rustfmt-harness-r2rev2.txt`），未修改任何源码 / 配置。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

### F1 [severity: low] [category: 死代码] `OPENCODE_ORIGINAL_HOME` 兜底分支 → **已关闭**

- 位置：`adlo/crates/server/src/handlers/harness.rs:451-458`
- 关闭证据：
  - 当前 `real_home` 解析链为 `USERPROFILE` → `HOME` → `HOMEDRIVE`+`HOMEPATH`（`harness.rs:451-458` 通读全文确认），`.or_else(|| std::env::var_os("OPENCODE_ORIGINAL_HOME"))` 已不存在，也没有留下空 `.or_else` / 注释残桩。
  - 全仓 `grep 'OPENCODE_ORIGINAL_HOME|ORIGINAL_HOME|original_home'` 只剩 1 处命中：`docs/root-cause-to-close/2026-12/progress-2026-12-10-155205.md:94` 的进度记录（文档面，P5 处理）。代码侧既无读取方也无写入方，属干净删除。
  - 行为等价：删除前该分支恒为 `None`（零写入方），删除后取值链与删除前实际取值完全一致；无用例设置该变量，删除性推演下没有任何断言会变红，因此不要求新增回归用例。
  - 格式：`rustfmt --check`（`adlo/rustfmt.toml`，stable 1.9.0）退出 0，链式布局符合 rustfmt 输出，`let real_home =` 没有悬挂、没有多余缩进。
  - 连带面：另两个归属文件 mtime 早于 rev1 快照，未被本轮触碰，无回归面。

**注释失真核对（派发时的要求项）**

- 删除不会让注释失真：`real_home` / `config_home` 段（含 `managed_terminal_env` 的 doc 注释 403-421）删除前后都没有提及 `OPENCODE_ORIGINAL_HOME`，注释从未承诺该变量，与 rev1 建议「注释无需改动」一致。
- 现状逐句与实现对照，全部相符：
  - 443-444：`OPENCODE_TEST_HOME` 让 `Global.home` 指向 update-home、安装脚本写 `$HOME/.opencode/bin/opencode.exe` 即 live exe → 与 `update_home_dir`（112-114）及 `harness_live_exe` 布局一致。
  - 445-446：`XDG_CONFIG_HOME` 固定到真实用户配置目录 → 459-469 为「已有 `XDG_CONFIG_HOME` 优先 → `real_home/.config` → 无法解析 home 时回落 `managed/config` 并 `tracing::warn`」，与 §4.3「real-home 缺失必须有显式兜底」一致，注释未与实现冲突。
  - 415-418 doc 列的 v2 变量（`OPENCODE_TEST_HOME` / `XDG_CONFIG_HOME` / `XDG_CACHE_HOME` / `OPENCODE_GIT_BASH_PATH`，隔离开时额外 `XDG_DATA_HOME` / `XDG_STATE_HOME`）与 436-478 实际 push 集合逐项一致，无多写、无漏写；`OPENCODE_DB` / `OPENCODE_DISABLE_AUTOUPDATE` 由 409-414 单独说明，与 431-435 一致。

## 新增发现

- 无。本轮修复只删除一行死分支，未引入新的契约、注释或测试漂移；`real_home` 的 `Option` 处理与 `config_home` 兜底路径未变。

## 记录不修

- （预存措辞，非本轮修复引入）445-446「保证用户的 opencode 配置/认证仍然可用」在「`USERPROFILE` / `HOME` / `HOMEDRIVE`+`HOMEPATH` 全缺失」的极端环境下会回落到 `managed/config`（已有 `tracing::warn`），此时用的不是用户配置目录。该分支是 §4.3 强制兜底、注释并未声称覆盖兜底分支，且本轮删除未改变此行为，保留。
- （预存，R1 / R2 rev1 已记）415-421 doc 逐项复述 v2 变量清单，违简报 §5.8「可枚举清单不复述」的建议；本轮未触碰该行，保持原记录。
- （环境，非代码）`.review-diffs/` 缺 `manifest-r2-rev2.md` 与 `*-r2-rev2.diff`：请主代理执行 `node adlo/scripts/review-snapshot.mjs --phase r2 --rev 2`（含 `--scopes`）补齐后，再跑 `review:report -- check` 与 `check-review-gate`，否则门控会按缺失 / 过期快照判失败。
- （文档，P5）`docs/root-cause-to-close/2026-12/progress-2026-12-10-155205.md:94` 保留 `OPENCODE_ORIGINAL_HOME` 的历史说明，属进度文档，P5 统一同步，不计入需修复项。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
