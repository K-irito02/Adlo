# 主题架构

视觉契约在 [设计系统](../../design-system/README.md)。本页规定偏好权限、运行时派生和绘制边界；尺寸、组件 API 与色阶不在此复述。

## 状态归属

- **后端**持久化 `themeMode`（`light | dark | system`）等外观偏好；WebView 经偏好接口读写，不直接改配置文件。模式与实际主题分别保存或解析。
- **前端** `ThemeController` 解析模式并向界面提供实际主题；组件传 `mode`，不自行写 `document.documentElement.dataset`。唯一写者负责 DOM 与中心持久化缓存，并在 `data-theme` 上产出解析出的亮/暗值；HTML 的首帧预置防闪回。实现入口见 [主题变量](../../../adlo/frontend/src/styles/themes.css)。
- `system` 在渲染端监听变化并重解析；不重建整个 Store，也不要求回后端读取。系统跟随必须生效且允许用户覆盖。

## 绘制与嵌入

- 普通界面走 CSS 变量/语义 token，组件不以长期硬编码颜色代替；中性提示及强度的允许范围归 [提示色规则](../../../.agents/rules/hint-color-usage.md)与 [设计规则](../../../.agents/rules/design-system.md)。
- 第三方对象接口由适配器把语义 token 解析为实际色值，不传 `var(…)` 或 `transparent`。CodeMirror、merge、minimap 与编辑区 rail 共用可读背景基线，不能靠给 gutter 上状态色修正主题。
- Windows 的 WebView2 子页有单独的 [UDF/主题策略](builtin-browser.md#配置与安全边界)；这里不假定一个 DOM 监听能控制全部原生控件。两个壳的策略可不同，解析值、可访问性及用户感知行为须一致；资源落点见 [存储](storage.md)。
