## 范围

- scope：window-corners
- phase：r2
- rev：1
- 审查文件（manifest 归属）：`adlo/src-tauri/src/window_shape.rs`（84 行）、`adlo/src-tauri/src/main.rs`（接线 3 处）、`adlo/src-tauri/Cargo.toml`（`Win32_Graphics_Dwm` feature）
- 上下文只读：`.review-diffs/adlo_src-tauri_src_window_shape.rs-r2-rev1.diff`、`..._main.rs-r2-rev1.diff`、`..._Cargo.toml-r2-rev1.diff`；`window-corners-r1-rev4-report.md`；工作区源码 `window_shape.rs:1-84`、`main.rs:120-169` / `:300-389`、`Cargo.toml:60-84`、`tauri.conf.json:19-26`、设计说明 `docs/superpowers/specs/2026-12-13-window-corners-diff-gutter-branch-order-design.md:10-60`
- 快照同一性：三份 r2-rev1 diff 与 r1-rev4 diff 的 SHA-256 逐一相同（三文件均 IDENTICAL），本轮该 scope 无代码变化；交叉检索 `*-r2-rev1.diff`，`window_shape` / `corner_preference` / `Graphics::Dwm` 只出现在本 scope 三文件。
- 方法：只读源码 + 快照哈希比对 + 删除性推演；未跑测试/门禁、未启动 dev server / 浏览器。所用端口：无；无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 rev4 结论为零项，无未关闭 finding 需在本轮复核。
- R1 rev3 唯一 finding F1（「同一种偏好只告警一次」实际只覆盖连续同偏好）已在 rev3 关闭；本轮 `window_shape.rs:62-63` 位图逻辑与 `:81-82` 测试数值逐字未改（`1u32 << 3` 与 `1u32 << 1` 两位互不碰撞），结论仍成立。

## 新增发现

- 无。按本轮关注点（死代码 / 多余防御与重复守卫 / 诊断日志 / 无效导出）逐项核对：
  - **死代码**：`apply` 两个 cfg 分支都有真实调用方（`main.rs:145`、`main.rs:333`）；`corner_preference_for`（`window_shape.rs:29`）被 `apply`（`:42`）与测试（`:80`）使用；非 Windows 的 no-op `apply`（`:6-7`）是跨平台编译占位。无零引用符号。
  - **重复守卫**：`APPLIED_PREFERENCE`（`:43-45`）与 `WARNED_PREFERENCES`（`:62-63`）职责不同——前者抑制成功路径的逐帧 DWM 调用，后者抑制失败路径的重复告警；删任一都会退回 R1 已修的问题（缩放期重复系统调用 / 告警刷屏），不属根因修复后的残留防御。
  - **诊断日志**：仅两条 `tracing::warn!`（`:37` 与 `:64-68`），均为生产失败告警且失败告警已按偏好去重；无逐帧 debug/info 日志可删或降级。
  - **导出**：`pub fn apply` / `pub use imp::apply` 在 binary crate 内可达范围等同 `pub(crate)`（已记录，纯风格，无跨 crate 消费方）；`pub(super) corner_preference_for` 为测试可见性所需。
  - **依赖 feature**：`Cargo.toml:76-77` 的 `Win32_Graphics_Dwm` 有直接调用点（`window_shape.rs:17-20` 导入 `DwmSetWindowAttribute` 等），非冗余依赖。
  - **注释一致**：`:1-4`、`:22-26`、`:46-47`、`:61` 与实现逐句相符；`main.rs:324` 的「尺寸变化后按当前状态重新应用」对应 `:325-336`；`decorations: false` 与 `tauri.conf.json:25` 一致；「4px」出自设计说明 `:18`。接线无回归、无契约错误。

## 记录不修

- 已核对的 R1 记录项复核仍成立：`pub`→`pub(crate)` 纯风格；`is_maximized().unwrap_or(false)` 的 `Err` 路径不可达、退化到还原态处理正确；Win10 失败路径仍逐帧调用 `DwmSetWindowAttribute`（廉价且告警只一条，沿用 rev2 决定）；告警去重 / 成功守卫无自动化回归保护（DWM 无可注入 seam，补断言属把手工验证包装成测试，圆角由用户实机确认）；`hwnd()` 失败 warn 未去重（冷路径）；两个原子用 `Relaxed` 足够（仅主线程内联分发，只需值/位相等语义）；`1u32 << preference.0` 与 `& bit == 0` 的可编译性由本轮 `check:review` 的 clippy/fmt 覆盖；`WARNED_PREFERENCES` 位宽耦合偏好数值（仅两值，由测试锁定）；`main.rs:325` / `:339` 两个相邻 `RunEvent::WindowEvent` 分支与既有 DragDrop 分支同风格。
- DWM 阴影 / 1px 边框保持、最大化动画圆角闪动仍待用户实机手确认（OS 级，DOM 读不到）。
- 文档类（进度文件 / 设计说明措辞）留 P5 统一同步。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
