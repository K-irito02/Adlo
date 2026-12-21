# 终端引擎迁移到 Rust 原生 `libghostty-vt`，前端自建渲染器

Adlo 终端长期由 xterm.js 在 WebView 主线程内同时承担 VT 解析、终端状态与渲染；TUI（尤其 OpenCode）重负载时，主线程解析/绘制与其他界面交互争抢，且 xterm 在部分现代协议与输入法布局上存在边界。决定将终端技术选型整体迁移到 **Rust 原生 `libghostty-vt`**：终端引擎运行在 `adl-server` 后端，负责 VT 解析、屏幕/回滚缓冲、终端状态、选区/搜索、输入编码等；WebView 只负责自建终端视图的绘制、输入采集与 IME 覆盖层。目标是一次性切换，功能对等后删除 xterm.js 路径，不保留运行时双路径。

## 决定

1. **引擎归属与边界**：`libghostty-vt` 集成在 Rust `adl-server`，与现有 PTY / OpenConsole 透传 / 输出合批 / WS 背压同进程；后端按会话持有终端引擎状态并向 WebView 输出可渲染状态，前端自建渲染器消费。现有 PTY 宿主与输出背压架构保留。
2. **库获取与链接**：固定官方 Windows 预编译 `libghostty-vt` 1.1.0 DLL/import lib，附 SHA-256 校验值、`VENDORED.md` 与源码锁测试，随 `adl-server` 分发；常规构建不引入 Zig 0.17 工具链。许可为 MIT。
3. **渲染器基线**：WebView 内自建 **WebGL2 主渲染 + Canvas2D 降级**，支持等宽/宽字符/emoji/Nerd 图标回退与**字体连字**；保持现有终端视觉、设计系统变量与交互基线。
4. **首版范围**：现有终端功能对等（多标签/多窗格、Shell 选择、PTY 生命周期、resize/TUI 正确性、字体/主题/字号、选区/复制粘贴、WebLinks、滚动条、OSC 9;9 目录恢复、IME），并加入：
   - Kitty Graphics Protocol：静态图、动画、虚拟/相对 placement、PNG 解码（宿主注入解码器）；不做 Sixel / iTerm2 图片；
   - 终端内搜索：`Ctrl+Shift+F` 活动窗格顶部查找栏，`Enter`/`Shift+Enter` 导航，`Esc` 关闭，查找栏聚焦时按键不发给 PTY；
   - 无障碍：语义文本层默认开启、可关（仅可见视口、节流更新、隐藏窗格不更新），附带焦点/角色/实时区域语义。
5. **双端与切换**：浏览器模式终端要求 `adl-server` 可达（与其它真实 app 域一致），离线 `dev:browser` 无后端时明确不可用；迁移期不保留 xterm 运行时回退，功能对等后一次性删除 xterm 依赖与路径。
6. **问题验收**：OpenCode TUI 工作时整体延迟/变更面板无响应与 IME 把 TUI 撑出右侧空隙两问题，先经 P0 取证定根因，再作为新终端架构的验收阻断项修复。

## 考虑过的替代方案

- **继续使用 xterm.js，只修问题**：最低短期成本，但主线程解析模型与现代协议/IME 边界仍在，无法完成技术选型迁移。
- **前端 WASM Worker 承载 `libghostty-vt`**：可跨端共用且不引入原生 DLL，但仍有 Worker/主线程状态同步与前端渲染器重建，且不符合本次“Rust 原生后端”选择。
- **使用社区 Rust 绑定 crate**：减少 FFI 样板，但引入额外维护与 Windows/MSVC 链接适配风险；官方预编译 DLL 与仓库既有 OpenConsole 随包模式更一致。
- **源码静态链接（Zig 0.17）**：构建更自包含，但给常规构建引入新工具链与编译成本。
- **纯 Canvas2D 或 DOM 文本网格渲染**：实现更简单或文本选择更自然，但高输出/TUI 性能不满足目标。

## 后果

- 需要新维护完整的终端渲染器、字形图集与连字 shaping（借助浏览器/Canvas2D 光栅化缓存）、IME 覆盖层、选区/滚动/链接与无障碍语义层；范围显著大于替换一个解析库。
- 新增 `libghostty-vt` 二进制资产、校验/升级流程、第三方许可条目与 FFI 边界测试。
- 删除 xterm.js 路径后，`dev:browser` 离线 mock 不再具备终端仿真能力；真实双端验证统一走带 `adl-server` 的模式。
- 现有 ADR 0050/0051/0052 中 PTY、输出合批、背压、OpenConsole 相关决定继续有效；xterm 特有的尺寸/光标 reflow/渲染器切换实现将被新引擎与渲染器取代。

## 相关

- 前序：[0050 终端 PTY 使用随包 OpenConsole](./0050-terminal-pty-uses-bundled-openconsole.md)、[0051 终端拖拽缩放冻结网格](./0051-terminal-resize-freeze-and-cursor-reflow.md)、[0052 终端输出合批与有界背压](./0052-terminal-output-coalescing-and-backpressure.md)
- 官方文档：<https://lib.ghostty.org/vt/>
- 接入参考：JetBrains 2026.3（libghostty 接管解析/状态，IDE 负责渲染与集成）、KDE Kwi（libghostty-vt + KPty + Qt Scene Graph）、Ghostling（官方 C demo）
