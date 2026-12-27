# ConPTY 残影：in-box conhost 重绘 vs OpenConsole 透传（2026-12-11）

> 现象：Adlo 内嵌终端跑 OpenCode TUI 时，右侧/聊天区偶发残留字符；同一 TUI 在
> Windows Terminal 里干净。是「旧几何帧落进新网格」之外的**第二类**残影。

## 结论

Adlo 原来通过 kernel32 的 in-box `CreatePseudoConsole` 建 PTY，宿主是系统自带
conhost。in-box conhost 会把子进程写出的 VT 流**重新排成自己的差分帧**：逐行
`ESC[K` 清行、SGR 参数重排（`ESC[1;31m` → `ESC[31m ESC[1m`）、整屏重绘与标题
OSC 回写。TUI 自己也在做全屏差分重绘，两套重绘叠加，画出来的单元格会被随后
覆盖/丢弃，形成瞬态残影。

Windows Terminal 干净，是因为它自带 OpenConsole 宿主，走**原始字节透传**
（conhost 不再解释/重排 VT 输出）。

修复：把 `CreatePseudoConsole` 路由到 Microsoft 随
`Microsoft.Windows.Console.ConPTY` NuGet 包分发的 `conpty.dll` + `OpenConsole.exe`
（MIT，`https://github.com/microsoft/terminal`），随应用一起分发。

## 实测判据（2026-12-11，子进程直写 `ESC[?9999h ESC[2J …`）

| 宿主 | 输出字节 | payload 逐字节原样 | 逐行 `ESC[K` |
| --- | --- | --- | --- |
| in-box conhost | 212 B | 否（SGR 被重排、插入整屏重绘 + 标题 OSC） | 有 |
| OpenConsole `conpty.dll` | 90 B | 是 | 0 |

关键细节：**`dwFlags = 0` 就是 passthrough**。NuGet 1.25.261109001 的 `conpty.h`
里 `0x8` 已改名 `PSEUDOCONSOLE_GLYPH_WIDTH_GRAPHEMES`（`0x10` WCSWIDTH、`0x18`
CONSOLE、`0x20` AMBIGUOUS_IS_WIDE）；实测 0 / 8 / 16 / 24 / 32 输出完全一致。
老资料里的 `PSEUDOCONSOLE_PASSTHROUGH_MODE = 0x8` 是历史位语义，不要照抄。

## 接线

- vendored `adlo/crates/rust-pty`（`[patch.crates-io]` 路由）新增
  `set_conpty_library(path)`：`LoadLibraryW` 完整路径加载，取
  `Create/Close/ResizePseudoConsole` 三个入口；创建时把实现记在 `ConPty` 上、
  close/resize 只用它（**同源**）——外挂 `HPCON` 不能交给 in-box 释放/调整。
- `adl-pty` 的 `ensure_conpty_library()` 在首次建会话前按
  `<exe_dir>/resources/conpty/<arch>/` → 源码树兜底 找 DLL（`ConPty` 创建时捕获实现，
  close/resize 只用该实现）；DLL 与同目录 `OpenConsole.exe` 必须同时存在
  （`conpty.dll` 从自身目录启动它）。
- 加载失败只记 `warn` 并留在 in-box：终端仍可用，残影问题会复现。

## 坑

- **资源要在 dev 也生效**：Tauri `bundle.resources` 在 dev 构建由 tauri-build
  复制到 `target/<profile>/resources/`，与打包安装后的 `<exe_dir>/resources/`
  同形。直接 `cargo run` 且未复制时靠源码树兜底候选。
- **`conpty.dll` 的 OpenConsole.exe 是相对自身目录找的**，分开放会静默失败。
- **重放真实 TUI 时端口冲突**：dev 实例与用户正在跑的 opencode 共用托管服务端口
  （28894），新 TUI 起不来（`Managed service port … already in use`）；探针 TUI
  要指定独立端口，或先让用户退出自己的 TUI。
- 换宿主的输出前缀会多出 conpty 的握手序列（`ESC[1t`、`ESC[c`、`ESC[?1004h`
  `ESC[?9001h` 等），属正常；xterm 忽略未知序列，不影响画面。

## 相关

- 第一类残影（resize 竞态）见
  [terminal-xterm-tui-hardening-2026-12-01.md](./terminal-xterm-tui-hardening-2026-12-01.md)（xterm 时期）；现行 libghostty-vt 架构下的同类问题与 PTY 确认排空见
  [terminal-resize-ack-drain-2026-12-27.md](./terminal-resize-ack-drain-2026-12-27.md)。
- 资产来源与校验值：`adlo/src-tauri/resources/conpty/VENDORED.md`。
- 补丁与升级步骤：`adlo/crates/rust-pty/VENDORED.md`。
- 源码锁（防重新 vendor 丢补丁）：`adlo/crates/pty/tests/conpty_passthrough.rs`。
