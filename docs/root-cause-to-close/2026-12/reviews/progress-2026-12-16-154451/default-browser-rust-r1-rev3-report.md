## 范围

- scope：default-browser-rust
- phase：r1
- rev：3
- 复审依据：`.review-diffs/manifest-r1-rev3.md`、本 scope 的 rev3 diff 与当前源码（`adlo/src-tauri/src/default_browser.rs`、`adlo/src-tauri/src/single_instance.rs`）、rev2 报告与进度文件 P4 修复记录；rev3 对 scope 的改动仅为两处 `cfg` 门控。
- 未运行测试套件；本次改动不新增测试用例，按源码与 cfg 条件核对无回归。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- rev1 F1（medium，`CreateNamedPipeW` 失败哨兵判断）— 已关闭：`single_instance.rs:179-180` 仍同时拒绝 `INVALID_HANDLE_VALUE` 与 null，`pipe_server_loop`（:199-202）告警并 `break`，`boot`（:237-247）线程启动失败关闭 mutex，用例（:256-260）保留。
- rev1 F2（medium，`open_external_smart` 兜底缺口）— 已关闭：`default_browser.rs:65-74` 的 `adlo_handles_target` 仍覆盖 http/https 与 `.html` file+`html_default`，Windows 调用点（:351-358）与非 Windows `open`/`xdg-open`/明确错误分支（:399-432）保持不变。
- rev1 F3（low，`LinkOpenMethod` 注释）— 已关闭：`adlo/crates/types/src/types/config.rs:74-76` 仍只说明 `middle|panel` 与大小写宽容，无 `EXTERNAL` 承诺。
- rev1 F4（low，死字段 `registered`）— 已关闭：`default_browser.rs:14-20` 无该字段，前端四端桥接与 fixtures 已同步删除。
- rev1 F5（low，新增 `pub`/文档）— 已关闭：常量私有、内部函数 `pub(crate)`/`pub(super)` 且补消费方文档（`default_browser.rs:5-10、14、22、76-78` 等；`single_instance.rs:15-17、22-24、37-39、216-217`）。
- rev2 F1（low，`adlo_handles_target` 非 Windows cfg 回归）— 已关闭：`default_browser.rs:64-65` 已加 `#[cfg(any(windows, test))]`，生产调用位于 `#[cfg(windows)] mod platform`、测试位于 `#[cfg(test)]`，非 Windows 非测试构建不再编译无调用方的该函数（test 构建仍保留跨平台单测）。同报告记录的预存项 `single_instance.rs:43-44` 的 `deliver` 也已加 `#[cfg(windows)]`，其唯一调用点仍位于 `#[cfg(windows)] mod imp` 内，非 Windows 构建已无该 dead_code 警告。
- 复核结论：两处 cfg 改动均未改变 Windows 运行时路径（`cfg(windows)` 为真时照常编译/调用），未引入新行为或配置解析回归；rev1/rev2 其余已关闭项均保持关闭。

## 新增发现

- 无。

## 记录不修

- 文档漂移（沿留 P5）：`docs/operations/ui-manual/rightpanel/tools/settings.md:279-294` 仍写网址链接三选一（含外部浏览器）/文件打开方式行 `openMethod:fileOpenMethod`；`docs/superpowers/specs/2026-10-18-open-method-and-preview-links-design.md`、`docs/superpowers/plans/2026-10-18-open-method-and-preview-links.md` 仍记载 `FileOpenMethod` / `linkOpenMethod='external'` 默认 `panel`。
- 可选测试加强（沿留）：`adlo_handles_target_covers_http_https_and_html_files` 未覆盖 `html_default=false` 时本地 `.html` 应返回 false；实现正确，不单独计入需修复。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0。
