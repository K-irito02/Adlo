## 范围

- scope：rust-plugin
- phase：r2
- rev：2
- 只读本轮快照（`.review-diffs/*-rev2.diff`）+ 工作区源码；不审 `docs/**`（10 个文档留 P5）。
- 实跑（均单 crate / 单文件级）：
  - `cargo test -p adl-plugin --lib` → 124 passed / 0 failed
  - `cargo clippy -p adl-plugin --all-targets -- -D warnings` → 通过
  - `cargo check -p adl-plugin --tests` → 通过
  - `node --test packages/plugin-sdk/test/manifest.test.mjs` → 12/12
  - `node scripts/check-plugin-kernel-standalone.mjs --static`、`translate/check.mjs`、`examples/local-page-notes/check.mjs` → 均通过
  - `node frontend/node_modules/prettier/bin/prettier.cjs --check scripts/cdp-eval.mjs` → 通过
  - 未跑 `adl-server` 集成测试：`target/debug/adl-server.exe` 正被运行中的 dev 实例占用，链接阶段 `os error 5`；未跑全量套件。
- 无临时端口 / 无后台进程（未启动 dev server 与浏览器）。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- **R1 rev2 F1（翻译面板注释 + 4 个零消费变量族）：已关闭。** 逐 token 复算剩余声明与 `var(--…)` 消费：未消费声明 0 条、未声明引用 0 条；`--accent` / `--accent-fg` / `--success` / `--btn-bg:` 与 `.status--ok` 在文件中零命中，只保留仍在使用的 `--btn-bg-hover` 与 `--btn-primary-*`。头注释「中性灰阶 + 主按钮对比色」成立（两套主题取值无 `#fff` / `#000`）；`.hint` 注释「始终在卡片外侧，比正文更弱」与 DOM（`<p class="hint">` 均为 `.card` 的兄弟节点、颜色 `--text-muted`）一致。
- **R1 rev1 F1（`Object.hasOwn` 守卫）：已关闭且自洽。** 复核全文件「按运行期字符串查对象字面量」的落点仍只有能力表这一处：`KNOWN_FIELDS` 是 `Set`、`requiredCapability` 是 `switch`、`KNOWN_CAPABILITY_FIELDS[id as CapabilityId]` 在 `Object.hasOwn` 守卫之后。删除性推演：判定改回 `id in …` 后，`constructor` / `__proto__` / `toString` / `hasOwnProperty` 会命中原型链并让 `allowed.has(key)` 抛 TypeError，新用例以异常变红。
- **R1 rev1 F2（删 `domain` 的反向锁）：部分关闭**（只补了 Rust 侧，TS 侧缺失）→ 见 F1。
- **R1 rev1 F3（`ensure_schema` 三条 DROP 事务化）：已关闭。** 对照 rusqlite 0.39 源码：`unchecked_transaction` 以 `DropBehavior::Rollback` 构造（`transaction.rs:127`），`Drop` 调 `finish_()` 执行 ROLLBACK（`:242-247`）。`execute_batch` 中途失败时 `?` 直接返回、`transaction` 在栈上 drop 即整批回滚；`commit()` 失败时 `Transaction` 被消费后 Drop 仍走 `finish_()` → 回滚。两条失败路径都不会执行后续 `SCHEMA`，下次 `open` 因列集未变重新进入重建分支，状态自洽。
- **R1 rev1 F4（面板注释/死代码）：已关闭**（见第一条）。

## 新增发现

### F1 [severity: low] [category: 正确性] R1 F2 的 TS 侧断言未补：SDK 的「清单不接受 domain」没有任何回归保护

- 位置：`adlo/packages/plugin-sdk/test/manifest.test.mjs`
- 描述：R1 只补了 Rust 侧的 `rejects_the_removed_domain_field`；SDK 的 12 条用例没有一条输入 `domain`，把 `"domain"` 加回 `KNOWN_FIELDS` 仍 12/12 全绿，于是第三方清单可携带 `domain` 被 SDK 接受、而宿主 `deny_unknown_fields` 拒绝——两端分叉无人发现。
- 证据：删除性推演已在 rev2 修复后实跑——把 `"domain"` 加回 `KNOWN_FIELDS`，新增用例以 `actual: true, expected: false` 变红。
- **已修复**：新增 `rejects the removed \`domain\` field` 用例（断言 `ok === false` 且错误信息含「未知清单字段」），`node --test` 13/13 通过。

### F2 [severity: low] [category: 死代码] `register_builtin` 注释引用不存在的标识符 `needs_consent`

- 位置：`adlo/crates/plugin/src/registry.rs:496`
- 描述：注释引用 `needs_consent`，该名全仓零定义。
- 证据：`grep needs_consent` 只命中这一行注释。
- **已修复**：改为「是否沿用既有授权由 `same_version && previous.consented` 决定，与『是否补写授权』是两件事」。

## 记录不修

- `rejects_the_removed_domain_field` 只断言 `contains("JSON")`：仍能在「加回可忽略的 `domain`」时变红（`expect_err` 先失败），且夹具其余字段均合法、不存在其它失败来源；补 `contains("domain")` 属可选强化（R1 已记录）。
- `InstalledPlugin.source_dir` 注释「供界面展示与排查」：`PluginSummary` 不带 `sourceDir`，本轮无 UI/日志读取点；但该字段是可独立分发内核 crate 的 `pub` API（外部宿主可消费），按 R1 口径作为对外契约保留。
- `capability.rs:24` 的 `CapabilityId::ALL` 仍是 `pub` 且仅本文件 `parse()` 消费：从 `domain.rs` 平移的既有导出、非本轮新增，且属公开发布表面。
- `handlers/plugin.rs:1` 与 `server/tests/plugin.rs:1` 的「Plugin domain HTTP endpoints」指 IPC 端点域，与已删除的「插件域」无关，保留。
- `adl-server` 集成测试本轮未跑（见「范围」）：`target/debug/adl-server.exe` 被 dev 实例占用，需主代理停 dev 后由门禁覆盖。

## 结论

- 需修复项：0（F1/F2 已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
