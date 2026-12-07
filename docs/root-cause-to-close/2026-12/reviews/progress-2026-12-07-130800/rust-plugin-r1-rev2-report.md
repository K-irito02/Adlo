## 范围

- scope：rust-plugin
- phase：r1
- rev：2
- 只读本轮快照（`.review-diffs/*-rev2.diff`）；不审 `docs/**`（10 个文档留给 P5）。
- 实跑：`node --test packages/plugin-sdk/test/manifest.test.mjs`（12/12 通过），用以确认 F1 用例真的跑在 `Object.hasOwn` 上；未跑任何 Rust 套件。
- 无临时端口 / 无后台进程（未启动 dev server 与浏览器）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **F1 medium 已关闭。** `adlo/packages/plugin-sdk/src/manifest.ts:294` 改为 `Object.hasOwn(KNOWN_CAPABILITY_FIELDS, id)`。核对全文件「按运行期字符串查对象字面量」的落点：只有能力字段这一处（`KNOWN_FIELDS` 是 `Set`、`requiredCapability` 是 `switch`、`KNOWN_CAPABILITY_FIELDS[id]` 在 `hasOwn` 守卫之后），没有第二处漏网。删除性推演：把判定改回 `id in ...` 后，`constructor` / `__proto__` 会命中原型链，`allowed` 取到构造函数或 `Object.prototype`，随后 `allowed.has(key)` 抛 TypeError → 用例以异常而非断言失败变红，测试确实有效。
- **F2 low 已关闭。** `adlo/crates/plugin/src/manifest.rs:356-363` 新增 `rejects_the_removed_domain_field`；`RawManifest` 带 `#[serde(deny_unknown_fields)]`，一旦有人把 `domain` 加回字段（或改成 `#[serde(default)]` 可选），`expect_err` 立刻失败 → 变红。（断言措辞偏弱另记「记录不修」。）
- **F3 low 已关闭。** `adlo/crates/plugin/src/registry.rs:113-126` 用 `unchecked_transaction()` 包住三条 DROP，再 `commit()`。核对失败路径：rusqlite 0.39 的 `Transaction` 以 `DropBehavior::Rollback` 构造（`transaction.rs:127`）、`Drop` 调 `finish_()` 执行 ROLLBACK（`transaction.rs:242-247`），所以 `execute_batch` 中途失败时 `?` 直接返回、`transaction` 在栈上被 drop 即整批回滚，随后不会执行 `SCHEMA`，不留「plugins 已删、存储表/墓碑还在」的半成品；`commit` 失败同样回滚，下次 open 因 `existing` 为空跳过重建并重新建表，状态自洽。
- **F4 low 已关闭。** 删掉 `.status--ok` 后，本轮 rev2 又发现两处新写注释与实现不符，已另记 F1 并修复（见下）。原 F4 的两项（注释「与 themes.css 逐值一致」→「本面板自备一套」、`.status--ok` 死代码）均已关闭。

## 新增发现

### F1 [severity: low] [category: 死代码]

- 位置：`adlo/packages/builtin-plugins/translate/panel/index.html`（头注释 `:11`、暗色变量块、亮色变量块、`.hint` 注释 `:200`）
- 描述：rev1 修 F4 时改写的注释带进两处与实现不符的断言，且同时声明了 4 个零消费变量族。
  1. 头注释「灰阶 + 单一强调色，**不使用纯黑/纯白**」不成立：亮色主题原有 `--btn-bg: #ffffff`、`--accent-fg: #ffffff`（纯白）。
  2. `.hint` 注释「**最多两行**不喧宾夺主」不成立：`.hint` 只有 margin / font-size / line-height / color，无 `-webkit-line-clamp` / `max-height` / 行数约束。
  3. `--accent`、`--accent-fg`、`--success`、`--btn-bg` 四个族（两套主题共 8 条声明）零 `var()` 消费点，唯一被消费的是 `--btn-bg-hover`。
- 证据：全文件 35 处 `var(--…)` 的消费清单里不含上述四族；`:200-206` 的 `.hint` 规则体只有四条声明。
- 已修复：删掉 4 个零消费变量族（删后剩余取值均非纯黑/纯白，头注释成立），头注释改为「中性灰阶 + 主按钮对比色」，`.hint` 注释去掉「最多两行」承诺。

## 记录不修

- `manifest.rs:356-363` 的 `rejects_the_removed_domain_field` 只断言 `contains("JSON")`，与 `rejects_unknown_manifest_field` 同值；夹具若先因别的原因解析失败会假绿。加一条 `contains("domain")` 更紧，属可选强化（当前仍能在「加回 domain」时变红）。
- `capability.rs:24` 的 `CapabilityId::ALL` 仍是 `pub`，跨 crate 无消费方（只有本文件 `parse()` 用）；属从 `domain.rs` 平移过来的既有导出、非本轮新增，不要求本轮降级。
- `adlo/crates/server/src/handlers/plugin.rs:1` 与 `adlo/crates/server/tests/plugin.rs:1` 的「Plugin domain HTTP endpoints」指 IPC 端点域，与已删除的「插件域」概念无关，保留不改。
- 翻译面板与宿主共享的仅是观感而非 token（`--radius-sm: 2px` 对齐宿主 `--btn-radius`），注释已声明「不随宿主同步」，无需建立同步机制。

## 结论

- 需修复项：0（F1 已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
