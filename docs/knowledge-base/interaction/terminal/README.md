# Interaction / terminal

终端面板（xterm v6、历史与实时一致性、Shell 菜单）的修复经验。

## 文件

| 文件 | 说明 |
|------|------|
| [terminal-multipane-layout-2026-10-08.md](./terminal-multipane-layout-2026-10-08.md) | 多窗口终端：窗格模型、布局引擎、自定义布局卡片（React 内联几何、池释放、按标签持久化） |
| [terminal-history-live-parity-2026-09-15.md](./terminal-history-live-parity-2026-09-15.md) | ⚠️ 已废弃：只读历史与实时终端一致性（历史记录） |
| [terminal-canvas-overlay-cover-2026-12-01.md](./terminal-canvas-overlay-cover-2026-12-01.md) | 整屏空白根因：WebGL 叠加渲染层被「统一画布底色」盖住；缓冲区取证法与 CSS 守卫两个坑 |
| [terminal-shell-menu-hover-lessons-2026-09-13.md](./terminal-shell-menu-hover-lessons-2026-09-13.md) | 终端复合按钮悬停菜单（子菜单卸载、去抖污染） |
| [terminal-xterm-tui-hardening-2026-12-01.md](./terminal-xterm-tui-hardening-2026-12-01.md) | xterm.js TUI 显示异常候选加固：WebGL 回退、reattach/resize refresh、rAF 写入合并与 `[adl-terminal]` 观测（未证实根因） |
| [terminal-xterm-v6-scrollbar-copypaste-lessons-2026-09-13.md](./terminal-xterm-v6-scrollbar-copypaste-lessons-2026-09-13.md) | 终端 xterm v6 自绘滚动条与原生复制粘贴经验 |
