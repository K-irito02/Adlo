## 范围

- scope：default-browser-rust
- phase：r2
- rev：2
- 复审依据：`.review-diffs/manifest-r2-rev2.md`、本 scope 的 r2-rev2 diff 与当前源码（`adlo/src-tauri/src/default_browser.rs:117、361`、`adlo/src-tauri/src/single_instance.rs:216`）、`.review-diffs/default-browser-rust-r2-rev1-report.md`；本次 rev2 对本 scope 的改动仅三处注释措辞，无代码逻辑变更。
- 未运行测试套件；按源码与 diff 逐行核对注释准确性与回归。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- r2 rev1 F1（low，注释与实现漂移：`status()` 消费方、`set_reg_value` SAFETY 生命周期、`imp::boot` 转发措辞）— 已关闭：
  - `default_browser.rs:361` 顶层 `status()` 注释已改为“消费方：`commands::default_browser::default_browser_get_status`”，与唯一调用点 `commands/default_browser.rs:8` 一致，不再声称 `platform::open_external_smart` 消费顶层包装。
  - `default_browser.rs:117` SAFETY 注释已改为“`RegCreateKeyExW` 成功后返回的 key 在 `RegSetValueExW` 无论成功或失败后均于下方关闭一次，创建失败时提前返回、无句柄可关”，与 :131-147 控制流（创建失败早退、成功路径 :142 关闭一次）逐句相符。
  - `single_instance.rs:216` `imp::boot` 文档已改为“已尝试转发参数并应退出”，与管道不可用时 `send_to_primary` 仅告警返回后仍关闭 mutex 并 `process::exit(0)` 的路径相符。
- 回归复查：三处均为注释文本改动，函数签名、控制流、cfg 门控与 r2 rev1 接受的代码一致；未新增死代码、冗余守卫、调试日志或注释计数/清单漂移。r2 rev1 记录的其余已关闭项（rev1 F1–F5、rev2 F1）保持关闭。

## 新增发现

- 无。

## 记录不修

- 文档漂移（沿留 P5）：`docs/operations/ui-manual/rightpanel/tools/settings.md:279-294` 仍写网址链接三选一（含外部浏览器）/文件打开方式行 `openMethod:fileOpenMethod`；`docs/superpowers/specs/2026-10-18-open-method-and-preview-links-design.md`、`docs/superpowers/plans/2026-10-18-open-method-and-preview-links.md` 仍记载 `FileOpenMethod` / `linkOpenMethod='external'` 默认 `panel`。
- 可选风格（非需修复）：`default_browser.rs:406-408` 非 Windows 分支 `let _ = parsed;` 显式丢弃校验结果；`platform::{register,open_default_apps_settings}` 仍为私有模块内 `pub fn`。
- 可选测试加强（沿留）：`adlo_handles_target_covers_http_https_and_html_files` 未覆盖 `html_default=false` 时本地 `.html` 返回 false；实现正确，不单独计入需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
