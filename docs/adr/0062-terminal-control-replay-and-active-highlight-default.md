# 终端控制状态可见性重放与活动窗口高亮默认关闭

## 背景

- OpenCode TUI 在 Adlo 终端中首次启动时正常，但从中心标签切换（`TerminalView` 卸载/重挂）或视图重新可见后，鼠标移入会变成 I-beam。前端只订阅控制事件的变化，没有当前状态快照；后端 `terminal_engine` 只在 `last_scrollbar` / `last_mouse_shape` 变化时发送事件，`SetHidden(false)` 只补全量帧，不重放 `mouseTracking` 与已宣布的 OSC 22 `mouseShape`。
- 普通 shell 从不发送 OSC 22；libghostty-vt 的初始 `mouse_shape` 是 `Text`，不能把这一隐式默认值当成应用请求广播，否则会污染后端的 `mouseTracking` 指针回退。
- 终端「更多操作 → 活动窗口高亮」此前在 store 初始值、持久化 fallback 与网格 prop 默认值三处均为开启；用户明确要求默认关闭，同时保留手动开启与持久化。

## 决定

1. **重新可见时重放控制状态**：终端引擎收到 `SetHidden(false)` 时除标记全量帧外，在下一轮出帧中重放当前 `scrollbar` 状态（含 `mouseTracking`），并在曾向应用广播过 `mouseShape` 时重放当前形状。前端重挂后无需新增快照接口即可恢复指针语义。
2. **不广播隐式 `Text`**：引擎记录是否已宣布过 OSC 22 形状；初始 `Text` 不广播，只有观察到非 `Text` 形状或此前已宣布过形状时，才在形状变化时发送 `mouseShape` 事件。重新可见时同样只在已宣布过形状时重放，普通 shell 不收到伪造的 `mouseShape=text`。
3. **活动窗口高亮默认关闭**：`terminalSlice` 的 `terminalShowActiveHighlight` 初始值、`registry` 中 `adl:terminal.showActiveHighlight` 的回退值、`TerminalPaneGrid` 的 `showActiveHighlight` prop 默认值统一为 `false`。菜单勾选状态随三处默认值默认关闭；用户手动开启后仍按标签持久化，已有显式持久化 `true` 在重启/水合后保持开启。

## 考虑过的替代方案

- **前端订阅后主动请求状态快照**：需要新增请求/响应协议或复用渲染帧，且与事件流存在竞态；由后端在视图重新可见的入口重放当前状态更简单，并与既有控制事件保持同一真源。
- **每次重新可见都无条件重放 `mouseShape`**：会把 libghostty-vt 的隐式初始 `Text` 当成应用请求发给前端，普通 shell 下产生多余的 `mouseShape=text`，干扰 `mouseTracking` 下的默认指针判断。
- **只改 store 初始值，保留持久化 fallback 与组件 prop 默认开启**：损坏或缺失的持久化值、以及直接消费网格组件的场景仍会回到开启；三处默认值必须同步为关。
- **移除活动窗口高亮功能**：用户只要求默认关闭，仍需要手动开启与持久化能力。

## 后果

- 切换中心标签、`TerminalView` 重挂或视图重新可见后，OpenCode TUI 的 `mouseTracking=true` 与 OSC 22 `default` 指针立即恢复，不再回退成 I-beam；普通 shell 不会收到隐式 `mouseShape=text` 重放。
- 活动窗口高亮默认不渲染活动窗口描边；用户可在「更多操作」菜单开启或关闭，选择按终端标签持久化，显式开启过的实例重启后仍开启。
- 若应用在从未请求过非 `Text` 形状的情况下只请求 `Text`，该请求与隐式默认值无法区分，不会单独产生 `mouseShape` 事件；这是既有 OSC 22 默认值语义的边界。

## 相关

- 前序：[0057 终端引擎迁移到 Rust 原生 libghostty-vt](./0057-terminal-engine-libghostty-vt.md)、[0059 终端光标闪烁、输入回底、拖拽增益与菜单外点关闭对齐 Ghostty 默认](./0059-terminal-cursor-blink-scroll-and-menu-behavior.md)、[0061 终端快捷键隔离、输入协议与渲染几何补充决策](./0061-terminal-shortcut-isolation-input-and-rendering.md)
- 架构：[终端](../../architecture/features/terminal.md)
- UI 手册：[终端工具面板](../../operations/ui-manual/rightpanel/tools/terminal.md)
- 进度记录：[progress-2026-12-24-215944.md](../root-cause-to-close/2026-12/progress-2026-12-24-215944.md)
