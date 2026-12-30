# 终端源码参照

设计、生命周期与行为边界只在 [终端架构](../../../architecture/current/terminal.md) 解释。本页按子系统给出当前入口，不维护全仓文件名、尺寸常量快照或重复生命周期。

| 子系统 | 优先读 | 比较用途 |
| --- | --- | --- |
| 客户端传输与帧解码 | `adlo/rune-app/src/terminal.rs` | WS 二进制协议、帧解码（单元格/光标/选区/Kitty 图片）、文本行回退与重连 |
| 视图、布局与输入 | `adlo/rune-app/src/terminal_ui.rs` | 多标签/分屏、单元格/光标/选区渲染、搜索、Shell 选择、图片帧预览与会话恢复（`rune-terminal-session.json`） |
| 设置与入口 | `adlo/rune-app/src/settings_ui.rs` | 默认终端 profile、布局、WSL 发行版检测与注入 profile 管理 |
| 后端会话与协议 | `adlo/crates/server/src/pty_ws.rs` · `adlo/crates/server/src/terminal_engine.rs` · `adlo/crates/pty/` · `adlo/crates/ghostty-vt/` | Shell、ConPTY/OpenConsole、有界 WS、每会话独占线程的 Terminal/RenderState 与 resize ack |
| 输出合批与背压 | `adlo/crates/pty/src/coalesce.rs` · `adlo/crates/server/src/terminal_engine.rs` | 输出合批、队列背压、resize ack 和输出缓冲的区别，见 ADR 0052/0069 |
| 回归入口 | `cargo test -p adlo-rune --lib` · `cargo test -p adl-server` · `cargo test -p adl-pty` · `adlo-rune --scene terminal --tree <json>` | composing、AltGr、保留组合、窄与隐藏布局、阴影/残影的行为证据 |

## 旧架构到现行入口

旧研究的 xterm.js 池、WebView2 面板调度和 React 桥接是历史实现并已随迁移删除。现行是 Rune 原生客户端帧解码绘制、WebSocket `/pty` 协议与后端 libghostty-vt 引擎；旧 `TerminalPanel` / `XtermTerminal` / `TerminalView.tsx` 名称不能当作仍存在的文件或接口，xterm 的旧设计与代码可在上游/旧版本取得。测试通过的是当前行为，不能用旧截图或原 xterm 文件替代。

代码数量、字段、常量和资源上限从上述路径实际导出取；相应接口与改动要求见 [终端架构](../../../architecture/current/terminal.md#变更时同步)。
