## 范围

- scope：browser-theme
- phase：r1
- rev：2
- 审查文件（本轮最新完整快照 diff `manifest-r1-rev2.md`）：`adlo/crates/browser/src/lib.rs`、`adlo/crates/browser/src/webview2_profile.rs`、`adlo/src-tauri/src/commands/browser.rs`、`adlo/src-tauri/src/commands/browser_webview_setup.rs`、`adlo/src-tauri/src/tauri_webview_handle.rs`
- 只读审查：未运行测试/门禁，未启动 dev server/浏览器，无端口使用与残留；测试有效性用删除性推演判定。其他 scope 文件仅作上下文读取。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（注释/文档漂移）：已关闭。
  - `browser_webview_setup.rs:1090-1097` 文档已改为「背景色 + 主题策略」分流描述（独占 UDF 同步 Profile 首帧生效；共享默认 UDF 每 WebView CDP 异步下发、不改环境级与 #4920 语义），不再承诺共享路径首帧前完成；`:1171-1172` 导航注释同步改为「CDP 分支已发起 Emulation（完成回调只记录日志），Profile 分支同步生效」；`:274-277` fail-open warn 注释已删去「跨宿主闪主题可能复发 / 静默复发无从排查」，改为 CDP Emulation + 留痕说明；`:1104-1107` 竞态示例措辞同步为 applies。
  - `browser.rs:78-82`、`:88-90` 改为区分 isolated UDF（sync Profile）与 shared default UDF（含 fail-open，per-WebView CDP）；`:243-248` `create_silent_webview` 文档说明「正常路径独立 UDF；app_data_dir 不可用时 fail-open 回默认 UDF（shares_default_udf=true），主题走每 WebView CDP」，`:269-271` 相邻注释一致；`:209-210` 同步说明共享默认 UDF 浏览器主题走 CDP、不改环境级。
  - `tauri_webview_handle.rs:8-10`、`:94-98` 与 `webview2_profile.rs:1-8`、`:51-58`、`:99-104`、`:142-143` 注释均与最终分流一致，未见仍按旧「同步 Profile」机制陈述的残留。
  - 逐条核对注释承诺与实现：共享分支 `apply_color_scheme` → `emulated_media_value/params` 仅 `"light"` 保留、其余归一 `"dark"`，与 `normalize_color_scheme`（`webview2_background.rs:84-89`）一致；独占分支保留同步 `SetPreferredColorScheme`；`normalize_color_scheme` 在两个创建入口与 `set_color_scheme_for_all` 均已归一，展示值仅 `light|dark`。
- F2（测试仅锁策略映射、未覆盖派生与 CDP 参数）：已关闭（按降级/抽纯函数方案）。
  - 新增 `resolve_webview_data_directory`（`browser_webview_setup.rs:242-257`）为 `webview_data_directory` 的生产消费纯函数；用例 `resolve_webview_data_directory_marks_default_udf_sharing_for_all_fallbacks`（`:1269-1301`）覆盖 panel、共享 center、缺省 None、未知 location、center/silent 的 `app_data_dir` 缺失 fail-open（shared=true），以及中心关闭共享与 silent 正常独立 UDF（path=base/webview/{center,silent}，shared=false）。删除性推演：把 `Some(base)` 分支 shared 改成 true、把 `None` app_data_dir 分支 shared 改成 false、或改 `data_subdir_for_location` 的 silent/center 分组，对应用例均变红。
  - CDP 参数构造抽为 `emulated_media_value` / `emulated_media_params`（`webview2_profile.rs:26-38`）并被 `set_emulated_color_scheme` 生产消费；用例 `emulated_media_value_and_params_normalize_the_same_way`（`:176-189`）覆盖 `light`、`dark`、`auto`、`LIGHT`、`""` 的取值与 JSON 形状，改映射或 JSON 字段/值即变红。
  - 策略决策仍收敛于 `apply_color_scheme` 单一出口消费 `color_scheme_strategy`（`:144-149`），两个调用点（`browser_webview_setup.rs:1169`、`tauri_webview_handle.rs:100`）不再各自 if/else 选 API；`lib.rs:55-56` 仅导出经 cfg 限定的 `webview2_apply_color_scheme`。
  - 用例标题/注释已按现状限定：测试注释明确为「策略单测」，并指向 `resolve_webview_data_directory` 用例覆盖派生，不再宣称端到端锁根因；测试名与断言一致（`color_scheme_strategy(true/false)` 映射）。
- F3（非 Windows `shares_default_udf` 未读导致 dead_code）：已关闭。
  - `tauri_webview_handle.rs:108-112` 非 Windows 分支已加 `let _ = self.shares_default_udf;`，字段在两种 cfg 下均有读取；`apply_theme_and_navigate_for_platform` 非 Windows 分支 `:1212` 同样消费参数；`adl_browser::webview2_apply_color_scheme` 的导出（`lib.rs:55-56`）与两处调用（`browser_webview_setup.rs:1169`、`tauri_webview_handle.rs:100`）均位于 `#[cfg(windows)]` 块内，非 Windows 构建不引用该符号。
  - `webview2_profile.rs` 顶层 `ColorSchemeStrategy` / `color_scheme_strategy` / `emulated_media_value` / `emulated_media_params` 均 `#[cfg(any(windows, test))]`：Windows 下被 `imp` 消费，测试下被用例消费，非 Windows 非测试不编译，无死代码/未用导入告警风险；`pub(crate)` 范围合理，无新增未被消费的 `pub` 导出。

## 新增发现

- 无。

## 记录不修

- **ADR 0001 决策漂移（P5，`domain-modeling`）**：`docs/adr/0001-browser-udf-isolation.md` 仍描述旧的「共享模式主题互不干扰不保证 / fail-open 跨宿主闪主题可能复发」后果，本轮共享默认 UDF 一律每 WebView CDP 后该机制已变，按 review-brief §5.2.1 留 P5 同步 Status/Consequences。
- **文档/进度同步（P5）**：`docs/root-cause-to-close/2026-12/progress-2026-12-21-223418.md` 中仍引用旧测试名 `shared_default_udf_must_use_per_webview_cdp_emulation` 与旧接线描述，属 docs 范围，留 P5 统一修正。
- **未改动文件同源旧机制措辞（仅记录）**：`adlo/crates/browser/src/browser_navigation.rs:14-16`、`adlo/crates/plugin/src/content.rs:321-323` 仍以 Profile `PreferredColorScheme` 解释主题/媒体查询机制；不在本轮 5 文件快照范围，留 P5 或后续顺带同步。
- **已核实不构成绕过（无 finding）**：`adlo/crates/tauri-runtime-wry-patched/src/lib.rs:5081`（wry `with_theme(window.theme())`）与 `:4291-4304`（OS `ThemeChanged` 时 `webview.set_theme`）仍会经 wry 调 `Profile.SetPreferredColorScheme`，但值恒取主窗口/OS 主题（`tauri.conf.json` 未设固定 theme），与应用内显式主题切换无关；共享默认 UDF 在每 WebView CDP 覆盖下不会把应用选定主题写回环境级，不复活 #4920。该行为为预存的运行时行为、不在本轮 diff 范围，故不产出 finding。
- `browser.rs:243` 旧注释「配色仅用于 INIT_SCRIPT 背景色」与静默路径仍调用 `apply_theme_and_navigate_for_platform` 的现状略显宽松（预存、非本轮改动）；现有相邻新注释已明确 fail-open/CDP 分流，不构成本轮返修项。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0。
