# Vendored: rust-pty 0.6.0（本地补丁：外挂 conpty.dll 加载入口）

上游：<https://github.com/praxiomlabs/rust-expect>（crate: <https://crates.io/crates/rust-pty>，`crates/rust-pty`）
版本：`0.6.0`（发布包；`.cargo_vcs_info.json` 记录上游提交 `dab5a262d46215dc1f149e3e291be657bfb12cdf`）
许可证：**MIT OR Apache-2.0**（上游 crate 元数据；发布包未附 LICENSE 文件，声明公司版权行见 `THIRD_PARTY_NOTICES` 中手工条目）。

## 为什么 fork

Windows 上 `CreatePseudoConsole` 的 in-box conhost 会把子进程的 VT 输出重新排成自己的
差分帧（逐行 `ESC[K`、SGR 重排、整屏重绘），OpenCode TUI 这类自绘全屏程序在这种重绘下
会留下残影（Windows Terminal 里没有：WT 自带的 OpenConsole 走原始透传）。

上游 rust-pty 直接调用 `windows_sys::…CreatePseudoConsole`（kernel32），没有注入外挂实现的
入口。Microsoft 随 `Microsoft.Windows.Console.ConPTY` NuGet 包分发 `conpty.dll` +
`OpenConsole.exe`（MIT，来源 <https://github.com/microsoft/terminal>）；用该 DLL 的
`CreatePseudoConsole` 时子进程输出逐字节透传（实测：同一段探针输出 212 B 重绘帧 →
90 B 原样，`ESC[K` 计数 40+ → 0），且 `dwFlags=0` 即为 passthrough（这一版里历史
`0x8` 已改名 `PSEUDOCONSOLE_GLYPH_WIDTH_GRAPHEMES`，0/8/16/24/32 输出完全一致）。

## 补丁（与上游的差异）

### 补丁 1 — `src/windows/conpty.rs`：可安装的外挂实现

新增 `ConptyApi`（三个函数指针）、进程级 `OnceLock<ConptyApi>` 与
`pub fn set_conpty_library(path: &Path)`：

- `LoadLibraryW` 用**完整路径**加载（不走 DLL 搜索路径，避免 cwd/PATH 劫持）；
- 从 DLL 取 `CreatePseudoConsole` / `ClosePseudoConsole` / `ResizePseudoConsole`；
- `ConPty::new` 在创建时解析一次实现并存入 `api: Option<&'static ConptyApi>` 字段，
  `close` / `resize` 只用该字段：创建、释放、调整必须与创建句柄的实现同源（外挂
  `HPCON` 不能交给 kernel32 释放，反之亦然）。这样「安装晚于某个 HPCON 创建」也不会
  让该句柄跨实现释放/调整；
- 加载失败时**不安装**并返回 `ConptyLibraryError`，宿主据此回退 in-box；
- 进程内只生效一次：已安装时 `set_conpty_library` 直接返回 `Ok(())`，不再加载第二个模块。

`dwFlags` 保持 0，并在 `new()` 处注释原因（见上：passthrough 已是默认，位语义改过）。

### 补丁 2 — `src/windows.rs` / `src/lib.rs`：导出加载入口

`pub use conpty::{…, ConptyLibraryError, set_conpty_library}`，Windows 下从 crate 根重导出
`rust_pty::{ConptyLibraryError, set_conpty_library}`。

### 补丁 3 — `Cargo.toml`：删除 `[dev-dependencies]`

上游 `dev-dependencies.proptest` 只服务上游测试。本目录是 `[patch.crates-io]` 的
**非 workspace 成员**路径依赖（`cargo metadata` 的 `workspace_members` 不含它，
`cargo fmt -p rust-pty` 会报 `not a member of the workspace`），因此它不参与
`--all-targets` / workspace 测试，dev-deps 本来也不会进入 `Cargo.lock`。删除它是为了
与 crates.io 发布包的可用依赖面一致，并避免将来把该目录列入成员时把 `proptest`
带进依赖解析（当前 `Cargo.lock` 无 `proptest`）。上游
`autotests = false` 已关闭自动测试发现，删除 dev-deps 不影响 lib 编译。

### 补丁 4 — `src/windows/async_adapter.rs`：resize 前排空已取消读取结果

`WindowsPtyMaster` 新增 `take_ready_read` / `read_in_progress` / `read_available_now`：
`tokio::select!` 取消在途 `read` future 时，阻塞 `ReadFile` 的结果会留在 `pending_read`（或管道中）；
`adl-pty` reader 在应用 resize 前可排空这些旧几何输出，并在无在途读时用 `read_available_now` 同步读空
管道已缓冲字节，再切 PTY 尺寸并确认。不在在途 `ReadFile` 期间调用 `PeekNamedPipe`：同步管道上两种调用
会串行互锁。

## 接线（下游）

- 路由：`adlo/Cargo.toml` 的 `[patch.crates-io] rust-pty = { path = "crates/rust-pty" }`。
- 安装点：`adlo/crates/pty/src/conpty_library.rs` 的 `ensure_conpty_library()`
  （首次建会话前执行，路径候选与回退策略见该文件文档）。
- 资源：`adlo/resources/conpty/x64/{conpty.dll,OpenConsole.exe}`，
  由 `scripts/package-rune.mjs` 与独立 NSIS 安装器随包分发到 `<exe_dir>/resources/conpty/x64/`（见该目录的 `VENDORED.md`）。
- 源码锁：`adlo/crates/pty/tests/conpty_passthrough.rs` 对上述接线与补丁 4 的 resize
  排空 helper / reader 调用做文本断言，重新 vendor 或删掉 `[patch.crates-io]` 会让门禁变红。

## 同步上游的做法

1. 从 crates.io 下载新版 tarball，解包后整体覆盖本目录（保留 `VENDORED.md`）；
2. 重新应用补丁 1–4（`grep -n "set_conpty_library" src/windows/conpty.rs`、
   `grep -n "ConptyLibraryError" src/windows.rs src/lib.rs`、确认 `Cargo.toml` 无 `[dev-dependencies]`、
   `grep -n "fn take_ready_read\|fn read_in_progress\|fn read_available_now" src/windows/async_adapter.rs`）；
3. 跑 `cargo test -p adl-pty`（含 `conpty_passthrough` 源码锁与 `conpty_library` 用例）；
4. 升级前先看上游是否已支持自定义 conpty 库——已支持则删除补丁 1–2 并在本文件记录。
