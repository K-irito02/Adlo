## 范围

- scope：rust
- phase：r2
- rev：2
- 范围文件：`adlo/src-tauri/Cargo.toml`、`adlo/src-tauri/installer-hooks.nsh`、`adlo/src-tauri/permissions/digital-life.toml`、`adlo/src-tauri/src/adl_server.rs`、`adlo/src-tauri/src/commands/update.rs`、`adlo/src-tauri/src/main.rs`、`adlo/src-tauri/src/update_stage.rs`（只审 r2 rev2 完整快照 diff；其中与 rev1 相比仅 `adlo/src-tauri/src/commands/update.rs` 变化）。
- 验证：未运行测试与门禁（R2 只读清理复审，按源码对照与删除性推演核对）；未启动 dev server / 浏览器，无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，`commands/update.rs:3-5` 模块职责注释与实现不符）：**已关闭**。当前模块注释为「本模块负责『按来源顺序检查、合并结论、把进度转给前端、安装已暂存的安装包』；清单解析与下载交给官方 `tauri-plugin-updater`；暂存落盘、minisign 签名与签名内版本校验、重启恢复及过期/遗留临时目录清理在 `update_stage`（带单测）」。与实现逐项对照：检查/合并由 `resolve_update`（`update.rs:475-526`，`check_one` 走插件 `.check()`）完成；进度事件由 `download_inner`/`app_update_install` emit；安装由 `app_update_install` 经 `load_staged_blocking` + `launch_installer`；`stage_update`/`verify_update_signature`/`signed_version_matches`/`load_staged_update`/`clear_staged_update`/`cleanup_legacy_temp_updaters` 均在 `update_stage.rs` 且含 `#[cfg(test)] mod tests`（`update_stage.rs:329-515`）。第二段「落盘到 `<数据根>/updates/`、重启/安装失败后恢复已下载、过期/校验失败/已更新后清理」与 `storage_root()` + `updates_dir`、`launch_installer` 失败不清理暂存、`load_staged_update`/`app_update_check` UpToDate 分支调用 `clear_staged_update` 一致。
- F2（low，`commands/update.rs:108-123` `staged_matches_version` 多余 `Option` 与 None 分支）：**已关闭**。`staged_matches_version` 目标版本已收窄为 `target_version: &str`（`update.rs:108-113`），`staged_matches_version_blocking` 为 `target_version: String` 并在闭包传 `&target_version`（`:137-148`），无 `(None, _)` 分支；唯一生产调用 `app_update_check`（`:174-179`）直接传 `version.clone()`；`std::sync::Mutex` 导入已随内存下载态一并移除。测试 `staged_matches_version_keeps_matching_package_and_clears_other_cases`（`:607-620`）覆盖匹配（保留 `installer.exe` 且返回 true）、目标版本不匹配（清理 `updates` 目录并返回 false）、过期（当前版本 1.0.0 时加载失败清理并返回 false）三例；删除 `Some(_)` 清理分支或 `load_staged_update` 的过期清理均会使对应断言变红。

## 新增发现

- 无。rev2 仅改动 `commands/update.rs` 的模块注释、`staged_matches_version`/`staged_matches_version_blocking` 签名及对应测试，未引入新回归、死代码或注释漂移；`staged_matches_version` 的文档注释「只保留与 `target_version` 匹配的暂存包；不匹配的清理掉」与实际分支一致，测试标题与三条断言一致。

## 记录不修

- 无新增 P5 台账项（本轮未改动文档/契约；R1 已登记的 4 条 rust 相关 P5 同步项继续留在进度文件 `P5 待办台账`）。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
