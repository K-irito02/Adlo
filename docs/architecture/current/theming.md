# 主题架构

视觉契约在 [设计系统](../../design-system/README.md)。本页规定偏好权限、运行时派生和绘制边界；尺寸、组件 API 与色阶不在此复述。

## 状态归属

- **后端**持久化 `themeMode`（`light | dark | system`）等外观偏好；Rune 壳经 `/app/preferences` 读写，不直接改配置文件。模式与实际主题分别保存或解析。
- **Rune 壳**（`adlo/rune-app/src/theme.rs`）定义亮/暗语义 token 与 `ThemeMode`：`ADLO_THEME` 提供启动期环境覆盖，`ThemeMode::resolve(system_dark)` 将 `system` 解析为实际明暗；`Theme` 直接向组件提供 `Color`/间距/圆角等 token。`ThemeMode::as_config_str` / `from_config_str` 负责偏好文件拼写。
- `system` 在渲染端跟随系统明暗变化并重解析；不重建整个壳状态，也不要求回后端读取。系统跟随必须生效且允许用户覆盖。
- 首帧配色由 Rune 壳启动时直接按解析后的 `Theme` 绘制，不存在 DOM/CSS 首帧闪回或 `localStorage` 缓存。

## 绘制与嵌入

- 普通界面消费 `Theme` 语义 token；组件不以长期硬编码颜色代替。中性提示及强度的允许范围归 [提示色规则](../../../.agents/rules/hint-color-usage.md)与 [设计规则](../../../.agents/rules/design-system.md)。
- 编辑器、差异/预览与第三方媒体等嵌入面使用同一套语义背景基线，不能靠局部覆盖系统颜色修正主题。
- 桌面浏览器 CEF 帧是 OSR `Pixels` 图像，按 Rune 浏览器面板的主题容器绘制；网页自身配色不由壳的 `Theme` 改写。两个壳（桌面/Web）的策略可不同，解析值、可访问性及用户感知行为须一致；资源落点见 [存储](storage.md)。
