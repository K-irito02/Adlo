## 范围

- scope：shared-ipc
- phase：r2
- rev：2
- 文件：`adlo/frontend/src/shared/ipc/plugin.ts`、`adlo/frontend/src/shared/ipc/__tests__/plugin-parity.test.ts`（本轮只看 rev2 快照 + 工作区源码）；Rust 侧 `crates/plugin/src/registry.rs` 只读对照。
- 未运行测试套件；测试有效性用删除性推演 + 读 Rust 用例断言。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- R1 F1/F2/F3（`icon` 缺省回落、`builtin`/`installedAt` 无读取点的如实说明、`plugin-parity` 不守字段形状的降级）在 R1 已关闭；本轮 rev2 未回退：`plugin-parity.test.ts` 快照与 rev1 逐字一致，`plugin.ts` 的 `icon` / `builtin` 注释仍在。
- 但 R1「`builtin`/`installedAt` 只是无读取点」的结论掩盖了两处**事实性**错误（本轮按契约 §5.4「注释须与最终代码逐句相符」重新核对 Rust 行为后报出），见下。

## 新增发现

### F1 [severity: low] [category: 文档]

- 位置：`adlo/frontend/src/shared/ipc/plugin.ts:24`
- 描述：注释「出厂内置插件标记；普通导入恒为 `false`」的绝对断言为假。内置插件被普通重导入（版本升级/用户重装同 id）后，该行仍是 `builtin = 1`。
- 证据：`crates/plugin/src/registry.rs` 的 `upsert` 走 `ON CONFLICT(id) DO UPDATE SET …`，更新列**不含 `builtin`**；`plain_reimport_keeps_an_existing_builtin_row` 用例明确断言重导入后仍为 `true`。
- **已修复**：改为「首次以普通导入方式装入新 id 时为 `false`；已内置插件走普通重导入会保留该标记——`upsert` 的冲突分支不更新此列」。

### F2 [severity: low] [category: 文档]

- 位置：`adlo/frontend/src/shared/ipc/plugin.ts:52`
- 描述：注释「该插件**首次**导入登记的时间戳」为假。`upsert` 冲突分支 `installed_at = excluded.installed_at`，版本升级或重导入都会刷新。
- 证据：`crates/plugin/src/registry.rs` 的冲突分支刷新三列；`server/src/builtin_plugins.rs` 每次登记都传 `Utc::now()`。
- **已修复**：改为「最近一次导入登记的时间戳（版本升级或同 id 重导入会刷新），不表达首次安装时间」。

记录补充（非 finding）：`setStatus` 注释（`plugin.ts:159`）与 `registry.rs:580-596` 的 `set_status` 逐句相符——非 `disabled` 时校验 `consented` 与 `plugins_dir.join(id).is_dir()`，无域判定。`installDir` 有真实读取点 `features/plugins/PluginsPanel.tsx:557`（`revealInFileManager`）。

## 记录不修

- `plugin.ts:134`「插件域桥接」指 IPC 桥接域（`docs/development/adding-an-ipc-domain.md` 的「IPC 域」），与插件产品的「域」无关，非被删概念回潮，沿用 R1。
- `plugin-parity.test.ts` 两处 summary fixture 只带部分字段、未标注 `PluginSummary`，属合法最小 fixture（断言 envelope 原样映射），沿用 R1 记录。

## 结论

- 需修复项：0（F1/F2 已于本轮修复）
- critical/high/medium/low：各 0 / 0 / 0 / 0
