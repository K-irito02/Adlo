# 终端 PTY 使用随包 OpenConsole（conpty.dll）透传原始 VT

## 背景

Windows 的 PTY 由 `CreatePseudoConsole` 创建，宿主是 conhost。kernel32 的 in-box conhost 会把子进程写出的 VT 流**重新排成自己的差分帧**（逐行 `ESC[K`、SGR 参数重排、整屏重绘与标题 OSC 回写）。Adlo 内嵌终端运行 OpenCode TUI 时，TUI 自身也在做全屏差分重绘，两套重绘叠加会在右缘/聊天区留下瞬态残影；同一 TUI 在 Windows Terminal 中干净，因为 WT 自带 OpenConsole 宿主、走原始字节透传。

2026-12-11 探针实测（子进程直写 `ESC[?9999h ESC[2J PROBE-AS-IS…`）：

| 宿主 | 输出 | payload 逐字节原样 | 逐行 `ESC[K` |
| --- | --- | --- | --- |
| in-box conhost | 212 B | 否（SGR 重排 + 整屏重绘） | 有 |
| 外挂 OpenConsole（NuGet 1.25.261109001） | 90 B | 是 | 0 |

同一版本 `conpty.h` 里 `0x8` 已是 `PSEUDOCONSOLE_GLYPH_WIDTH_GRAPHEMES`（`0x10` WCSWIDTH、`0x18` CONSOLE、`0x20` AMBIGUOUS_IS_WIDE）；0/8/16/24/32 输出完全一致 ⇒ **`dwFlags = 0` 即为 passthrough**，不需要传旧资料里的 `PSEUDOCONSOLE_PASSTHROUGH_MODE`。

## 决定

1. **随包分发 Microsoft 的 `conpty.dll` + `OpenConsole.exe`**（NuGet `Microsoft.Windows.Console.ConPTY`，MIT，版本、哈希与升级步骤见 `adlo/src-tauri/resources/conpty/VENDORED.md`），经 `bundle.resources` 落在 `<exe_dir>/resources/conpty/<arch>/`。当前只收 x64（发布流水线只构建 `x86_64-pc-windows-msvc`）；其它架构找不到资源时回退 in-box。
2. **由 `adl-pty` 在首次建会话前显式安装**：`ensure_conpty_library()` 按「打包资源 → 源码树兜底」找 DLL，要求同目录存在 `OpenConsole.exe`（`conpty.dll` 从自身目录启动宿主），成功记 `info`。加载失败只记 `warn` 并继续 in-box，终端不因此不可用。
3. **rust-pty 以 vendored 副本打补丁**：新增 `set_conpty_library(path)`，用完整路径 `LoadLibraryW` 并解析 `Create/Close/ResizePseudoConsole` 三个入口；创建、释放、调整必须同源（外挂 `HPCON` 不能交给 kernel32 释放），进程内只解析一次。路由用 `[patch.crates-io] rust-pty = { path = "crates/rust-pty" }`，补丁与升级步骤见 `adlo/crates/rust-pty/VENDORED.md`。
4. **不引入 flag**：`dwFlags` 固定 0；该版本默认即透传，位语义已随 conhost 版本变化，写死历史位会制造版本相关风险。
5. **源码锁**：`adlo/crates/pty/tests/conpty_passthrough.rs` 断言 vendored 补丁、安装调用点、`[patch]` 路由、打包清单与两个资产存在；重新 vendor 或删掉路由会让门禁变红。

## 后果

- TUI 残影的第二类根因（in-box conhost 重绘）消失；回退 in-box 时终端仍可用，但残影问题会复现（有 `warn` 日志可判）。
- 安装包与仓库各多约 1.2 MB 资产；升级 OpenConsole 需要同时更新两个文件、哈希与 `thirdPartyNotices` 条目（`notices:generate` 不覆盖二进制资产，属手工条目）。
- `rust-pty` 脱离 crates.io 直连：升级上游需按 `VENDORED.md` 重新应用补丁；vendored 边界（comment-claims / hygiene / unsafe-safety 的豁免、`PATCH_ALLOWED` 登记）随之维护。
- arm64 / x86 构建暂不随包资源，行为回退 in-box（按 `VENDORED.md` 的补齐步骤扩展）。

## 相关

- 资产与升级：`adlo/src-tauri/resources/conpty/VENDORED.md`
- 补丁与同步上游：`adlo/crates/rust-pty/VENDORED.md`
- 接线：`adlo/crates/pty/src/conpty_library.rs`、`adlo/crates/pty/src/rust_pty_impl.rs`
- 源码锁：`adlo/crates/pty/tests/conpty_passthrough.rs`
- 取证笔记：[conpty-openconsole-passthrough-2026-12-11.md](../../knowledge-base/interaction/terminal/conpty-openconsole-passthrough-2026-12-11.md)
