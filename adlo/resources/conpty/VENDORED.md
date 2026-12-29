# Vendored assets: conpty.dll + OpenConsole.exe（x64）

来源：NuGet 包 **`Microsoft.Windows.Console.ConPTY` 1.25.261109001**（Microsoft，MIT，
`licenseUrl` = <https://licenses.nuget.org/MIT>，项目 <https://github.com/microsoft/terminal>）。

取用位置（包内）：

| 本仓文件                   | NuGet 包内路径                                  |
| -------------------------- | ----------------------------------------------- |
| `x64/conpty.dll`           | `runtimes/win-x64/native/conpty.dll`            |
| `x64/OpenConsole.exe`      | `build/native/runtimes/x64/OpenConsole.exe`     |

校验（2026-12-11 实测，Authenticode 两者均 `Valid`）：

| 文件               | 大小      | SHA-256                                                            |
| ------------------ | --------- | ------------------------------------------------------------------ |
| `conpty.dll`       | 119 608 B | `e971856f89748dc3b458125e9afdd79b5e9574a7c937676116d3cbbd3b71f492` |
| `OpenConsole.exe`  | 1 089 336 B | `b17e48b07ef153b420f0a6e178bacd31fb4c3390e21ae746586213fc0719a775` |

## 为什么随包分发

in-box conhost 重排子进程 VT 输出（OpenCode TUI 残影的根因）。应用通过
`adl-pty` 的 `ensure_conpty_library()` 显式加载这里的 `conpty.dll`；`dwFlags=0`
即可得到原始透传（该版本 OpenConsole 默认 passthrough）。

**两个文件必须同目录**：`conpty.dll` 从自身目录启动 `OpenConsole.exe`。
运行时路径为 `<exe_dir>/resources/conpty/x64/`（Rune 打包脚本把 `adlo/resources/` 暂存到安装目录
`resources/`，源码树作为兜底候选；`[patch.crates-io]` 路由见 `adlo/crates/rust-pty/VENDORED.md`）。

## 架构

当前只收 **x64**（发布流水线只构建 `x86_64-pc-windows-msvc`）。在 arm64/x86 上找不到
匹配目录时自动回退 in-box conhost（终端可用，TUI 残影问题会复现）。需要支持时从同一
NuGet 包的 `runtimes/win-arm64` / `win-x86` 与 `build/native/runtimes/{arm64,x86}` 取文件，
新增对应目录，并把 `tauri.conf.json` 的 `bundle.resources` 与
`adl-pty::conpty_candidates` 的架构目录登记补齐。

## 升级步骤

1. 下载新版 `Microsoft.Windows.Console.ConPTY` nupkg，解包；
2. 覆盖两个文件，`Get-FileHash` 更新上表；
3. 跑一次 passthrough 探针（子进程直写 `ESC[?9999h ESC[2J …`，应逐字节原样、无逐行 `ESC[K`）；
   若新版默认不再透传，需在补丁的 `conpty.rs` 里按该版 `conpty.h` 重新确认 flag 语义；
4. 确认 `crates/pty/tests/conpty_passthrough.rs` 仍绿（打包清单与文件存在性）。

许可正文与版权行登记在 `adlo/frontend/src/app/features/about/thirdPartyNotices.ts`
（`ConPTY (OpenConsole)` 条目）。
