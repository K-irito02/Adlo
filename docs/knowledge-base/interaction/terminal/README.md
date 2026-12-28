# Interaction / terminal

终端面板的修复经验（现行 libghostty-vt 架构见 [终端架构](../../../architecture/current/terminal.md)；下列 xterm 记录为迁移前历史经验）。

## 文件

| 文件 | 说明 |
|------|------|
| [terminal-multipane-layout-2026-10-08.md](./terminal-multipane-layout-2026-10-08.md) | 多窗口终端：窗格模型、布局引擎、自定义布局卡片（React 内联几何、池释放、按标签持久化） |
| [terminal-history-live-parity-2026-09-15.md](./terminal-history-live-parity-2026-09-15.md) | ⚠️ 已废弃：只读历史与实时终端一致性（历史记录） |
| [terminal-canvas-overlay-cover-2026-12-01.md](./terminal-canvas-overlay-cover-2026-12-01.md) | 整屏空白根因：WebGL 叠加渲染层被「统一画布底色」盖住；缓冲区取证法与 CSS 守卫两个坑 |
| [terminal-shell-menu-hover-lessons-2026-09-13.md](./terminal-shell-menu-hover-lessons-2026-09-13.md) | 终端复合按钮悬停菜单（子菜单卸载、去抖污染） |
| [terminal-xterm-tui-hardening-2026-12-01.md](./terminal-xterm-tui-hardening-2026-12-01.md) | xterm.js TUI 显示异常：根因是 resize 前未落地 rAF 合批输出（旧几何帧写进新网格 → 重影/错行，只有重启 TUI 恢复）；含证伪记录与观测键 |
| [terminal-xterm-v6-scrollbar-copypaste-lessons-2026-09-13.md](./terminal-xterm-v6-scrollbar-copypaste-lessons-2026-09-13.md) | 终端 xterm v6 自绘滚动条与原生复制粘贴经验 |
| [conpty-openconsole-passthrough-2026-12-11.md](./conpty-openconsole-passthrough-2026-12-11.md) | 第二类 TUI 残影：in-box conhost 重绘 vs OpenConsole 原始透传；随包 conpty.dll 接线、`dwFlags=0` 已是 passthrough、资源/dev 落点与端口坑 |
| [psreadline-resize-anchor-2026-12-13.md](./psreadline-resize-anchor-2026-12-13.md) | 窄窗格放宽后输入覆盖提示符：PSReadLine `_initialX` 取模无法恢复真实提示符宽度（上游 #3637/#5191）；终端侧边界与临时规避 |
| [terminal-output-backpressure-2026-12-13.md](./terminal-output-backpressure-2026-12-13.md) | 输出合批与有界背压：逐行成帧实测 7358 帧/秒；`isConnected` 不等于可见（右面板 hidden）；计数生命周期与「私有方法用例锁不住接线」 |
| [terminal-resize-ack-drain-2026-12-27.md](./terminal-resize-ack-drain-2026-12-27.md) | libghostty-vt 下 TUI resize 残留：引擎等 `ResizeApplied` 再切网格，reader 持锁排空合批/已完成读取/管道字节后再 resize（50 ms 预算 + 出口复检 `Ready`），含 64 次上限与 `Ready` 竞态教训 |
| [terminal-ime-wsl-clipboard-lessons-2026-12-26.md](./terminal-ime-wsl-clipboard-lessons-2026-12-26.md) | IME 预编辑只移纯文本单元格与叠加层几何感知映射、WSL 内联脚本被 Windows 侧展开改受管脚本/`WSLENV`、OSC 52 仅文本 fail-closed 焦点门控、中心选择器独立持久化；2026-12-28 补充 WSL 原生 OpenCode 优先与彩色 emoji 批次 |
