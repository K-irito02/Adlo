## 范围

- scope：window-corners
- phase：r1
- rev：4
- 审查文件（按 manifest 归属）：`adlo/src-tauri/src/window_shape.rs`（84 行，未变）、`adlo/src-tauri/src/main.rs`（接线 3 处，未变）、`adlo/src-tauri/Cargo.toml`（`Win32_Graphics_Dwm` feature，未变）
- 上下文只读核对：`.review-diffs/adlo_src-tauri_src_window_shape.rs-r1-rev4.diff`、`..._main.rs-r1-rev4.diff`、`..._Cargo.toml-r1-rev4.diff`；rev3 快照与 `window-corners-r1-rev3-report.md`（历史结论与记录项）；工作区源码 `adlo/src-tauri/src/window_shape.rs`（全文）、`main.rs:1-40` / `main.rs:120-160` / `main.rs:305-374`、`Cargo.toml:55-94`
- 快照同一性核验：三份 rev4 diff 与 rev3 diff 的 SHA-256 逐一相同（`window_shape.rs` / `main.rs` / `Cargo.toml` 均 IDENTICAL），即本轮该 scope 无代码变化；交叉 grep 全部 `*-r1-rev4.diff`，`window_shape` / `corner_preference` / `DWMWCP` / `Graphics::Dwm` 只出现在本 scope 三文件，无跨 scope 引用改动。
- 方法：只读源码 + 快照哈希比对 + 删除性推演；未跑测试、未启动 dev server / 浏览器。所用端口：无，无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 上一轮（rev3）主表需修复项为 0，无遗留 finding 需在 rev4 复核。
- rev3 内唯一 finding F1 [low，日志]（注释「同一种偏好只告警一次」实际只覆盖连续同偏好）在 rev3 已关闭，理由：`window_shape.rs:62` 以 `1u32 << preference.0` 为两种偏好各置独立位（`3→bit 8`、`1→bit 2`，由 `window_shape.rs:81-82` 测试锁定数值），`window_shape.rs:63` `fetch_or(bit) & bit == 0` 判定首次，序列 3→1→3→1 只产生 2 条 warn，覆盖「最大化↔还原来回切换」。该结论在 rev4 仍成立：位图逻辑与测试数值在源码中逐字未改（`window_shape.rs:24-31`、`:56-71`、`:75-84`）。
- rev3 记录不修项（失败路径逐帧调用 DWM、去重无自动化回归保护、`hwnd()` 失败 warn 未去重、`Relaxed` 序、`pub` 可达范围、4px 设计来源、`is_maximized().unwrap_or(false)` 退化、`show()`→`apply()` 首帧、位图语义耦合偏好数值）本轮复核仍成立，见「记录不修」。

## 新增发现

- 无。rev4 仅重生成快照，本 scope 三文件与 rev3 逐字相同；接线（`main.rs:23` `mod window_shape;`、`main.rs:145` `on_page_load` 内 `window_shape::apply(&window)`、`main.rs:323-336` `Resized` 事件回调）与依赖 feature（`Cargo.toml:76-77`）均未变，无新回归、无契约错误、无新注释漂移。

## 记录不修

- **失败路径仍逐帧调用 DWM**：`APPLIED_PREFERENCE` 只在 `Ok(())` 后更新（`window_shape.rs:57-59`），Win10 上每个 `Resized` 仍会调一次 `DwmSetWindowAttribute` 并拿到失败（位图只抑制日志）。失败即返回的廉价系统调用；把失败也记为「已尝试」会牺牲瞬时错误重试机会，沿用 rev2 决定不改。
- **告警去重/成功守卫无自动化回归保护**：`corner_preference_is_small_when_restored_and_square_when_maximized`（`window_shape.rs:79-83`）只断言纯函数；删掉 `:43-45` 成功守卫或把 `:62-63` 退回无去重，该用例仍绿。DWM 调用无可注入 seam，为位图断言加 `as`/私有字段访问属把手工验证包装成测试；沿用 rev2 记录（设计说明 §4.1 声明圆角由用户实机确认）。
- **`hwnd()` 失败分支 warn 未去重**（`window_shape.rs:36-39`，rev1 已有）：主窗口存活时 `hwnd()` 正常返回，属冷路径，不构成缩放期刷屏。
- **两个原子都用 `Relaxed`**：`apply` 仅在主线程内联分发（`on_page_load` 与 `Resized` 回调），且两处守卫只需「值 / 位相等」语义，无需与其他内存建立 happens-before；即使跨线程也仅影响是否重复告警，不影响正确性。
- **rev1/rev2 既有记录项复核仍成立**：`pub fn apply` / `pub use imp::apply` 在 binary crate 内可达范围等同 `pub(crate)`（纯风格，无跨 crate 消费方）；「4px」出自已批准设计说明 `docs/superpowers/specs/2026-12-13-window-corners-diff-gutter-branch-order-design.md:18`；`is_maximized().unwrap_or(false)` 的 `Err` 实际不可达且退化行为（按还原态处理）正确；`show()` → `apply()` 同事件内生效，无首帧闪烁；两个相邻 `if let RunEvent::WindowEvent`（`main.rs:325` / `:339`）与既有 DragDrop 分支同风格；DWM 阴影 / 1px 边框保持、最大化动画圆角闪动留给用户实机手确认。
- **位图语义耦合 `preference.0` 数值**（仅两值、由测试锁定）：属可接受的内部编码；若未来新增偏好需同步确认位宽（32 位），非本轮问题，不改。
- **`1u32 << preference.0` 与 `& bit == 0` 可编译性**：`DWM_WINDOW_CORNER_PREFERENCE.0` 为 `i32`，`u32: Shl<i32>` 有实现；`&` 优先级高于 `==`，表达式即 `(fetch_or & bit) == 0`。主代理已报告 `cargo clippy` / `fmt` 通过（`check:review`），无编译层问题。
- 文档类问题（progress / design spec 是否复述告警去重与圆角口径）留给 P5，不进主表。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
