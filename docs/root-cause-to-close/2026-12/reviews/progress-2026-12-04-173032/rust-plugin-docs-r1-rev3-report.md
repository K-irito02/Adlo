## 范围

- scope：rust-plugin-docs
- phase：r1
- rev：3（定向复核 rev≥2：只收「上一轮未关闭」与「本次修复引入的回归 / 契约错误」）
- 快照：`.review-diffs/manifest-rev3.md` + `adlo_src-tauri_src_commands_plugin_docs.rs-rev3.diff`（全量快照，非增量）
- 文件（只审这个）：
  - `adlo/src-tauri/src/commands/plugin_docs.rs`（rev3 共 133 行）
- 只读上下文：`adlo_src-tauri_src_commands_mod.rs-rev3.diff`（`pub mod plugin_docs;` 未变）、
  `adlo_src-tauri_src_main.rs-rev3.diff`（`plugin_local_spec_doc` 注册未变）、
  `adlo_src-tauri_permissions_digital-life.toml-rev3.diff`（白名单未变）、`adlo/Cargo.toml:33-35`（`edition = "2024"` / `rust-version = "1.85"`）、
  `adlo/rust-toolchain.toml`（`channel = "1.97.1"`）、`adlo/rustfmt.toml`（`max_width = 100`）、
  `adlo/scripts/comment-claims.mjs:13-14`（绝对断言正则）、`.agents/rules/mandatory-testing.md:185-187`。
- 未运行测试套件（简报 §1）；测试有效性用删除性推演。未启动 dev server / 浏览器，无端口占用、无后台进程。
- 额外实跑证据（非测试套件）：为核对「1970 附近时间戳能否在 Windows/NTFS 落地」与「`write(true)` 打开是否截断」，
  在 `%TEMP%\opencode\` 编译并运行了一个 6 行独立 `rustc` 探针（`probe_setmod.rs`，非仓内测试），
  运行后已删除探针 `rs`/`exe`/`pdb`，目录内无残留。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **N1（low，幂等判定用「两次 mtime 相等」对「重写」不可区分）— 已关闭。**
  `plugin_docs.rs:94-103` 已改为：先 `std::fs::File::options().write(true).open(&first)?.set_modified(pinned)?`
  把基准钉到 `UNIX_EPOCH + 1_000_000s`（`:94-95`），再调用一次，最后断言
  `metadata(&second).modified() == pinned`（`:99-103`）。判据不再依赖「两次写入落在不同 tick」：
  一旦实现执行 `fs::write`，mtime 被改为当前时间（≈1.79e9 s），与 `1e6` s 相差约 56 年，必不相等 → 断言必红。
  删除性推演：删掉 `:45-51`（`up_to_date` 短路）→ 第二次调用写盘 → `:99-103` 变红；测试名
  `writes_the_spec_once_and_reports_a_stable_absolute_path`（`:82`）承诺的「只写一次」由此有了可失败断言。
  平台事实已分开验证（不再靠推理）：
  1. `set_modified(UNIX_EPOCH + 1_000_000s)` 在 Windows/NTFS 上 `Ok(())`，回读 `equal_pinned = true`
     （NTFS 100ns 粒度，精确落地；FAT 的 2s 粒度对该偶数秒也不失真）。
  2. 需要 `write` 权限打开：`set_times`/`set_modified` 在 Windows 走 `SetFileTime`，需 `FILE_WRITE_ATTRIBUTES`；
     `File::open`（只读）只申请 `GENERIC_READ` 会 access denied。`.write(true)` 对应 `GENERIC_WRITE`（含该位），选型正确。
  3. `.write(true)` **不截断**：截断只来自 `.truncate(true)` / `File::create`；探针开写句柄后内容仍为原字节，
     且 `:98` 的 `read_to_string == PLUGIN_SPEC_MARKDOWN` 仍能通过（文件内容在断言前完好）。
  4. 「重写会把 mtime 更新为当前时间」成立：探针在 pin 之后 `fs::write` → 回读 mtime 与 pinned 不同
     （差值 0ms 于 `now`），说明写后 `metadata()` 读到的是新值，不受「延迟刷新」影响。
- **N2（low，测试注释「内容一致时第二次调用不触碰磁盘」与实现冲突）— 已关闭。**
  `:26` 已改为「内容与内嵌版本一致时**不写盘**（只读比对，保留用户的 mtime）」，与实现逐句相符：
  `:45-46` 每次调用都 `read_to_string`（读盘照旧），`:47-51` 只短路**写**；括注「只读比对」正是对「仍要读」的说明。
  全仓 grep「不触碰磁盘」「省 IO」均零命中，被取代的旧措辞没有残留。测试侧注释 `:91-93` 同步改为
  「幂等且不重写：把目标钉到一个远古时间戳再调用一次」，并说明了「只比较两次 mtime 相等不够」的原因，
  与实现一致，未再出现绝对否定断言（`comment-claims.mjs:13-14` 的正则也不命中这些行）。

## 新增发现

- 无。

## 记录不修

- **录 R1（可选稳健性）：pinned 用 `UNIX_EPOCH + 1_000_000s`（1970-01-12）落在 FAT/exFAT 的时间纪元下限（1980）之前。**
  NTFS/ext4/tmpfs/APFS 均支持 1970（本轮已在 NTFS 实测通过），CI 的 `TEMP` 也在系统卷 NTFS 上；
  只有当 `TEMP` 被指向 FAT 卷时 `set_modified` 才可能失败，而那会让 `:95` 的 `.unwrap()` loud panic 而不是假绿（方向安全）。
  若要彻底消除，改成 1_700_000_000（偶数秒，避开 FAT 2s 粒度）即可；本轮不要求。
- **录 R2（可选）：`:98` 的内容断言在第二次调用之后。** 因此它无法单独证明「测试自己的 `open(write)` 没截断」；
  实测不截断（见上），且实现侧不打开写句柄，属纯理论排序问题，不改。
- **录 R3（pre-existing，rev2 已记录，本轮未动该段）：临时目录名 `{tag}-{pid}-{now_ms}` 无进程内单调计数**
  （`.agents/rules/mandatory-testing.md:185-187` 的硬性项）。三个用例 tag 互异、同 tag 只顺序执行，共名窗口为零；
  属存量，留给后续统一处理。
- 模块登记三元组（`commands/mod.rs:13`、`main.rs:211`、`permissions/digital-life.toml:19`）本轮未变，
  `main.rs` 的 `every_registered_command_is_allowlisted` 机器校验继续覆盖；无回归。
- 未发布阶段约束：无数据格式兼容 / 迁移分支 / 向后兼容重导出。`ensure_local_plugin_spec` 仍为私有 `fn`，
  新增 `pub` 只有跨端消费的 `plugin_local_spec_doc`（`:60`），符合简报 §5.6。
- `rustfmt --check --edition 2024`（`adlo/rustfmt.toml`）对该文件退出码 0：`:95` 的 97 字符行在 `max_width = 100` 内。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0
