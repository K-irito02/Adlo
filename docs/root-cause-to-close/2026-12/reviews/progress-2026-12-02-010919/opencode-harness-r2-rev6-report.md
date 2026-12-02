## 范围

- scope：opencode-harness
- phase：r2
- rev：6
- 快照：`.review-diffs/adlo_src-tauri_src_setup.rs-rev6.diff`（rev5 后仅 `adlo/src-tauri/src/setup.rs` 改动：两处夹具键 `mtimeMs` → `mtime_ms`，共 +2 字节；其余同 scope 文件与 rev5 一致，按 rev5 结论不再复述）。
- 本轮只做 R2 清理性复审：死代码、冗余守卫、根因修复后多余的防御、应删/降级的诊断日志；并核对上轮唯一 low 是否关闭。
- 只读审查：未运行测试套件、未启动 dev server / 浏览器（无占用端口）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 已关闭（rev5 F1，low，死代码 / 测试材料保真度）：夹具把 `live-link.json` 写成不存在的 `mtimeMs` 键。
  - 现状：`setup.rs:455` 与 `setup.rs:481` 已改为 `{"version":"2.4.3","len":1,"mtime_ms":1}` / `{"version":"2.4.4","len":1,"mtime_ms":1}`。
  - 逐键比对：真实记录 `LiveLinkRecord`（`adlo/crates/server/src/handlers/harness.rs:120-125`）字段为 `version: String` / `len: u64` / `mtime_ms: u64`，由 `write_live_record`（`harness.rs:144-153`）以 serde 默认字段名落盘；夹具三键与类型逐字一致，`mtimeMs` 全仓已零命中。
  - `len` / `mtime_ms` 在 `pending_live_switch`（`setup.rs:228-245`，只取 `version`）中仍无读取方，但保留它们是让夹具忠实反映真实落盘形态（上轮建议的两种修法之一），不是死代码，无需再删。
  - 回归影响：该重命名只改测试输入键，`pending_live_switch` 不读这两个键，所有断言行为不变；本修复属测试材料保真度，不改变生产行为。

## 新增发现

- 无。

补充核对（不构成 finding）：

- 死代码：`OPENCODE_V2_PACKAGE` / `OPENCODE_V1_PACKAGE` / `version_major` / `is_opencode_v2_installed` / `pending_live_switch` 均有调用方（`is_opencode_v2_installed` 仅由 `pending_live_switch` 调用，`version_major` 仅由前者调用，链路完整）；旧的 `storage_root` 局部变量已随路径收敛删除，`setup.rs` 内零残留。
- `pub` 消费方：`harness_managed_dir` 由 server `harness.rs:701` 使用，`harness_live_exe` / `harness_live_record` / `harness_pending_remove` / `harness_versions_dir` 分别由 `setup.rs:258-261` 与 server `harness.rs:23,102-104,700-703` 使用，无无调用方的导出。
- 冗余守卫：轮询改为 `initial` 建基线 + `changed = fingerprint.is_some() && fingerprint != last_fingerprint`；`is_some()` 用于避免「文件消失」被当作变化触发通知，非冗余。`needs_retry` 仅在 `ticks % 40 == 0`（250ms × 40 = 10s）时求值，与注释一致。
- 诊断日志：本轮无新增/临时日志；重试路径只发 `{"localOnly": true}` 且不 emit，与 `setup.rs:310-325` 注释相符。
- 注释与实现：`is_opencode_v2_installed` 的「与 server `spec_for_version` 同口径」经核对成立——已知包名两常量与 `spec::OPENCODE` / `spec::OPENCODE_V2` 逐字相同，未知/缺失标记两侧均回退 major（server 侧 `read_line_for` 对 DSH 等其它已知包名先按 id 过滤，等价于同样走 major 回退）。

## 结论

- 需修复项：0
- critical/high/medium/low：各 0 / 0 / 0 / 0
