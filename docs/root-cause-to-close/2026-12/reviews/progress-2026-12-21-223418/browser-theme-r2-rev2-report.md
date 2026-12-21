## 范围

- scope：browser-theme
- phase：r2
- rev：2
- 审查文件（本轮最新完整快照 `manifest-r2-rev2.md`）：`adlo/crates/browser/src/lib.rs`、`adlo/crates/browser/src/webview2_background.rs`、`adlo/crates/browser/src/webview2_profile.rs`、`adlo/src-tauri/src/commands/browser.rs`、`adlo/src-tauri/src/commands/browser_webview_setup.rs`、`adlo/src-tauri/src/tauri_webview_handle.rs`
- 只读审查：未运行测试/门禁，未启动 dev server/浏览器，无端口使用与残留；未执行 `git diff/log/show`；源码/配置未修改，仅写本报告。测试有效性用删除性推演判定。其他 scope 文件只读上下文，不产出 finding。
- 清理核对：
  - 旧导出 `webview2_set_profile_color_scheme` 已全仓零残留，替代 `webview2_apply_color_scheme` 带 `#[cfg(windows)]`，Windows 调用点（`browser_webview_setup.rs:1169`、`tauri_webview_handle.rs:100`）与 lib 导出口径一致；非 Windows 分支仍以 `let _ = shares_default_udf;` 抑制未用告警。
  - `set_profile_color_scheme` 已收为私有 fn，仅经 `apply_color_scheme` 的 `IsolatedProfile` 分支调用；无绕过策略的公开入口。
  - `webview2_profile.rs` 的 `#[cfg(any(windows, test))]` 函数在非 Windows 非测试构建下不保留功能性死代码；`profile_color_scheme_value` / `emulated_media_value` 与 `normalize_color_scheme` 同口径（仅 `"light"` 保留，其余 `dark`），`webview2_background.rs` 归一化文档已同步。
  - 诊断日志成功路径均为 `debug`、失败路径为 `warn`，沿用既有 `cdp:` 前缀，无临时探针或误升日志；注释逐句核对与实现一致（含「仅 light 保留其余 dark」等绝对措辞，由实现与单测证明）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **R2 rev1 F1（low，Profile `0=Auto` 死分支与口径不一致/文档）— 已关闭**：`webview2_profile.rs:33-38` 新增 `profile_color_scheme_value`，`if color_scheme == "light" { 1 } else { 2 }`，`set_profile_color_scheme` 改用它（`:69-70`），删除 `_ => 0 // Auto`；`Values: 1=Light, 2=Dark` 文档同步（`:68`）；`webview2_background.rs:80-83` 注释改为统一的「`"light"` 保留、其余归一为 `"dark"`」口径，不再提 `set_profile` 偏 Auto。独立分支与共享分支（`emulated_media_value:28-31`）及 `normalize_color_scheme` 同口径，同一入口对任意输入语义一致。删除性推演：若恢复 `0=Auto`，`profile_color_scheme_value_normalizes_unknown_to_dark`（`:196-202`，覆盖 `"auto"`/`"LIGHT"`/`""`）变红。
- **R2 rev1 F2（low，`create_silent_webview` 静默路径注释未覆盖 fail-open）— 已关闭**：`browser.rs:265-267` 注释限定为「正常路径走独立 UDF」，并补充「`app_data_dir` 不可用时 fail-open 回默认 UDF，主题走下方每 WebView CDP，避免污染主界面 prefers-color-scheme」；`:270-271` 对 `shares_default_udf=true` 的 CDP 路径亦已注明；与函数文档 `:246-247` 一致。
- **R2 rev1 F3（low，注释指向私有模块 `webview2_profile::color_scheme_strategy`）— 已关闭**：`browser_webview_setup.rs:208-210` 指路改为公开入口 `adl_browser::webview2_apply_color_scheme`，策略定义处仅以文件说明「adl-browser 的 `webview2_profile.rs`」，不再写成跨 crate 可达路径；全仓外部消费点均为 `webview2_apply_color_scheme`。

## 新增发现

- 无。

## 记录不修

- **`data_subdir_for_location` 二次求值（沿用 rev1 记录，不修）**：`browser_webview_setup.rs:267-271` 先取 `sub` 供 debug 日志，再让 `resolve_webview_data_directory` 重算同一纯函数；无副作用、结果一致，仅为可选微优化。
- **`webview_data_directory` 的 `None` 分支经 `resolve_webview_data_directory(None, ...)` 再判一次（不修）**：行为等价于直接返回 `{ path: None, shares_default_udf: true }`，保持单点派生便于单测锁分支，非冗余守卫。
- **`emulated_media_params` 内部再次调用 `emulated_media_value`（不修）**：与 `set_emulated_color_scheme` 的 `value` 局部变量仅为日志取值复算，纯函数无分配，属可读性取舍。
- **文档类遗留（P5）**：进度文件中旧测试名/旧接线描述与 ADR/未改动旧机制措辞属 docs 范围，留 P5 统一同步，不在 R2 主表。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0。
