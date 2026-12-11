## 范围

- scope：pty-conpty；phase：r2；rev：2。
- 快照：`C:\Users\31432\AppData\Local\Temp\opencode\review-diffs-r1-rev1`（`manifest-r2-rev2.md`，base `6162f58`，本 scope 30 个文件）。
- 本轮相对 rev1 的实际变化面：对全部 `*-r2-rev2.diff` 与同名 `*-r2-rev1.diff` 做 SHA-256 逐对比，本 scope 只有两份快照不同——`adlo_crates_pty_src_conpty_library.rs`（7374 → 7174 B）与 `adlo_crates_pty_src_rust_pty_impl.rs`（4427 → 4483 B）；Cargo.toml/lock、tauri.conf.json、vendored `rust-pty`、两份 VENDORED.md、两个二进制资产、`conpty_passthrough.rs` 的 rev2 快照与 rev1 逐字节相同。因此复审集中在上述两个文件的最终源码，其余沿用 rev1 已复核结论。
- 实读：`adlo/crates/pty/src/conpty_library.rs`、`adlo/crates/pty/src/rust_pty_impl.rs`、`adlo/crates/pty/tests/conpty_passthrough.rs`、`adlo/crates/pty/src/session_manager.rs`（reader task / `list()`）、`adlo/crates/rust-pty/src/windows/conpty.rs`、`adlo/frontend/src/shared/ipc/pty-ws.ts`、`docs/adr/0050-terminal-pty-uses-bundled-openconsole.md`、`adlo/src-tauri/resources/conpty/VENDORED.md`、`docs/architecture/features/terminal.md`、`docs/knowledge-base/interaction/terminal/conpty-openconsole-passthrough-2026-12-11.md`。
- 只读复核：未跑测试 / cargo / `check:*`，未跑 `git diff/log/show`，未改源码或配置。未启动 dev server / 浏览器 / headless Chrome，未占用任何端口，无残留进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（low，尺寸读数注释/用例标题指向错误的读取方）— 已关闭。**
  - 字段注释改为「最近一次请求的网格尺寸。`size()` 是后端诊断读数：尺寸调整只排队到 reader task 执行，这里先记录请求值……前端 `pty.list()` 报的是 WS 客户端缓存，不经这里。」（`rust_pty_impl.rs:144-148`）。逐句核对成立：`resize()` 把 `PtyCommand::Resize` 发到无界通道（`:203-211`），只有 `session_manager.rs:170-221` 的 reader task 在 select 循环里对 master 执行 `m.resize(...)`（`:204-215`），「只排队到 reader task 执行」与实现一致；前端 `pty.list()` 返回 `knownSessions` 缓存（`pty-ws.ts:419-421`），resize 时由 `pty-ws.ts:403-407` 同步缓存，确实「不经这里」；后端 `AsyncSessionManager::list()`（`session_manager.rs:311-325`，唯一读 `session.size()` 之处）全仓无产品内调用方（`pty_list` / `.list().await` / `list_sessions` 均无命中），「后端诊断读数」的定性成立。
  - 用例改为 `resize_updates_reported_size`，文档「回归：后端 `size()` 读数必须跟随 resize」与断言一致（`:232-252`）；删除性推演：删掉 `resize` 里的两行原子写入即回到「只在出生时记录」，第二次 `assert_eq!(session.size(), (100, 30))` 变红；标题承诺的行为有会失败的断言（简报 §5.9）。
- **F2（low，无生产者的 `<exe>/conpty/conpty.dll` 候选）— 已关闭。**
  - `conpty_candidates` 现在只返回 `[打包资源, 源码树]`（`conpty_library.rs:28-38`），文档编号同步为 1/2 且不再出现便携落点；`ensure_conpty_library` 的 `current_exe()` 失败分支仍只回退源码树（`:66-70`），与候选定义一致。
  - 断言同步：`candidates_put_the_bundled_resource_first`（`:98-109`）仍锁 `list[0]` 为 `<exe>/resources/conpty/<arch>/conpty.dll`，`list[1]` 为仓库源码树候选；重新插入旧的 `<exe>/conpty` 候选最自然的位置是 index 1，`list[1].ends_with(src-tauri/resources/conpty/...)` 会变红。
  - 需求与文档口径同步：ADR-0050 决定 2 现为「按『打包资源 → 源码树兜底』找 DLL」（`0050:19`）；`resources/conpty/VENDORED.md:26-28` 只登记 `<exe_dir>/resources/conpty/x64/`；`docs/architecture/features/terminal.md:45-47` 只写打包路径。ADR 与代码一致，无 §5.2.1 的决策漂移。
  - 源码锁未受影响：`conpty_passthrough.rs` 不引用该候选，4 个用例仍成立。

## 新增发现

- 无。

## 记录不修

- `docs/knowledge-base/interaction/terminal/conpty-openconsole-passthrough-2026-12-11.md:39-41` 仍写旧三候选顺序（`<exe_dir>/resources/conpty/<arch>/` → `<exe_dir>/conpty/` → 源码树兜底），是 F2 删除项的残留事实漂移；属 `docs/**`，不在 R1/R2 审查范围，留给 P5 统一同步（F2 本轮只要求代码 + ADR，已满足）。
- `candidates_put_the_bundled_resource_first` 未断言候选总数（如 `assert_eq!(list.len(), 2)`）：在列表末尾追加新候选不会变红。但旧便携候选若回归最可能落在 index 1，现有 `list[1].ends_with(...)` 已能拦住本次删项回归，属可选加固，不按问题计。
- `conpty_library.rs:72-76` 的 no-candidate 日志仍把「DLL 缺失」与「DLL 在但同目录缺 `OpenConsole.exe`」都写成 “no bundled conpty.dll found”；仅排障措辞，本轮编辑未收紧，rev1 已记录，仍成立。
- rev1 其余记录项本轮未触碰、仍成立：`Lateral consoles` 措辞、`set_conpty_library` check-then-act 并发（生产路径不可达）、`expect_err` 用例的全局 `Once` 耦合、模块文档「三个调用点」、`静默回退` 的非报错语义、源码锁 `contains` 文本敏感、vendored 上游绝对化措辞。其中「三个调用点」经复核与 vendored `conpty.rs` 一致（`ConPty::new` 取全局 API，`close` / `resize` 各一次 `match self.api`）。

## 结论

- 需修复项：0
- critical/high/medium/low：0/0/0/0
