## 范围

- scope：rust-plugin-docs
- phase：r2
- rev：6（清理轮：只报死代码 / 多余防御 / 诊断日志 / 重复定义 / 失效注释；不做正确性复查）
- 快照：`.review-diffs/manifest-rev6.md` + `*-rev6.diff`（全量快照，未看增量）
- 审查文件（本 scope 归属）：
  - `adlo/src-tauri/src/commands/plugin_docs.rs`（rev6 全量 133 行）
  - `adlo/src-tauri/src/commands/mod.rs`（`pub mod plugin_docs;`）
  - `adlo/src-tauri/src/main.rs`（`plugin_local_spec_doc` 注册）
  - `adlo/src-tauri/permissions/digital-life.toml`（`commands.allow`）
- 只读核对上下文：`adlo/src-tauri/src/commands/storage.rs:357-377`（`tree_cache_dir_from_state`，被注释引用为同口径）、
  `storage.rs:118-140`（`patch_to_selection` 不校验绝对性）、`adlo/crates/kernel/src/storage/migration.rs:112-172`（preflight 不校验绝对性）、
  `adlo/frontend/src/app/stores/actions/externalWorkspace.ts:45-57`（`splitAbsolutePath` 拒绝相对路径）、
  `adlo/frontend/src/app/features/plugins/PluginsPanel.tsx:394-421`（消费方）、`main.rs:384-419`（`every_registered_command_is_allowlisted`）、
  `docs/plugin-spec/SPEC.md`（`include_str!` 目标，13920 B，`](` 零命中即无相对链接）。
- 未运行测试套件（简报 §1）；测试有效性用删除性推演。未启动 dev server / 浏览器，无端口占用、无后台进程。

## 上轮问题关闭情况（逐条：已关闭 / 未关闭 + 理由）

- 无上一轮 finding。R1（rev3）结论为零问题；`pluginPanelUrls.ts` 删除、`SPEC_RELATIVE_PATH` 常量的既有结论本轮已按清理口径重新核实（见下）。

## 清理类逐项核对（本轮五个类别的结论）

1. **死代码（零引用 / 零消费方的 `pub`、未使用常量）— 无。**
   - `SPEC_RELATIVE_PATH`（`plugin_docs.rs:22`）**不是未使用常量**：`:38` `data_root.join(SPEC_RELATIVE_PATH)` 是目标路径的唯一来源；全仓 grep 命中 `:22` 定义 + `:38` 使用。
     「`include_str!` 与常量各写了一遍同一路径」属宏限制（`include_str!` 只吃字面量），且文件移动时编译期立刻报错，不是隐藏死代码。
   - `ensure_local_plugin_spec` 为私有 `fn`（`:31`），无跨模块消费方；唯一 `pub` 是跨端消费的 `plugin_local_spec_doc`（`:60`），有 `main.rs:211` + `permissions/digital-life.toml:19` + `tauri-bridge/index.ts:76` 三处消费，符合 `rust-patterns.md` §Crate 治理。
   - `PLUGIN_SPEC_MARKDOWN`（`:19`）在实现 `:46/:48` 与测试 `:89/:98/:128` 均被读，非死代码。
2. **根因修后多余的防御 — 无新增。**
   - `is_absolute` 守卫（`:32-37`）是 R1 F1 的根因修复，仍是**可达**状态：`patch_to_selection`（`storage.rs:137`）只做 `trim` 非空，preflight 对相对路径同样 `create_dir_all` 成功 → 相对数据根是真实可达输入。
   - `if let Some(parent)`（`:39`）在绝对路径前提下 `Some` 分支恒成立（`None` 分支不可达），但它不是「为旧实现保留」：`None` 时跳过建目录、随后 `fs::write` 失败并映射为 `Io` 错误，方向仍是 fail-loud，删掉换成 `expect` 只会把可恢复错误变成 panic。保留为记录项（见「记录不修」）。
3. **应删 / 应降级的诊断日志 — 无。** `plugin_docs.rs` 全文无 `println!` / `eprintln!` / `dbg!` / `tracing::`；`mod.rs`、`main.rs` 的新增行只有模块声明与 handler 注册。
4. **重复定义（逐字重复）— 无。** 测试 `temp_root`（`:71-79`）与其它命令的临时目录构造同形但各文件自持（`storage.rs:484/503`、`setup.rs:403`、`background_asset.rs:248` 均为既有先例，无共享助手），不属本轮引入的重复实现。
5. **失效注释 / 失效引用 — 无需修复。**
   - 模块头 `:1-10`、`:21-22`、`:24-30`、`:55-58` 逐条对得上实现：写入目标是 `<数据根>/docs/plugin-spec/SPEC.md`（`:38`），内容一致时不写盘（`:45-51`），只接受绝对数据根（`:32-37`），返回绝对路径供 `openFileOutsideWorkspaces`（`PluginsPanel.tsx:412`）。
   - `:30` 引用的 `tree_cache_dir_from_state` 仍存在（`storage.rs:368`），且同为 `AppError::InvalidInput` 拒绝非绝对路径，引用有效。
   - 全仓无 `pluginPanelUrls` / `PLUGIN_DEV_DOC_URL` / `PLUGIN_SYSTEM_ABOUT_URL` 残留（仅进度文件提及，属 `docs/**`，P5 范围）。
   - 测试注释 `:91-93`（钉死基准 mtime 才能区分「重写」）与 `:99-103` 断言逐句相符。
   - 未发布阶段约束：无兼容分支 / 旧格式解析 / 向后兼容重导出；`refreshes_a_stale_local_copy`（`:115-124`）测的是**当前**能力（副本内容不一致即刷新），不是旧版本迁移层。

## 新增发现

- 无。

## 记录不修

- **`plugin_docs.rs:39` `if let Some(parent)` 的 `None` 分支在 `:32-37` 守卫后不可达**：可读性上可改 `let parent = target.parent().ok_or_else(|| AppError::Internal("…".into()))?;`。不修理由：现状下不可达分支只是跳过建目录、由 `:48` 的写错误兜底，属「宁可少一步 IO 也不 panic」的防御；改法收益为零且引入 panic 风险。
- **`plugin_docs.rs:21` 注释「与仓库布局保持一致，便于用户对照文档互链」的「互链」无对应事实**：`docs/plugin-spec/SPEC.md` 全文 `](` 零命中（无 Markdown 相对链接），宿主副本只含 SPEC.md，不含 README.md。路径本身仍必要（写入目标），仅 justification 属推测；属措辞，非事实断言（`comment-claims.mjs:13-14` 不命中），不改。
- **`permissions/digital-life.toml:3` 的 description 只枚举 app/browser/platform/... 未提 plugin 域**：该漂移在 `plugin_inject_content` 落库时已存在（`:18`），本轮只多一条 `plugin_local_spec_doc`，非本轮引入。权限描述不参与校验，建议随下次能力清单整理一并改。
- **`include_str!("../../../../docs/plugin-spec/SPEC.md")` 依赖仓库根布局**（`adlo/src-tauri` 不可独立打包），R1 已记录为既定取舍：编译期缺失即报错，正是「单一真源」的代价；当前无独立发布链。
- **测试临时目录 `{tag}-{pid}-{now_ms}` 无进程内单调计数**（`mandatory-testing.md:185-187` 硬性项）：三个用例 tag 互异、同 tag 只顺序执行，共名窗口为零；rev2/rev3 已记录为存量，本轮未动该段。
- **pinned mtime 用 `UNIX_EPOCH + 1_000_000s`** 落在 FAT 纪元（1980）之前：R1 rev3 已在 NTFS 实测通过，极端 `TEMP` 指 FAT 时 `.unwrap()` 会 loud panic 而非假绿；方向安全，可选改为 `1_700_000_000`。
- 模块登记三元组（`commands/mod.rs:13` / `main.rs:211` / `digital-life.toml:19`）与 `main.rs:390-419 every_registered_command_is_allowlisted` 的机器校验一致，无回归。

## 结论

- 需修复项：0
- critical/high/medium/low：0 / 0 / 0 / 0
