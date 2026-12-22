## 范围

- scope：rust-ghostty-vt
- phase：r1
- rev：3
- 审查文件（13）：`adlo/crates/ghostty-vt/Cargo.toml`、`build.rs`、`src/{bindings,error,input,lib,render,search,sys,terminal}.rs`、`tests/{engine_contract,vendor_lock}.rs`、`tests/fixtures/opencode_tui_stream.bin`（旧 `.hex` 已删除）
- 需求真源已对照：`docs/root-cause-to-close/2026-12/progress-2026-12-22-184758.md`（P4 rev3 摘要）、ADR 0057/0058/0059、随包 1.1.0 头文件（`adlo/src-tauri/resources/libghostty-vt/x64/include/ghostty/vt/**`，核对 `render.h` Kitty placement 字段、`style.h` 标志位、`encoder.h` WIN32_INPUT、`search.h` 契约）；跨 scope 只读核对 `adlo/crates/server/src/{terminal_engine,pty_ws}.rs` 的消费接线。
- 只读审查与删除性推演；未运行测试套件、未启动 dev server/浏览器，无端口占用。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- F1（low，真实录制 fixture 与 Kitty placement 断言不足）：**已关闭**。
  - fixture：`tests/fixtures/opencode_tui_stream.hex` 已删除，替换为 17,729 字节的 `opencode_tui_stream.bin`（`engine_contract.rs:226` `include_bytes!`）。内容确为真实 OpenCode TUI 流：含 DA/光标/颜色查询、`ESC]0;OpenCode BEL` 标题、`ESC[?1049h` 备用屏、24-bit SGR、OpenCode 版本 banner/更新提示/逐帧 `?2026h` 重绘与本机路径，不是旧版手写 6 行拼接。`parses_recorded_opencode_tui_stream` 断言标题 effect、alt-screen 模式与渲染文本 `OpenCode` / `New session`；删掉 fixture 或 terminal 的 OSC 标题/备用屏/文本渲染会变红。
  - Kitty：`engine_contract.rs:296-297` 已用精确值 `kitty_kind == 2`、`kitty_placement_id == 0` 取代恒真 `<= 2`，删除第 300 行重复 `image_id == 7` 断言。新增 `exposes_virtual_and_relative_kitty_placements`（`engine_contract.rs:318-363`）：虚拟 placement（`a=p,U=1` + Unicode placeholder 单元格）断言 `kitty_kind == 0`、`image_id == 7`、`viewport_col/row == (0,0)`、`grid_cols/rows == (2,1)`、`kitty_placement_id == 0`、`z == -1`、`source 2×1`、`pixel > 0`；相对 placement（`P=7,Q=1,H=3,V=2`）断言 `kitty_kind == 1`、`viewport_col/row == (3,2)`、`grid 1×1`、`source 2×1`、`pixel > 0`。断言与 `render.h:276-373`（虚拟 kind=0 恒一行高且 z=-1，相对 kind=1，固定 kind=2）逐项一致；删除 `render.rs` 对应字段读取/映射会使 `find` 落空或断言失败。
- F2（low，残留测试专用 pub 与死代码）：**已关闭**。逐项核对：① `error.rs` 已删 `Error::Png`，仅剩 `Result(i32)` / `InvalidArgument(&'static str)`，全 crate 无残留引用；② `search.rs` 已删 `Search::tick` 与 `SearchStatus`，`lib.rs:23` 不再导出，仅余 `MatchCell/MatchRange/Search` 且均为 server 消费（`terminal_engine.rs:616-653、830-835`）；③ `render.rs` 已删 `Cell::bold/italic/underline_style`，`Cell` 仅保留字段；`RenderState::dirty` 改为私有 `fn dirty`（`render.rs:158`），外部仅用 `update/frame/dirty_frame/clean`（`terminal_engine.rs:793-814`）；④ `Terminal::rows` 改 `pub(crate)`（`terminal.rs:223`），仅 `search.rs:178` 内部调用；⑤ `lib.rs:25` 已补 `Scrollbar` 再导出（`engine_contract.rs:82` 可显式命名，server 正常读取字段）；⑥ `KeyEncoder::set_win32_input` 保留导出合理：`terminal_engine.rs:501-506` 在 `sync_from_terminal` 后按客户端 `win32` 元数据调用 `set_win32_input(true)`，普通 VT 输入保持默认 false（与 `encoder.h:129-149` “由调用方决定” 的契约一致），`Win32Key` 已由 `pty_ws.rs:459-467` 与 `terminal_engine.rs:499` 消费；⑦ 其余 `pub` 方法/类型均已由 server 或受支持入口消费（`scrollbar`、`mouse_tracking`、`mode_enabled`、Kitty 动画/代际、搜索导航、鼠标/焦点/粘贴编码等），无仅测试包装残留。
- F3（low，utf8 生命周期用例依赖堆复用）：**已关闭**。`engine_contract.rs:185-201` 改为 `let mut source = String::from("é"); event.set_utf8(&source); source.clear(); source.push_str("zz");` 后断言编码仍为 `"é"`：源串 capacity=2 且改写不重新分配，旧借用实现会稳定读到改写后的 `"zz"` 变红，新自持 `Box<[u8]>` 实现保持绿色；注释已改为「原地改写源字符串（不重新分配）」的确定性描述；`set_utf8("")` 清空路径与 `input.rs:84-97` 的空串 NULL/0 处理一致。

## 新增发现

- 无。rev3 改动未引入回归或契约错误；`check:comment-claims` 列出的绝对断言均来自随包 vendored 头文件，本 scope 新增/修改注释（fixture 录制说明、Unicode placeholder 编码说明、utf8 原地改写说明）与实现/测试逐句相符；未发现本轮新增失效标题或空转断言。

## 记录不修

- `terminal.rs:213` `get_bool` 上的 `#[allow(dead_code)]` 属预存陈旧抑制：该函数已被 `mouse_tracking`（`terminal.rs:227`，经 `terminal_engine.rs:780` 消费）调用，属性无实际作用；纯风格整洁，可选删除。
- 预存 `sys.rs:90-93、103-106、175-178` 重复/夹在表达式中间的 `// SAFETY:` 注释（rev1/rev2 已记录），可编译但排版异常，可选清理。
- 预存 `build.rs:32-36` 断言消息写 x86_64-pc-windows-msvc 而只校验 `(windows, msvc)`；`build.rs:44-51` 复制 DLL 仍与 `copy_beside_profile_exe` 重复（rev1/rev2 已记录，无行为副作用）。
- 文档/ADR/GLOSSARY 同步（P5 处理）：`docs/**`、`GLOSSARY.md`、`CONTEXT.md` 不在 P4 代码审查范围，未核对其与最终实现的事实一致性。

## 结论

- 需修复项：0
- critical/high/medium/low：critical 0 / high 0 / medium 0 / low 0
