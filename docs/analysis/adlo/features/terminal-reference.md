# 终端源码参照

设计、生命周期与行为边界只在 [终端架构](../../../architecture/current/terminal.md) 解释。本页是旧 xterm 分析的可检索替代：按子系统找当前入口，不维护全仓文件名、尺寸常量快照或重复生命周期。

| 子系统 | 优先读 | 比较用途 |
| --- | --- | --- |
| 运行时、身份与 teardown | [terminalPtyRuntime.ts](../../../../adlo/frontend/src/app/features/terminal/terminalPtyRuntime.ts) · [terminalSessionRegistry.ts](../../../../adlo/frontend/src/app/features/terminal/terminalSessionRegistry.ts) · `terminalTiming.ts` | 运行实例与账本不同：PTY 存在不等于组件已就绪，已退役会话不能复用 |
| 传输、帧与控制 | `shared/ipc/terminal-protocol.ts` · `shared/ipc/pty-ws.ts` · `crates/server/src/pty_ws.rs` | 所有模式共用的数据形状；控制事件与 frame 数据分流，图片不等于 CSS 文本缓存 |
| 模型与渲染 | `features/terminal/model/`、`features/terminal/renderer/`、`components/terminal/TerminalView.tsx` | 选择器中按布局帧、光标、字形、图像和预编辑查看；Canvas2D 不只是 WebGL2 转换色调 |
| 布局与动作 | `features/terminal/terminalPaneLayout.ts`、`useTerminalPaneLayout.ts`、`useTerminalPaneController.ts`、`components/terminal/TerminalPaneGrid.tsx` | 树/矩形和标签、paneId 分开；按标签恢复保拓扑，不按当前屏幕格重新命名 |
| 面板与持久化 | `features/terminal/TerminalPanel.tsx`、`features/center/CenterTerminalView.tsx`、`stores/slices/terminalSlice.ts` | 中心/右侧 Shell 与工作区绑定不是同字段，侧栏位置切换不改绑定的工作区 |
| 输出与进程 | `crates/pty/src/coalesce.rs`、`crates/server/src/terminal_engine.rs` | 输出合批、队列背压、resize ack 和输出缓冲的区别，见 ADR 0052/0069 |
| 快捷键、输入法回归 | `features/terminal/terminalInput.ts`、`useTerminalSplitShortcuts.ts`、相关 `*.behavior.test.tsx` 与 crate 的 `terminalInput`/PTY 测试 | composing、AltGr、保留组合、窄与隐藏布局、阴影/残影的行为证据 |

## 旧架构到现行入口

旧研究的 xterm.js 池、面板调度和其前端桥接是历史实现。现行是后端渲染状态＋前端帧解码绘制、WebSocket（+ HTTP 可达性）与共享 pane controller。旧 `TerminalPanel` / `XtermTerminal` 名称不能当作仍存在的文件或接口；查询功能应先定位目录再按名称看调用点，xterm 的旧设计与代码可在上游/旧版本取得。测试通过的是当前行为，不能用旧截图或原 xterm 文件替代。

代码数量、字段、常量和资源上限从上述路径实际导出取；相应接口与改动要求见 [终端架构](../../../architecture/current/terminal.md#变更时同步)。
