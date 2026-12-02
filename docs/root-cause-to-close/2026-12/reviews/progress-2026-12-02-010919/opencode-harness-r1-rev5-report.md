## 范围

- scope：opencode-harness
- phase：r1
- rev：5
- 审阅对象：仅 `adlo/src-tauri/src/setup.rs`（rev4 后有改动），其余同 scope 文件按 rev4 结论不再复述。
- 快照：`.review-diffs/adlo_src-tauri_src_setup.rs-rev5.diff`；上下文读取 `adlo/crates/server/src/handlers/harness.rs`、`adlo/crates/harness-version/src/{lib.rs,spec.rs}`、`adlo/crates/kernel/src/storage/paths.rs`。
- 只读审查：未运行测试套件、未启动 dev server / 浏览器（无占用端口）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 已关闭：「标记存在但内容损坏/未知」的回退无用例保护。
  - rev5 在 `setup.rs:502-512` 新增 `installed/2.4.7`：`.adl-package = corrupted-marker` + `bin/opencode[.exe]` 存在，`selected.txt = 2.4.7`，`live-link.json` 仍为 `2.4.4`，断言 `pending_live_switch` 为 true。
  - 删除性推演：若把 `is_opencode_v2_installed` 的 `_` 分支改成「未知标记一律 false」（即 rev4 缺陷形态），`is_v2 = false` → `pending_live_switch` 返回 false，`setup.rs:512` 的 `assert!` 立即变红。该用例确实锁定修复。
  - 与 server 口径一致：`spec_for_version`（`harness.rs:38-54`）读 `read_line_for` 失败后按 `semver` major ≥ 2 回退；`corrupted-marker` 在 `read_line_for`（`harness-version/src/lib.rs:107-111`）中找不到匹配包名返回 None，2.4.7 按 major 2 落到 OPENCODE_V2。setup 的 `version_major("2.4.7") = 2` 得到相同结论。
  - 已知包名集合一致：`spec::OPENCODE.package = "opencode-ai"`、`spec::OPENCODE_V2.package = "@opencode/cli"`（`harness-version/src/spec.rs:90,107`），与 `setup.rs:197-198` 的常量逐字相同；`read_line_for` 的 `all_specs()`（含 DSH）经 server `filter(id == OpenCode)` 过滤后也只剩这两条，DSH 标记在两侧同样走 major 回退。

## 新增发现

- 无。

补充核对（不构成 finding）：

- `is_opencode_v2_installed`（`setup.rs:211-224`）分支执行情况：`Some("@opencode/cli")`（2.4.4/2.4.6）、`Some("opencode-ai")`（1.19.5）、`_` 回退（无标记 2.4.5、未知标记 2.4.7）、`!is_v2` 提前返回（1.19.5）、exe 存在（true）与缺失（2.4.6 false）均有用例覆盖。
- 生命周期：`harness_live_exe / harness_versions_dir / harness_live_record / harness_pending_remove`（`kernel/src/storage/paths.rs:92-121`）与 server 的 `live_paths`（`harness.rs:99-104`）共用同一布局；轮询改用共享路径后不再硬编码 `managed/update-home`。
- 轮询语义：`changed` 只在指纹 `Some` 且变化时为真（文件消失不通知）；`needs_retry` 每 40 tick（250ms × 40 = 10s）检查待切换/待删，重试只发 `{"localOnly": true}` 且不 emit，与 `setup.rs:318-325` 注释相符；`ticks` 用 `wrapping_add`，越界后仍能被 `% 40` 命中。

## 记录不修

- `version_major`（`setup.rs:201-203`）在解析失败（返回 `None`）及「缺标记 + major < 2」两个极端输入上无用例；二者同属防御路径，结果为「不重试」的保守默认，不影响本次修复行为。
- 注释称与 server `spec_for_version`「同口径」：对非完整 semver（如 `2.4` / `2`）setup 取 major 2 判 v2，而 server `semver::Version::parse` 失败回退 1.x。`selected.txt` 仅由 registry 完整 semver 写入，属不可达输入，不改变现网行为。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
