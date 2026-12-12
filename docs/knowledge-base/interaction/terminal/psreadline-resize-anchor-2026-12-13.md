# PowerShell / PSReadLine 缩放后提示符锚点错位（上游缺陷）

> 2026-12-13。终端「窄窗格放宽后输入跑到异常位置」的最终归因：不是 xterm 重排，
> 而是 PSReadLine 缓存的提示符末尾列无法随窗口宽度恢复。终端侧无法修复。

## 现象

1. 窄终端里提示符折行（例：74 列提示符在约 62 列宽下显示为两行）。
2. 把窗口放宽到提示符可单行显示。
3. 输入命令（例 `clear`）：字符出现在**旧折行点**的列上（例第 12 列），
   覆盖提示符或落在错误行，光标位置随之错乱。

## 根因（PSReadLine）

- PSReadLine 进入 `ReadLine` 时，把提示符末尾所在列记为 `_initialX`：窄窗口折行后
  它是 `提示符列数 % 旧宽度`（74 % 62 = 12）。
- 窗口宽度变化时，`RecomputeInitialCoords` 只执行 `_initialX %= _console.BufferWidth`
  （`PSReadLine/Render.cs`，宽度变化分支）。12 % 118 仍是 12，**无法恢复真实的 74**；
  后续渲染把输入写到第 12 列。
- 这是应用侧（PSReadLine）的锚点缓存问题；终端的 reflow、ConPTY 的 DSR/CPR 光标
  同步都只能改光标坐标，不能改 `_initialX`。

## 上游证据

- PowerShell/PSReadLine `#3637`（Open）：The current cursor is off after window resizing。
  - PR `#5191` 覆盖「编辑过程中缩放」，但明确**不覆盖**「提示符已在窄宽度折行后再放宽」
    （此时 PSReadLine 只能观察到已取模的 `CursorLeft`，真实提示符宽度不可恢复）。
- microsoft/terminal `#15042` / `#5761`：Windows Terminal 中同样复现；
  `#15042` 被归为 PowerShell/PSReadLine 问题。
- microsoft/terminal `#18725`（ConPTY 缩放后查询终端光标）：同步的是光标坐标，
  不是提示符锚点列宽。
- 本机实测：Windows PowerShell 的 PSReadLine 2.0.0、pwsh 的 2.4.5 均复现。

## Adlo 现状与边界

- xterm 侧仍应保留光标行 reflow（`reflowCursorLine` + `xtermCursorReflow.ts`）：
  它解决的是提示符内容缺尾字符（xterm `#6130` / `#5295`），与本文的**输入锚点**是
  两个问题。
- 不要在终端的 resize 路径里自动注入回车 / Ctrl+C 来“重锚”：用户可能已有输入，
  注入会执行或丢弃它；只适合作为用户明确接受的兜底策略。
- 不要为了绕开本缺陷而关闭光标行 reflow：会退回「提示符折行残缺」的已知问题。
- 排查 xterm 内部 reflow 行为先读随包源码 `node_modules/@xterm/xterm/src/common/buffer/Buffer.ts` 与 `BufferReflow.ts`（TS 源码，不是压缩 bundle），再对照上游 `#6130` / `#5295`。

## 临时规避

窗口放宽导致提示符折行被合并后，在输入命令前**先按一次回车**（空命令）或 `Ctrl+C`，
让 PowerShell 在新宽度重新打印提示符并重新记录锚点；之后输入正常。

## 相关文件

- `adlo/frontend/src/app/features/terminal/xtermCursorReflow.ts`
- `adlo/frontend/src/app/features/terminal/terminalXtermPool.ts`
- `docs/architecture/features/terminal.md`
