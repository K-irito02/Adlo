# 终端拖拽缩放冻结网格，光标行由模拟器重排

> 2026-12-22 更新：本决策的拖拽冻结策略与 xterm 光标 reflow 已废弃；xterm 路径由 [0057](./0057-terminal-engine-libghostty-vt.md) 删除，连续 resize / 滚动条交互由 [0058](./0058-terminal-continuous-resize-and-smooth-scroll.md) 取代。以下保留历史记录。

## 背景

拖拽终端/右面板宽度时，旧策略按 60ms 限频提交 shell 网格、TUI 冻结 100ms 后提交。长提示符的折行点在拖动中反复变化，提示符持续左右抖动；PTY 的 250ms 上报去抖又会让 emulator 先变宽、shell 仍按旧宽度处理紧接着的按键。

同时 xterm 6 的光标行重排有上游缺口：`#6130` 在缩窄时先截断光标行、再跳过 reflow；`#5295` 打开 `reflowCursorLine` 后只合并/拆分行、不移动光标列。提示符因此会缺尾或光标错位。

## 决定

1. **shell 与 TUI 使用同一冻结策略**：拖拽期间不改 xterm 网格、不通知 PTY；尺寸安静 `TERMINAL_RESIZE_SETTLE_MS`（120ms）后提交一次。中间尺寸由 `TerminalGridCommitter` 合并，只提交最后一帧。
2. **网格提交后立即上报 PTY**：`commitGrid` 在 `resize` + `refresh` 之后同步回调 `onGridApplied`，不再做 250ms 上报去抖。拖拽期网格已冻结，上报去抖只会制造「emulator 已变宽、shell 仍旧宽度」的窗口。
3. **xterm 光标行由模拟器重排**：实时实例打开 `reflowCursorLine`；`features/terminal/xtermCursorReflow.ts` 包装 `Buffer.resize`，在 resize 前记录光标在逻辑行内的单元格偏移，resize 后按新列宽放回同一偏移。安装前校验 `resize/x/y/ybase/_cols/lines.get`，缺失时静默跳过；RIS/rekey 重建 Buffer 后重新安装。
4. **不采用应用层 capture/reprint**（与 PowerShell/PSReadLine 的重绘竞争），也不 `pnpm patch` 改 xterm 的压缩 bundle（难审阅、升级即失效）。

## 备选

- **60ms 限频实时重排**：内容跟手，但折行点逐次变化造成持续抖动；已由 2026-12-12 复测否决。
- **应用层整行 capture/reprint**：收到 resize 后擦除并重写光标行；活 shell 里会与 PSReadLine 的重绘打架，已回退。
- **保留 250ms PTY 上报去抖**：减少 SIGWINCH，但留下 emulator/shell 宽度不一致的输入窗口。
- **不做光标行 reflow**：退回提示符缺尾字符的已知问题。

## 后果

- 拖拽中终端内容不跟随宽度，松手/停顿后一次落位；这是消除抖动的代价。
- 提示符内容完整、光标回到逻辑行的同一偏移；TUI 的 WebGL resize 黑帧仍由冻结 + 下一帧恢复规避。
- PSReadLine 的提示符锚点缓存仍有上游缺陷：放宽已折行的提示符后，输入可能写到旧列（PowerShell/PSReadLine `#3637`，Windows Terminal/VS Code 同样复现）。终端侧不注入回车/Ctrl+C、不关闭 reflow；边界与规避见知识库条目。
- 复用窗格经 RIS 重建 Buffer 后必须重装补丁，否则后续 resize 光标不再跟随；`rekey` 的 write 回调负责重装。

## 相关

- 代码：`adlo/frontend/src/app/features/terminal/terminalResizeController.ts`、`terminalXtermPool.ts`、`xtermCursorReflow.ts`
- 架构：[terminal.md](../architecture/features/terminal.md#尺寸策略)
- 已知上游限制：[psreadline-resize-anchor-2026-12-13.md](../knowledge-base/interaction/terminal/psreadline-resize-anchor-2026-12-13.md)
- 上游：xterm.js `#6130` / `#5295`；PowerShell/PSReadLine `#3637`；microsoft/terminal `#15042` / `#18725`
- 前序决策：[0050 终端 PTY 使用随包 OpenConsole](./0050-terminal-pty-uses-bundled-openconsole.md)
