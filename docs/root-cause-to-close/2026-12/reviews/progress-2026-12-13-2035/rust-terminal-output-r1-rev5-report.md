## 范围

- scope：rust-terminal-output ｜ phase：r1 ｜ rev：5
- 审查文件（manifest-r1-rev5 归属本 scope 的 5 个）：`adlo/crates/pty/src/coalesce.rs`、`adlo/crates/pty/src/lib.rs`、`adlo/crates/pty/src/session_manager.rs`、`adlo/crates/server/src/pty_ws.rs`、`adlo/crates/server/tests/pty_ws.rs`
- 本轮实际变化（rev4/rev5 快照逐字节比对）：
  - `adlo/crates/server/tests/pty_ws.rs`：仅 doc 注释 `:129-136` 改写（4197 → 4449 B）。原「尾行 sentinel 必须在 `terminated` 之前到达」改为带前提的表述，并新增「已知边界」两句。
  - `coalesce.rs`（rev4/rev5 diff SHA-256 均为 `1AFFEFB8…F1D9C`）、`lib.rs`（279 B）、`session_manager.rs`（4683 B）、`pty_ws.rs`（7711 B）与 rev4 逐字节相同，本轮未改，仅作上下文与回归核对。
- 取证方式：只读源码（当前工作区全文 + 本轮快照）+ 删除性推演；未运行测试套件、未启动 dev server、未占用端口、未留后台进程。
- 上游决策对照：ADR-0052 的三条实现决定（尾批先于 `terminated`、连接收尾先 kill 再 join、出站 256 帧有界）本轮代码未动，仍一致；ADR 与 `docs/**` 的措辞同步属 P5，不计入本 scope。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1（medium，发送任务退出后主循环无感知）→ 已关闭（未回归）。**
  - `pty_ws.rs` rev5 diff 与 rev4 逐字节相同（7711 B），`ended = &mut sender_task`、`is_finished()` 跳过二次 await、kill 先于 drop/join 的收尾顺序均未动。

- **F2（low，`HARD_MAX_BYTES` 注释可证伪）→ 已关闭（未回归）。**
  - `coalesce.rs:20-21` 文本未动（rev5 diff 与 rev4 同哈希）；`HARD_MAX_BYTES` 仅在 `:40` 的 `clamp` 使用，注释与 `push` 的整块追加语义一致。

- **F3（low，新增 `pub` 面 / 仅测试使用的方法）→ 已关闭（未回归）。**
  - `lib.rs` rev5 diff 与 rev4 逐字节相同，仍是 `pub(crate) mod coalesce;`；`is_due` / `len` / `is_empty` 无残留。

- **F4（low，尾批断言被输入回显短路 / 判据注释写成无条件断言）→ 已关闭。**
  - 关闭依据（本轮唯一改动，`tests/pty_ws.rs:129-136`）：
    1. 前提已写明：`:133`「正常情况下 shell 退出的瞬间它仍在合批器里（8 ms 窗口内、未达 32 KiB）」——对照 `coalesce.rs:16-19`（`DEFAULT_MAX_BYTES = 32 KiB`、`DEFAULT_MAX_DELAY = 8 ms`）、`session_manager.rs:109`（`OutputCoalescer::default()`）、`:53-54`（首块开始计时、`push` 不重置）与 `:173-177`（`push` 返 `true` 即取批投递），前提与代码逐句相符。
    2. 两条会绕过「EOF 前发尾批」的路径已作为已知边界写出：`:135-136`「8 ms 窗口先触发」对应 `session_manager.rs:185-190` 的到期分支，「尾段恰好跨过 32 KiB 阈值」对应 `push` 返回 `true` 的字节上限路径；并明确「此时该断言不再区分『有无尾批』」，不再承诺无条件判红。
    3. 结论句「帧数/均值判据仍独立有效」可证：删除 `session_manager.rs:246-249` 最多少发一个 <32 KiB 的尾批（相对 8000×70 ≈ 560 KiB 基线），`frames < 1000`（:196）与 `avg > 2048`（:197）仍成立，这两条判据只依赖合批接线是否存在，不依赖尾批落地时机。
  - 删除性推演：删掉 `session_manager.rs:246-249` 后，正常时序下 sentinel 随 reader task 结束被丢弃 → `saw_tail_after_burst`（:175-177 只在 `bytes > 400_000` 之后命中才置真）保持 false → `:198` 断言变红；恢复该注释不影响任何断言，无行为变化。
  - §5.8 / §5.9 复核：新文本不含「必须 / 永远 / 一定 / 不可达」类无条件断言（原 `必须` 已删除）；标题 `…flushes_tail_before_terminated` 仍有对应断言（循环在 `terminated` 处 break，sentinel 晚到即无法置真），标题与断言一致。

## 新增发现

- 无「本次修复引入的回归 / 契约错误」。
  - rev5 diff 只有 `///` 注释行变化（对比 rev4 diff 第 14-15 行与 rev5 第 14-17 行），`:137-200` 的用例代码、断言与阈值与 rev4 逐字节相同。
  - `push` / `take` / `deadline` 语义、`session_manager.rs` 的合批接线与收尾顺序、`pty_ws.rs` 的有界队列与出站收尾均无本轮改动。
  - 本轮无新增 `await`、无新增按 session/key 分桶的容器、无新增 IPC/序列化字段，§4.1 / §4.2 / §5.10 无新增面；无新增 i18n 文案、无 UI/主题改动（§5.7 不适用）。
  - 未启动服务、未跑测试，无端口与后台进程残留。

## 记录不修

- `tests/pty_ws.rs:132`「去掉 `adl-pty::coalesce` 接线」：`coalesce` 自 rev2 起为 `pub(crate)`，从 `adl_server` 集成测试侧无法用该路径命名模块；建议后续顺手改成「adl-pty 内 `session_manager.rs` 的合批接线」。rev3/rev4 已记录且该行本轮未改，本轮不计需修复。
- `coalesce.rs:9`「按 `max_bytes` 切分的批次」、`:48`「按字节上限分帧」：实际是「累计达到目标即整块落地，可能多出最后一块」。rev3 起判定不单独计项，文件本轮未改。
- `tests/pty_ws.rs:133-136` 的已知边界是两条可枚举的提前落地路径（8 ms 到期 / 字节上限）：若日后新增其它 flush 路径（例如写入时同步 flush），需同步这两句，否则会漂移。本轮表述与当前代码一致，仅作提示。
- `tests/pty_ws.rs:147`「8000 行 × 70 列 ≈ 560 KiB」与 `:193`「实测约 13 KiB/帧、约 150 帧」：来自未入库的探针脚本（14811 → 75、8000 帧无合批基线），无法在本轮复算，建议 P5 在 `adlo/scripts/` 留入口。
- `frames < 1000` / `avg > 2048` 的余量依赖机器负载（8 ms 到期分支若长期主导会抬帧数、压低均值），`#[ignore]` 手动探针接受该风险。
- `pty_ws.rs:12-16` `OUTBOUND_CAPACITY` 注释的「≈125 帧/秒、256 帧≈2 秒」只在 8 ms 到期主导时成立，且 256 帧为该连接所有会话共享；`pty_ws.rs:130`「半死连接不会发 close」对「读方向已死但仍能发 close」不成立（建议「可能长时间不发 close」）。均为既有注释，文件本轮未改，随 P5 文档校正。
- ADR-0052 与 `docs/architecture/features/terminal.md` 的「≤32 KiB / 硬上限 256 KiB / 交互延迟不超过 8 ms」措辞：属 `docs/**`，P5 统一同步。
- 端口 / 进程：本轮只读源码，未启动 dev server、未跑测试，未占用任何端口，无后台进程残留。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
