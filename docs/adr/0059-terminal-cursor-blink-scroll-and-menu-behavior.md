# 终端光标闪烁、输入回底、拖拽增益与菜单外点关闭对齐 Ghostty 默认

## 背景

终端迁移到 libghostty-vt（ADR 0057）并完成连续 resize/滚动条优化（ADR 0058）后，用户反馈四项体验问题：

- 光标始终是静止实心方块，聚焦时不闪烁，失焦后也不显示空心方块；
- 焦点在历史视口时，按 Enter/输入命令不会像常见终端那样自动回到底部；
- 垂直滚动条拖拽比预期慢，长 scrollback 需要多次拖动；
- 打开工具栏最右侧「更多操作」菜单后，点击终端区域菜单不关闭。

排查结果：

- 光标：libghostty-vt 的 mode 12（`cursor_blinking`）默认关闭，wrapper 初始化未设置 `DEFAULT_CURSOR_BLINK`；前端也没有闪烁定时器，仅在帧中读取 `cursor.blinking`；失焦空心样式虽已有渲染支持，但未按焦点状态切换。
- 回底：后端引擎只在收到 `Scroll` 命令时滚动视口，输入编码写入 PTY 后不调整视口。Ghostty `Config.zig` 的 `scroll-to-bottom` 默认是 `keystroke, no-output`：用户按键产生 PTY 数据时回底，新输出本身不回底；粘贴路径同样总是回底（`Surface.zig`）。
- 滚动条：`TerminalView.handleScrollbarPointerMove` 按轨道/总位移 1:1 映射，长内容下拖满整条轨道只为 `maxOffset` 的基础位移，体感偏慢。
- 菜单：`useTerminalMenus` 在 `document` 冒泡阶段监听 `mousedown`；终端画布 `onPointerDown`/`onMouseDown` 对主按键调用 `preventDefault()`，在 Chromium/WebView2 中抑制兼容 `mousedown` 事件，导致文档监听收不到。

## 决定

1. **光标呈现**：后端引擎初始化时设置 `DEFAULT_CURSOR_BLINK=true`（`ghostty-vt` wrapper 新增 `set_default_cursor_blink`），`reset`/RIS 后仍保持默认闪烁。前端新增 `resolveTerminalCursor`，按 Ghostty `renderer/cursor.zig::style` 优先级解析：视口缺失不渲染 → IME 预编辑期间隐藏画布光标（2026-12-24 由 ADR 0061 修订：改由预编辑覆盖层内的 DOM 光标块呈现，2026-12-26 0061 修订：光标位置跟随输入法选区，可在预编辑内移动） → 终端显式隐藏不渲染 → 失焦显示静态 `block-hollow` → 聚焦且 `blinking` 按 600ms 半周期切换显示/隐藏 → 否则使用终端请求样式。闪烁定时器仅在输入焦点、窗口焦点与视图可见同时成立时运行；程序关闭 mode 12 时保持实心静止，不触发周期重绘。
2. **输入回底**：`EngineCommand::Key`/`Text`/`Paste` 编码得到非空 PTY 数据后，若滚动条不满足 `offset + len >= total`，调用 `scroll_viewport_bottom` 并置 `pending_force_full` 与 `need_frame`；同一批次随后输出新的 `scrollbar` 状态。`EngineCommand::Output` 不自动回底，保留用户上滚阅读历史的行为。
3. **滚动条拖拽增益**：`TerminalView` 指针位移映射乘 `SCROLLBAR_DRAG_GAIN = 1.5` 后再按 `[0, maxOffset]` 截断；本地浮点预览、rAF 合并、行去重与松手确认策略不变。
4. **菜单外点关闭**：`useTerminalMenus` 改在 `document` 捕获阶段监听 `pointerdown`，在终端 `preventDefault`/`stopPropagation` 之前完成外点判断；菜单容器（包括触发按钮）内的指针事件不关闭。点击终端区域时同时清理未确认的滚动条松手预览，避免残留本地 offset 覆盖新的底部状态。

## 考虑过的替代方案

- **仅靠 libghostty-vt 的 `cursor.blinking` 字段**：字段只表达终端模式，不驱动时间相位；必须有前端定时器才能闪烁。
- **在失焦时用低透明度实心光标**：与 Ghostty 的空心方块语义不一致，且用户明确要求静止空心。
- **新输出到达时也强制回底**：会打断用户上滚查看日志/历史；Ghostty 默认 `no-output`，仅在用户产生输入时回底。
- **继续使用 `mousedown` 并在终端放手 `preventDefault`**：会破坏终端阻止文本选中/右键菜单等既有指针语义；捕获阶段 `pointerdown` 更直接。
- **滚动条仅提高每次 `scroll row` 的行数而不改本地预览**：拇指仍按指针 1:1 跟随，体感增益只体现在后端回包，产生跳变；在预览映射处统一乘增益更一致。

## 后果

- 聚焦终端时光标默认 600ms 闪烁；点击终端外区域/窗口失焦时立即变为静止空心方块，重新聚焦恢复闪烁；IME 预编辑期间隐藏画布光标，光标块显示在预编辑覆盖层内并跟随输入法选区（ADR 0061 修订）。
- 上滚历史后按键、Enter、输入法提交或粘贴会立即跳回底部；用户仅上滚阅读时，后台输出不会抢回视口。
- 长 scrollback 下拖满滚动条轨道可覆盖 1.5 倍滚动范围（截断到 `[0, maxOffset]`），拖动仍连续跟手。
- 点击终端区域会关闭「更多操作」/Shell 菜单；点击菜单自身与触发按钮保持原有开合行为。
- 终端引擎输出侧仍不主动回底，符合 Ghostty 默认配置；若未来需要可配置策略，可在引擎层扩展。

## 相关

- 前序：[0057 终端引擎迁移到 Rust 原生 libghostty-vt](./0057-terminal-engine-libghostty-vt.md)、[0058 终端连续 resize 与滚动交互按 Ghostty 模型收敛](./0058-terminal-continuous-resize-and-smooth-scroll.md)；预编辑光标与快捷键/渲染补充见 [0061 终端快捷键隔离、输入协议与渲染几何补充决策](./0061-terminal-shortcut-isolation-input-and-rendering.md)
- 架构：[终端](../../architecture/features/terminal.md)
- 进度记录：[progress-2026-12-22-184758.md](../root-cause-to-close/2026-12/progress-2026-12-22-184758.md)
