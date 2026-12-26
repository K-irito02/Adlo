## 范围

- scope：rust
- phase：r1
- rev：3
- 范围文件：`adlo/src-tauri/Cargo.toml`、`adlo/src-tauri/installer-hooks.nsh`、`adlo/src-tauri/permissions/digital-life.toml`、`adlo/src-tauri/src/adl_server.rs`、`adlo/src-tauri/src/commands/update.rs`、`adlo/src-tauri/src/main.rs`、`adlo/src-tauri/src/update_stage.rs`（只审 rev3 完整快照 diff；其余文件只读上下文）。
- Spec 轴核对（需求真源 `docs/root-cause-to-close/2026-12/progress-2026-12-26-231740.md` 事项 1/2）：PREINSTALL/PREUNINSTALL 等待与超时退出、`ADL_SIDECAR_IMAGE`、`KillOnCloseJob::terminate_all`、`updates/` 暂存（installer.exe + meta.json）与失败清理、大小/sha256/minisign 签名与签名内版本比对、`app_update_staged`（命令注册与权限同步）、`UpdateCheck.downloaded`、`/P /UPDATE /R /ARGS` 参数与 `escape_nsis_current_exe_arg`、启动失败保留暂存包、旧临时目录清理均与需求一致；未发现新增 Spec 轴需修复项。
- 验证：未运行完整测试套件，也未单独运行测试；以只读源码 + 删除性推演核对 rev3 的断言与实现。未启动 dev server / 浏览器，无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（钩子测试只覆盖部分等待行）已关闭：`installer_hooks_wait_for_every_bundled_resource_and_sidecar`（`adlo/src-tauri/src/commands/update.rs:679-772`）现在分别切出 `NSIS_HOOK_PREINSTALL`/`NSIS_HOOK_PREUNINSTALL` 宏体，抽取全部 `!insertmacro ADL_WAIT_FILE_UNLOCKED ` 行并按「数量等于期望集合 + 每个目标都存在且以对应 timeout 标签结尾」断言。PREINSTALL 期望集合为主 exe、`adl-server.exe`、`ghostty-vt.dll`、`uninstall.exe` + `tauri.conf.json` 全部 `bundle.resources`（9 行，匹配 `installer-hooks.nsh:45-53`）；PREUNINSTALL 期望 `adl-server.exe`、`ghostty-vt.dll` + 全部 resources（7 行，匹配 `:70-76`）。PREINSTALL 还断言 `nsExec::Exec` 使用 `${ADL_SIDECAR_IMAGE}`，两个宏均断言 timeout 标签分支含 `MessageBox MB_OK|MB_ICONSTOP` 与 `Quit`（`:722-738`、`:766-771`）。删除任一等待行会因数量不等且目标缺失变红；改坏 timeout 标签、删除超时提示/退出也会变红。
- F2（写临时文件失败不清理、注释大于实现）已关闭：`stage_update`（`adlo/src-tauri/src/update_stage.rs:196-212`）把 `fs::write(&tmp_installer, bytes)?` 与 `write_json_file(&tmp_meta, &meta)?` 包进闭包，`write_result` 为 Err 时调用 `cleanup_temp_files(&dir)` 后再返回；两个 `fs::rename` 失败路径同样清理。函数注释「两个文件先写齐临时文件，再依次替换，失败时清理临时文件」与实现逐句相符，第二条注释关于替换中途失败/崩溃由加载期校验拒绝并清理也与 `load_staged_update`（`:225-272`）行为一致。
- 审查覆盖：rev3 的 rust 变更集中在 `commands/update.rs`（钩子测试对齐）与 `update_stage.rs`（写失败清理），未发现由这两处修复引入的新回归或契约错误；其余 rust 文件（`installer-hooks.nsh`、`adl_server.rs`、`main.rs`、`Cargo.toml`、`permissions/digital-life.toml`）内容与 rev2 已核口径一致，逐条复核后无新增问题。

## 新增发现

- 无。

## 记录不修

- 无新增文档/ADR 漂移；rev1 的 4 条 P5 文档同步项仍保留在进度文件 `P5 待办台账` 中，本轮不重复登记。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
